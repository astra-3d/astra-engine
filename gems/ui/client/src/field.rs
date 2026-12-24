//! Writing into a field.

use std::sync::{Arc, Mutex};

use astra_core::{Point, Rect};
use astra_engine_client::platform::{Stride, Typed};
use astra_engine_client::prelude::*;
use astra_engine_client::scene::{self, Value};
use astra_engine_client::script::Signal;
use astra_text::{Movement, TextEditor, TextLayout};

use crate::layout::{Fonts, Laid};
use crate::parts::{FIELD, Field};
use crate::touch::{Hit, Touched, What};

/// Two clicks within this many seconds are a double click.
const DOUBLE: f32 = 0.4;
/// How long the caret is seen, and how long it is not.
const BLINK: f32 = 0.53;

/// The field into which the player writes. There is only one at a time.
#[derive(Resource, Default)]
pub(crate) struct Writing {
    pub field: Option<Entity>,
    pub editor: TextEditor,
    /// The text as it is shown now.
    pub lines: Option<Arc<TextLayout>>,
    /// How far the text is moved to the left, so that the caret is seen.
    pub shift: f32,
    /// Seconds since the caret was moved.
    still: f32,
    /// Seconds since the last click, and where it was.
    click: Option<(f32, Point)>,
    /// Kept, as some systems forget what was copied when it goes.
    clipboard: Option<Mutex<arboard::Clipboard>>,
}

impl Writing {
    pub fn has_caret(&self) -> bool {
        self.still % (2.0 * BLINK) < BLINK
    }

    fn clipboard(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.clipboard.is_none() {
            match arboard::Clipboard::new() {
                Ok(new) => self.clipboard = Some(Mutex::new(new)),
                Err(error) => log::warn!("there is no clipboard: {error}"),
            }
        }
        let clipboard = self.clipboard.as_mut()?.get_mut();
        Some(clipboard.unwrap_or_else(|e| e.into_inner()))
    }

    fn copy(&mut self) {
        let text = self.editor.selected_text().to_owned();
        if !text.is_empty()
            && let Some(clipboard) = self.clipboard()
            && let Err(error) = clipboard.set_text(text)
        {
            log::warn!("cannot copy: {error}");
        }
    }

    /// Writes letters, as many as there is room for.
    fn insert(&mut self, text: &str, most: u32) {
        let stays = self.editor.text().chars().count();
        let stays = stays - self.editor.selected_text().chars().count();
        let room = match most {
            0 => usize::MAX,
            most => (most as usize).saturating_sub(stays),
        };
        let end = text.char_indices().nth(room).map_or(text.len(), |(i, _)| i);
        let text = &text[..end];
        if self.editor.is_composing() {
            self.editor.commit_composition(text);
        } else if !text.is_empty() {
            self.editor.insert(text);
        }
    }
}

/// What happens with the focus after something was typed.
enum Next {
    Stay,
    Leave,
    /// Enter ends it, and scripts hear about it.
    Enter,
    /// To another one of the menu.
    Go([f32; 2]),
    /// To the next or the previous one.
    Along(bool),
}

/// The room for letters inside of a field.
pub(crate) fn room(area: Rect, letters: f32) -> Rect {
    let side = letters * 0.6;
    Rect::new(area.min.x + side, area.min.y, area.max.x - side, area.max.y)
}

fn shape(world: &mut World, writing: &mut Writing, field: &Field) {
    let mut fonts = world.resource_mut::<Fonts>();
    let text = writing.editor.display_text();
    writing.lines = Some(fonts.shape(&text, (field.size, false, 0.0), None, None));
}

