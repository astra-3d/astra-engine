//! The panel "Paint": a brush that puts paint on what is in the scene.

use std::cell::RefCell;
use std::rc::Rc;

use ae_editor::astra::Color;
use ae_editor::astra::reactive::{Signal, effect, signal, untrack};
use ae_editor::astra::ui::Element;
use ae_editor::astra::widgets::{Dynamic, Flex, NumberField, Slider};
use ae_editor::kit::{self, icons};
use ae_editor::{Desk, Held, Panel, Touch};
use ae_gem_material_client::{Brush, Materials, PAINT, Paint, Wears, paint as put};
use astra_engine_client::prelude::{MeshInstance, Position, Sector};
use astra_engine_client::scene::{ObjectId, Value};

/// So many strokes can be taken back.
const STEPS: usize = 64;
/// The smallest and largest brush, in metres.
const SIZES: [f64; 2] = [0.01, 50.0];
const KINDS: [(&str, u32); 4] = [
    ("First", 0x004D_B2FF),
    ("Second", 0x00F2_A65A),
    ("Third", 0x007B_E08C),
    ("Fourth", 0x00F5_8FB8),
];

/// What the material of an object calls the kinds of paint. None without paint in it.
fn names(desk: Desk, object: ObjectId) -> Option<Vec<String>> {
    let found = desk.in_scene(object, |world, entity| {
        let wears = world.get::<Wears>(entity)?;
        let materials = world.get_resource::<Materials>()?;
        let files = wears.parts.iter().chain([&wears.file]);
        let mut layers = files.map(|file| materials.paint_layers(file));
        let layers = layers.find(|layers| !layers.is_empty())?;
        Some(layers.iter().map(|layer| layer.name.clone()).collect())
    });
    found.flatten()
}

/// The panel with the brush, for [`Project::panel`](ae_editor::Project::panel).
pub fn paint() -> Panel {
    Panel::new("Paint", icons::BRUSH, body).mode_of(PAINT)
}

fn plain() -> Vec<String> {
    KINDS.map(|(name, _)| name.to_owned()).into()
}

/// What a stroke has changed: all paint before and after it. Blocks that are the same are shared.
#[derive(Clone)]
struct Step {
    object: ObjectId,
    file: String,
    before: Paint,
    after: Paint,
}

#[derive(Default)]
struct Strokes {
    /// The one that goes on: where, its file, and the paint before it.
    now: Option<(ObjectId, String, Paint)>,
    past: Vec<Step>,
    future: Vec<Step>,
}

struct Painter {
    desk: Desk,
    radius: Signal<f64>,
    soft: Signal<f64>,
    strength: Signal<f64>,
    kind: Signal<usize>,
    /// What the material of the thing calls them.
    names: Signal<Vec<String>>,
    erases: Signal<bool>,
    strokes: RefCell<Strokes>,
}

impl Painter {
    fn name(&self, object: ObjectId) {
        let names = names(self.desk, object).unwrap_or_else(plain);
        self.names.set_if_changed(names);
    }

    fn brush(&self, is_opposite: bool) -> Brush {
        Brush {
            radius: self.radius.get_untracked() as f32,
            soft: self.soft.get_untracked() as f32 / 100.0,
            strength: self.strength.get_untracked() as f32 / 100.0,
            kind: self.kind.get_untracked(),
            erases: self.erases.get_untracked() != is_opposite,
        }
    }

