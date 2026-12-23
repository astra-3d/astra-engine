//! Everything in the window, with the keys that work everywhere, and what keeps going: the
//! game, and looking for new files and messages.

use crate::bars;
use crate::dock::{self, DockView, Pane};
use crate::document::{Document, Tool};
use crate::look;
use crate::parts::changing;
use crate::stage::Running;
use crate::{console, files, gems, hierarchy, inspector, log, project, view};
use astra::layout::{Extent, SizeHint};
use astra::reactive::untrack;
use astra::ui::{ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Widget};
use astra::widgets::TextCache;
use astra::{Key, NamedKey, Rect};
use std::time::Duration;

/// How often it looks for what has changed outside.
const LOOK: Duration = Duration::from_millis(250);

pub fn root(document: Document) -> Element {
    let panes = DockView::element(
        document,
        move |pane| match pane {
            Pane::Hierarchy => hierarchy::hierarchy(document),
            Pane::Scene => view::scene(document),
            Pane::Game => view::game(document),
            Pane::Inspector => inspector::inspector(document),
            Pane::Project => project::project(document),
            Pane::Console => console::console(document),
            Pane::Gems => gems::gems(document),
        },
        move |pane| match pane {
            Pane::Scene => {
                let sight = document.sight;
                let fit =
                    crate::parts::button(look::FIT, "Show what is selected  ·  F", move |_| {
                        document.focus();
                    });
                let grid = changing(
                    move || (look::GRID, sight.grid.get()),
                    "Grid",
                    move |_| sight.grid.update(|v| *v = !*v),
                );
                let signs = changing(
                    move || (look::SIGNS, sight.signs.get()),
                    "Icons",
                    move |_| sight.signs.update(|v| *v = !*v),
                );
                vec![signs, grid, fit]
            }
            _ => vec![],
        },
    );
    let window = Window {
        document,
        time: None,
        beats: 0,
        written: untrack(|| document.layout.kept()),
    };
    let over = Overlay {
        document,
        text: TextCache::default(),
    };
    Element::new(window).children([
        bars::title_bar(document),
        bars::tools(document),
        panes,
        bars::status(document),
        Element::new(over),
    ])
}

struct Window {
    document: Document,
    /// When the game went on last.
    time: Option<Duration>,
    beats: u32,
    /// The layout as it is on the disk.
    written: dock::Kept,
}
impl Window {
    fn look(&mut self) {
        let document = self.document;
        let files = document.files.get_untracked().round();
        document.files_round.set_if_changed(files);
        document.log_round.set_if_changed(log::round());
        self.beats = self.beats.wrapping_add(1);
        if document.running.get_untracked() == Running::Yes && self.beats.is_multiple_of(2) {
            document.pulse.update(|p| *p = p.wrapping_add(1));
        }
        let kept = untrack(|| document.layout.kept());
        if kept != self.written
            && let Some(keeper) = document.keeper()
        {
            keeper.keep_layout(&kept);
            self.written = kept;
        }
    }
}
impl Widget for Window {
    fn mounted(&mut self, cx: &mut EventCx<'_>) {
        cx.start_timer(LOOK);
    }
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let high = |i: usize| cx.child_hints()[i].height.preferred;
        let top = r.y() + high(0);
        let tools = top + high(1);
        let split = (r.max.y - high(3)).max(tools);
        cx.place_child(0, Rect::new(r.x(), r.y(), r.max.x, top));
        cx.place_child(1, Rect::new(r.x(), top, r.max.x, tools));
        cx.place_child(2, Rect::new(r.x(), tools, r.max.x, split));
        cx.place_child(3, Rect::new(r.x(), split, r.max.x, r.max.y));
        cx.place_child(4, r);
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, look::BAR);
        if self.document.running.get() == Running::Yes {
            cx.request_animation();
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let document = self.document;
        let k = match event {
            Event::Timer(_) => {
                self.look();
                cx.start_timer(LOOK);
                return Propagation::Stop;
            }
            Event::AnimationFrame { elapsed } => {
                if document.running.get_untracked() == Running::Yes {
                    let before = self.time.replace(*elapsed).unwrap_or(*elapsed);
                    document.advance(Some(elapsed.saturating_sub(before)));
                    cx.request_animation();
                } else {
                    self.time = None;
                }
                return Propagation::Stop;
            }
            Event::Key(k) if k.pressed => k,
            _ => return Propagation::Continue,
        };
        let held = cx.modifiers();
        let tool = document.sight.tool;
        match &k.key {
            Key::Named(NamedKey::Delete | NamedKey::Backspace) => document.delete(),
            Key::Named(NamedKey::F2) => hierarchy::rename(cx, document),
            Key::Named(NamedKey::Escape) => document.select(vec![]),
            Key::Character(key) => {
                let key = key.to_lowercase();
                match (key.as_str(), held.command(), held.shift) {
                    ("w", false, _) => tool.set(Tool::Move),
                    ("e", false, _) => tool.set(Tool::Turn),
                    ("r", false, _) => tool.set(Tool::Size),
                    ("f", false, _) => document.focus(),
                    ("f", true, true) => document.align_with_view(),
                    ("n", true, false) => files::start(cx, document, bars::first),
                    ("o", true, false) => files::open(cx, document),
                    ("s", true, false) => {
                        files::save(cx, document);
                    }
                    ("s", true, true) => {
                        files::save_as(cx, document);
                    }
                    ("z", true, false) => document.undo(),
                    ("z", true, true) | ("y", true, false) => document.redo(),
                    ("x", true, false) => cut(cx, document),
                    ("c", true, false) => copy(cx, document),
                    ("v", true, false) => paste(cx, document),
                    ("d", true, false) => document.duplicate(),
                    ("a", true, false) => document.select_all(),
                    ("g", true, false) => document.group(),
                    ("p", true, false) => document.play(),
                    ("p", true, true) => document.pause(),
                    _ => return Propagation::Continue,
                }
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
}

pub fn copy(cx: &mut EventCx<'_>, document: Document) {
    if let Some(text) = document.copied() {
        cx.set_clipboard_text(&text);
    }
}
pub fn cut(cx: &mut EventCx<'_>, document: Document) {
    copy(cx, document);
    document.delete();
}
pub fn paste(cx: &mut EventCx<'_>, document: Document) {
    if let Some(text) = cx.clipboard_text() {
        document.paste(&text);
    }
}

/// What is dragged, over everything else. The pointer goes through it.
struct Overlay {
    document: Document,
    text: TextCache,
}
impl Widget for Overlay {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        if let Some(dragged) = self.document.layout.drag.get() {
            dock::paint_drag(cx, &mut self.text, dragged);
        }
        if let Some(carried) = self.document.carried.get() {
            let name = carried.path.rsplit('/').next().unwrap_or_default();
            dock::ghost(cx, &mut self.text, name, carried.at);
        }
    }
    fn hit_test(&self, _: astra::Point, _: Rect) -> bool {
        false
    }
}