/// Puts what was typed into the field that has the focus.
pub(crate) fn write(world: &mut World, touched: &mut Touched) -> Vec<(Entity, Signal)> {
    let mut signals = Vec::new();
    world.resource_scope(|world, mut writing: Mut<Writing>| {
        let writing = &mut *writing;
        let of = |world: &World, entity| {
            let field = world.get::<Field>(entity);
            field.filter(|f| !f.is_off).cloned()
        };
        let next = touched.focus.and_then(|e| Some((e, of(world, e)?)));
        let is_other = writing.field != next.as_ref().map(|(entity, _)| *entity);
        if is_other && let Some(before) = writing.field.take() {
            writing.editor.finish_composition();
            keep(world, writing, before, &mut signals);
        }
        let Some((entity, field)) = next else {
            if world.resource::<Input>().is_typing() {
                world.resource_mut::<Input>().set_typing(None);
            }
            writing.lines = None;
            return;
        };
        if is_other {
            writing.field = Some(entity);
            writing.editor = TextEditor::new(field.text.as_str());
            writing.editor.select_all();
            (writing.shift, writing.still) = (0.0, 0.0);
        } else if field.text != writing.editor.text() && !writing.editor.is_composing() {
            // A script has written into it.
            writing.editor.set_text(field.text.as_str());
        }
        shape(world, writing, &field);
        let elapsed = world.resource::<FrameTime>().real.as_secs_f32();
        writing.still += elapsed;
        writing.click = writing.click.map(|(ago, at)| (ago + elapsed, at));
        let scale = world.resource::<Laid>().scale.max(1e-6);
        let hit = touched.hits.iter().find(|h| h.entity == entity).copied();
        if let Some(hit) = hit {
            point(world, writing, touched, hit, (field.size, scale));
        }
        let typed = world.resource::<Input>().typed().to_vec();
        let mut then = Next::Stay;
        for typed in typed {
            writing.still = 0.0;
            then = one(writing, typed, field.most);
            shape(world, writing, &field);
            if !matches!(then, Next::Stay) {
                break;
            }
        }
        keep(world, writing, entity, &mut signals);
        follow(world, writing, hit, (field.size, scale));
        match then {
            Next::Stay => return,
            Next::Leave => touched.focus = None,
            Next::Enter => {
                signals.push((entity, Signal::Entered));
                touched.focus = None;
            }
            Next::Go(way) => {
                let Some(next) = hit.and_then(|h| touched.nearest(h, way)) else {
                    return;
                };
                touched.focus = Some(next);
            }
            Next::Along(is_back) => match touched.along(entity, is_back) {
                Some(next) => touched.focus = Some(next),
                None => return,
            },
        }
        // Another field takes over in the next frame.
        writing.field = None;
        writing.lines = None;
        world.resource_mut::<Input>().set_typing(None);
    });
    signals
}

/// Gives the field what was written, if that is new.
fn keep(world: &mut World, writing: &Writing, entity: Entity, signals: &mut Vec<(Entity, Signal)>) {
    let text = writing.editor.text();
    if world.get::<Field>(entity).is_some_and(|f| f.text != text) {
        set(world, entity, text);
        signals.push((entity, Signal::Written));
    }
}

pub(crate) fn set(world: &mut World, entity: Entity, text: &str) {
    if !scene::set(world, entity, FIELD, "text", Value::Text(text.into()))
        && let Some(mut field) = world.get_mut::<Field>(entity)
    {
        field.text = text.into();
    }
}

/// Puts the caret where the pointer is, and selects.
fn point(
    world: &World,
    writing: &mut Writing,
    touched: &Touched,
    hit: Hit,
    (size, scale): (f32, f32),
) {
    let input = world.resource::<Input>();
    if touched.held != Some((hit.entity, What::Field)) {
        return;
    }
    let (Some([x, y]), Some(lines)) = (input.pointer(), writing.lines.clone()) else {
        return;
    };
    let room = room(hit.area, size);
    let top = room.center().y - lines.size().height / 2.0;
    let at = Point::new(x / scale - room.min.x + writing.shift, y / scale - top);
    if !input.button_just_pressed(MouseButton::Left) {
        // A double click has selected a word, and that stays until the pointer moves.
        let has_moved = writing
            .click
            .is_none_or(|(_, from)| (from.x - at.x).abs() > 3.0);
        if has_moved {
            writing.editor.click(&lines, at, true);
            writing.still = 0.0;
        }
        return;
    }
    let is_double = writing
        .click
        .is_some_and(|(ago, from)| ago < DOUBLE && (from.x - at.x).abs() < 6.0);
    if is_double {
        writing.editor.select_word_at(&lines, at);
    } else {
        writing.editor.click(&lines, at, false);
    }
    writing.click = Some((0.0, at));
    writing.still = 0.0;
}