    /// The paint of an object and its file, both made if there are none. None if it cannot have
    /// any, which is said.
    fn begin(&self, object: ObjectId) -> Option<(String, Paint)> {
        let desk = self.desk;
        let found = desk.in_scene(object, |world, entity| {
            world.get::<MeshInstance>(entity)?;
            let file = world.get::<Wears>(entity).map(|wears| {
                let parts = wears.parts.iter().filter(|p| !p.is_empty());
                parts.chain([&wears.file]).cloned().collect::<Vec<_>>()
            });
            let materials = world.get_resource::<Materials>()?;
            // One that is not read yet may show it.
            let shows = |f: &String| materials.shows_paint(f) != Some(false);
            let shows = file.is_some_and(|all| all.iter().any(shows));
            Some((shows, world.get::<Paint>(entity).cloned()))
        });
        let Some((shows, old)) = found.flatten() else {
            desk.tell("Only things with a shape of their own can be painted");
            return None;
        };
        if !shows {
            desk.tell("Its material has no node \"Paint\", so the paint is not seen yet");
        }
        let scene = untrack(|| desk.scene());
        let file_of = |id| match untrack(|| desk.setting(id, PAINT, "file")) {
            Some(Value::Text(file)) if !file.is_empty() => Some(file),
            _ => None,
        };
        let file = file_of(object);
        // What is in the file must not be lost, also if the scene did not read it yet.
        let old = match (&file, old) {
            (Some(file), None) => match std::fs::read(desk.folder().join(file)) {
                Ok(bytes) => match Paint::from_bytes(&bytes) {
                    Ok(paint) => Some(paint),
                    Err(e) => {
                        desk.tell(format!("{file}: {e}"));
                        return None;
                    }
                },
                Err(_) => Some(Paint::new(self.cell(object))),
            },
            (_, old) => old,
        };
        // Copies of an object have its file, until one of them is painted.
        let mut others = scene.objects().iter().filter(|o| o.id != object);
        let is_shared = file.is_some() && others.any(|o| file_of(o.id) == file);
        if let (Some(file), false) = (&file, is_shared) {
            let old = old?.kept_in(file);
            desk.in_scene(object, |world, entity| {
                if world.get::<Paint>(entity).is_none() {
                    world.entity_mut(entity).insert(old.clone());
                }
            });
            return Some((file.clone(), old));
        }
        let name = scene.get(object).map_or("paint", |o| &o.name);
        let file = self.free(name);
        let paint = old.filter(|p| is_shared || !p.is_empty());
        let paint = paint
            .unwrap_or_else(|| Paint::new(self.cell(object)))
            .kept_in(&file);
        if !self.write(&file, &paint) {
            return None;
        }
        desk.in_scene(object, |world, entity| {
            world.entity_mut(entity).insert(paint.clone());
        });
        desk.set(object, PAINT, "file", Value::Text(file.clone()));
        Some((file, paint))
    }

    /// How large the cells of new paint are.
    fn cell(&self, object: ObjectId) -> f32 {
        match untrack(|| self.desk.setting(object, PAINT, "cell")) {
            Some(Value::Number(cell)) => cell,
            _ => (self.radius.get_untracked() as f32 / 8.0).clamp(0.01, 0.25),
        }
    }

    /// A path that no file has.
    fn free(&self, name: &str) -> String {
        let letter = |c: char| if c.is_alphanumeric() { c } else { '-' };
        let name: String = name.to_lowercase().chars().take(40).map(letter).collect();
        let name = name.trim_matches('-');
        let name = if name.is_empty() { "paint" } else { name };
        let folder = self.desk.folder();
        let path = |i: u32| match i {
            1 => format!("paint/{name}.apaint"),
            _ => format!("paint/{name}-{i}.apaint"),
        };
        let free = (1..).map(path).find(|p| !folder.join(p).exists());
        free.unwrap_or_default()
    }

    fn write(&self, file: &str, paint: &Paint) -> bool {
        let done = self.desk.write_bytes(file, &paint.to_bytes());
        if let Err(e) = &done {
            self.desk.tell(format!("{file} could not be written: {e}"));
        }
        done.is_ok()
    }
}

impl Held for Painter {
    fn mark(&self) -> (f32, Color) {
        let color = if self.erases.get() {
            Color::WHITE
        } else {
            kit::hex(KINDS[self.kind.get().min(3)].1)
        };
        (self.radius.get() as f32, color)
    }