fn one(writing: &mut Writing, typed: Typed, most: u32) -> Next {
    let Some(lines) = writing.lines.clone() else {
        return Next::Stay;
    };
    match typed {
        Typed::Text(text) => writing.insert(&text, most),
        Typed::Composing(text, caret) => writing.editor.set_composition(&text, caret),
        // The keys are for the window with the letters.
        Typed::Key { .. } if writing.editor.is_composing() => {}
        Typed::Key { key, shift, stride } => return press(writing, &lines, (key, shift, stride)),
        Typed::Shortcut(letter, shift) => match letter {
            'a' => writing.editor.select_all(),
            'c' => writing.copy(),
            'x' => {
                writing.copy();
                if !writing.editor.selection().is_empty() {
                    writing.editor.insert("");
                }
            }
            'v' => {
                if let Some(text) = writing.clipboard().and_then(|c| c.get_text().ok()) {
                    writing.insert(&text, most);
                }
            }
            'z' if shift => _ = writing.editor.redo(),
            'z' => _ = writing.editor.undo(),
            'y' => _ = writing.editor.redo(),
            _ => {}
        },
    }
    Next::Stay
}

fn press(
    writing: &mut Writing,
    lines: &TextLayout,
    (key, shift, stride): (KeyCode, bool, Stride),
) -> Next {
    let editor = &mut writing.editor;
    let movement = match (key, stride) {
        (KeyCode::ArrowLeft, Stride::Letter) => Movement::Left,
        (KeyCode::ArrowLeft, Stride::Word) => Movement::WordLeft,
        (KeyCode::ArrowRight, Stride::Letter) => Movement::Right,
        (KeyCode::ArrowRight, Stride::Word) => Movement::WordRight,
        (KeyCode::ArrowLeft | KeyCode::Home, _) => Movement::LineStart,
        (KeyCode::ArrowRight | KeyCode::End, _) => Movement::LineEnd,
        (KeyCode::Backspace, Stride::Letter) => {
            editor.backspace(lines);
            return Next::Stay;
        }
        (KeyCode::Backspace, Stride::Word) => {
            editor.delete_word_backward(lines);
            return Next::Stay;
        }
        (KeyCode::Backspace, Stride::Line) => {
            if editor.selection().is_empty() {
                editor.select(0, editor.focus());
            }
            editor.insert("");
            return Next::Stay;
        }
        (KeyCode::Delete, Stride::Letter) => {
            editor.delete(lines);
            return Next::Stay;
        }
        (KeyCode::Delete, _) => {
            editor.delete_word_forward(lines);
            return Next::Stay;
        }
        (KeyCode::Enter | KeyCode::NumpadEnter, _) => return Next::Enter,
        (KeyCode::Escape, _) => return Next::Leave,
        (KeyCode::Tab, _) => return Next::Along(shift),
        (KeyCode::ArrowUp, _) => return Next::Go([0.0, -1.0]),
        (KeyCode::ArrowDown, _) => return Next::Go([0.0, 1.0]),
        _ => return Next::Stay,
    };
    editor.move_caret(lines, movement, shift);
    Next::Stay
}

/// Moves a long text so that the caret is seen, and tells the window where it is.
fn follow(world: &mut World, writing: &mut Writing, hit: Option<Hit>, (size, scale): (f32, f32)) {
    let mut area = [0.0; 4];
    if let (Some(hit), Some(lines)) = (hit, &writing.lines) {
        let room = room(hit.area, size);
        let caret = writing.editor.caret_rect(lines, 2.0);
        let wide = room.width();
        let most = (lines.size().width + 2.0 - wide).max(0.0);
        writing.shift = writing
            .shift
            .clamp(caret.min.x + 2.0 - wide, caret.min.x.max(0.0))
            .clamp(0.0, most);
        let left = room.min.x + caret.min.x - writing.shift;
        area = [left, hit.area.min.y, 2.0, hit.area.height()].map(|v| v * scale);
    }
    if world.resource::<Input>().typing() != Some(area) {
        world.resource_mut::<Input>().set_typing(Some(area));
    }
}