    fn touch(&self, touch: Touch) {
        if touch.is_first {
            self.name(touch.object);
            let begun = self.begin(touch.object);
            let now = begun.map(|(file, before)| (touch.object, file, before));
            self.strokes.borrow_mut().now = now;
        }
        if self.strokes.borrow().now.is_none() {
            return;
        }
        let brush = self.brush(touch.is_opposite);
        let at = Position::new(Sector::ORIGIN, touch.place);
        self.desk
            .in_scene(touch.object, |world, entity| put(world, entity, at, &brush));
    }

    fn rest(&self) {
        let Some((object, file, before)) = self.strokes.borrow_mut().now.take() else {
            return;
        };
        let after = self
            .desk
            .in_scene(object, |world, entity| world.get::<Paint>(entity).cloned());
        let Some(after) = after.flatten().filter(|after| !after.is_same(&before)) else {
            return;
        };
        self.write(&file, &after);
        let mut strokes = self.strokes.borrow_mut();
        strokes.future.clear();
        if strokes.past.len() == STEPS {
            strokes.past.remove(0);
        }
        strokes.past.push(Step {
            object,
            file,
            before,
            after,
        });
    }

    fn resize(&self, times: f32) {
        let [low, high] = SIZES;
        let size = self.radius.get_untracked() * f64::from(times);
        self.radius.set(size.clamp(low, high));
    }

    fn step(&self, is_back: bool) -> bool {
        let step = {
            let mut strokes = self.strokes.borrow_mut();
            let strokes = &mut *strokes;
            let (from, to) = if is_back {
                (&mut strokes.past, &mut strokes.future)
            } else {
                (&mut strokes.future, &mut strokes.past)
            };
            let Some(step) = from.pop() else {
                return false;
            };
            to.push(step.clone());
            step
        };
        let paint = if is_back { step.before } else { step.after };
        self.write(&step.file, &paint);
        self.desk.in_scene(step.object, |world, entity| {
            world.entity_mut(entity).insert(paint);
        });
        true
    }
}

fn body(desk: Desk) -> Element {
    let painter = Rc::new(Painter {
        desk,
        radius: signal(0.5),
        soft: signal(50.0),
        strength: signal(60.0),
        kind: signal(0),
        names: signal(plain()),
        erases: signal(false),
        strokes: RefCell::default(),
    });
    desk.hold_while_on(painter.clone());
    let own = Rc::clone(&painter);
    effect(move || {
        let selected = desk.selected().filter(|_| desk.is_on());
        untrack(|| selected.iter().for_each(|object| own.name(*object)));
    });
    let erases = painter.erases;
    let erase = kit::changing(
        move || (icons::ERASER, erases.get()),
        "Take paint away  ·  hold ⇧",
        move |_| erases.update(|on| *on = !*on),
    );
    let step = |icon, name, is_back| {
        let own = Rc::clone(&painter);
        kit::button(icon, name, move |_| _ = own.step(is_back))
    };
    let undo = step(icons::UNDO, "Undo a stroke", true);
    let redo = step(icons::REDO, "Redo a stroke", false);
    let says = || ("Drag over things".to_owned(), kit::LABEL);
    let head = kit::head(says, [erase, undo, redo]);
    let (names, kind) = (painter.names, painter.kind);
    let kinds = Dynamic::new(
        move || names.get(),
        move |names| {
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            kit::choice("Paint", &names, kind)
        },
    );
    let [low, high] = SIZES;
    let size = NumberField::new("Radius", painter.radius, low..=high);
    let size = size.precision(2).unlabelled().unit(" m");
    let slider = |name, value| {
        let slider = Slider::new(name, value, 0.0..=100.0);
        kit::row("", vec![(1.0, slider.precision(0).unit("%").into())])
    };
    let rows = [
        head,
        kit::row("Paint", vec![(1.0, kinds.into())]),
        kit::row("Radius  ·  [ ]", vec![(1.0, size.into())]),
        slider("Softness", painter.soft),
        slider("Strength", painter.strength),
    ];
    kit::plain(Flex::column().with(rows))
}
