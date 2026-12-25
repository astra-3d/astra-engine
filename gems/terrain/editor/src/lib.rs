//! The mode "Terrain" of the editor: it makes land, shapes it, and paints its layers.
//!
//! ```no_run
//! # fn game() -> astra_engine_client::prelude::App { astra_engine_client::prelude::App::new() }
//! let project = ae_editor::Project::new("my-game", game).panel(ae_gem_terrain_editor::panel());
//! ```
//!
//! # Network
//!
//! Nothing here replicates or persists, apart from the files of the land.

mod bring;
mod tools;

use std::cell::RefCell;
use std::rc::Rc;

use ae_editor::astra::Color;
use ae_editor::astra::reactive::{Signal, batch, signal, untrack};
use ae_editor::astra::ui::Element;
use ae_editor::astra::widgets::{
    Button, Dropdown, Dynamic, Flex, MenuEntry, NumberField, ScrollArea, Slider, Toggle,
};
use ae_editor::kit::{self, icons};
use ae_editor::{Desk, Held, Panel, Touch, Writer};
use ae_gem_terrain::{
    Area, Falloff, Flattens, LAND, LAYERS, Land, LandBrush, PageId, Picture, Scale, Sculptor,
    ShownLand,
};
use astra_engine_client::prelude::{Position, Sector, Vec3};
use astra_engine_client::scene::{Part, Value};

use bring::Bring;
use tools::{Kind, TOOLS};

/// The smallest and largest brush, in metres.
const SIZES: [f64; 2] = [2.0, 2000.0];
/// The longest side of new land, in sectors.
const LONGEST: f64 = 1024.0;
/// The colours of the [`LAYERS`] here.
const COLORS: [u32; LAYERS.len()] = [
    0x006F_A84B,
    0x008D_8A85,
    0x00D9_BE82,
    0x00EE_F3F7,
    0x003E_6B35,
    0x00A8_7B62,
    0x005A_5D63,
    0x003F_8CF0,
];

/// The mode with all tools, for [`Project::panel`](ae_editor::Project::panel).
pub fn panel() -> Panel {
    Panel::new("Terrain", icons::MOUNTAINS, body).mode()
}

/// What goes on.
#[derive(Default)]
struct Strokes {
    sculptor: Option<Sculptor>,
    /// Where the stroke began, and the height there.
    first: Option<(Position, f32)>,
    /// Where the pointer was last.
    last: Option<Position>,
    /// Another one for each stroke, so that noise and rain are never the same.
    seed: u32,
}

/// The values of all tools. Copies have the same ones.
#[derive(Clone, Copy)]
struct Values {
    kind: Signal<Kind>,
    layer: Signal<usize>,
    radius: Signal<f64>,
    soft: Signal<f64>,
    strength: Signal<f64>,
    falloff: Signal<usize>,
    is_square: Signal<bool>,
    flattens: Signal<usize>,
    step: Signal<f64>,
    hills: Signal<f64>,
    height: Signal<f64>,
    steep: Signal<f64>,
    drops: Signal<f64>,
}

impl Values {
    fn new() -> Self {
        Self {
            kind: signal(Kind::Raise),
            layer: signal(1),
            radius: signal(40.0),
            soft: signal(70.0),
            strength: signal(40.0),
            falloff: signal(0),
            is_square: signal(false),
            flattens: signal(0),
            step: signal(5.0),
            hills: signal(60.0),
            height: signal(10.0),
            steep: signal(35.0),
            drops: signal(4.0),
        }
    }

    fn brush(self) -> LandBrush {
        const ALL: [Falloff; 4] = [
            Falloff::Smooth,
            Falloff::Straight,
            Falloff::Round,
            Falloff::Sharp,
        ];
        LandBrush {
            radius: self.radius.get_untracked() as f32,
            soft: self.soft.get_untracked() as f32 / 100.0,
            falloff: ALL[self.falloff.get_untracked().min(3)],
            strength: self.strength.get_untracked() as f32 / 100.0,
            is_square: self.is_square.get_untracked(),
        }
    }

    fn flattens(self) -> Flattens {
        [Flattens::Both, Flattens::Low, Flattens::High][self.flattens.get_untracked().min(2)]
    }
}

struct Shaper {
    desk: Desk,
    values: Values,
    strokes: RefCell<Strokes>,
    keeper: Writer<Land>,
}

impl Shaper {
    /// Works on the land of the scene. None if there is none.
    fn with<R>(&self, work: impl FnOnce(&mut Strokes) -> R) -> Option<R> {
        let desk = self.desk;
        let object = untrack(|| land_of(desk))?;
        let mut strokes = self.strokes.borrow_mut();
        desk.in_scene(object, |world, _| {
            let land = world.get_resource::<ShownLand>()?.land.as_ref()?;
            let is_same = |s: &Sculptor| s.land().is_same(land);
            if !strokes.sculptor.as_ref().is_some_and(is_same) {
                strokes.sculptor = Some(Sculptor::new(land.clone()));
            }
            Some(work(&mut strokes))
        })?
    }

    fn save(&self, land: &Land) {
        self.keeper.save(land.clone());
    }
}

/// The object with the land of the scene. It is followed.
fn land_of(desk: Desk) -> Option<astra_engine_client::scene::ObjectId> {
    desk.find(
        |desk, id| matches!(desk.setting(id, LAND, "file"), Some(Value::Text(f)) if !f.is_empty()),
    )
}

impl Held for Shaper {
    fn mark(&self) -> (f32, Color) {
        let color = match self.values.kind.get() {
            Kind::Paint => kit::hex(COLORS[self.values.layer.get()]),
            Kind::Erase | Kind::Dig | Kind::Fill => Color::WHITE,
            _ => kit::EDGE,
        };
        (self.values.radius.get() as f32, color)
    }

    fn touch(&self, touch: Touch) {
        if touch.is_first {
            if let Some(error) = self.keeper.trouble() {
                self.desk
                    .tell(format!("The land could not be saved: {error}"));
            }
            if untrack(|| land_of(self.desk)) != Some(touch.object) {
                self.desk.tell("This is not land");
                return;
            }
        }
        let values = self.values;
        let (kind, brush) = (values.kind.get_untracked(), values.brush());
        let at = Position::new(Sector::ORIGIN, touch.place);
        let done = self.with(|strokes| {
            let Some(sculptor) = &mut strokes.sculptor else {
                return Ok(());
            };
            if touch.is_first {
                let height = sculptor.height(at)?.unwrap_or(touch.place.y);
                strokes.first = Some((at, height));
                strokes.seed = strokes.seed.wrapping_add(1);
            }
            strokes.last = Some(at);
            let Some((_, height)) = strokes.first else {
                return Ok(());
            };
            let tool = kind.tool(values, touch.is_opposite, height, strokes.seed);
            tool.map_or(Ok(()), |tool| sculptor.touch(at, &brush, tool))
        });
        if let Some(Err(error)) = done {
            self.desk
                .tell(format!("The land could not be read: {error}"));
        }
    }

    fn is_for_ground(&self) -> bool {
        true
    }

    fn goes_on(&self) -> bool {
        self.values.kind.get_untracked().sprays()
    }

    fn rest(&self) {
        let values = self.values;
        let (kind, brush) = (values.kind.get_untracked(), values.brush());
        let land = self.with(|strokes| {
            let ends = strokes.first.take().zip(strokes.last.take());
            let sculptor = strokes.sculptor.as_mut()?;
            if let (Kind::Ramp, Some(((from, _), to))) = (kind, ends)
                && let Err(error) = sculptor.ramp(from, to, brush.radius * 2.0, brush.soft)
            {
                self.desk
                    .tell(format!("The land could not be read: {error}"));
            }
            sculptor.finish().then(|| sculptor.land().clone())
        });
        if let Some(land) = land.flatten() {
            self.save(&land);
        }
    }

    fn resize(&self, times: f32) {
        let [low, high] = SIZES;
        let size = self.values.radius.get_untracked() * f64::from(times);
        self.values.radius.set(size.clamp(low, high));
    }

    fn step(&self, is_back: bool) -> bool {
        let land = self.with(|strokes| {
            let sculptor = strokes.sculptor.as_mut()?;
            sculptor.step(is_back).then(|| sculptor.land().clone())
        });
        let land = land.flatten();
        if let Some(land) = &land {
            self.save(land);
        }
        land.is_some()
    }
}

fn body(desk: Desk) -> Element {
    // Several strokes may be in it already.
    let save = |land: &Land| {
        if land.is_unsaved() {
            land.save()
        } else {
            Ok(())
        }
    };
    let shaper = Rc::new(Shaper {
        desk,
        values: Values::new(),
        strokes: RefCell::default(),
        keeper: Writer::new(save),
    });
    desk.hold_while_on(shaper.clone());
    let new = Plan::new();
    let bring = Bring::new(desk);
    let kind = shaper.values.kind;
    let tool = move || (land_of(desk).map(|_| kind.get()), bring.stage());
    let all = Dynamic::new(tool, move |(tool, _)| {
        if let Some(kind) = tool {
            untrack(|| shape(&shaper, *kind, bring))
        } else {
            untrack(|| make(desk, new, bring))
        }
    });
    kit::plain(ScrollArea::new().with(all))
}

/// What new land will be like.
#[derive(Clone, Copy)]
struct Plan {
    /// In sectors.
    size: [Signal<f64>; 2],
    low: Signal<f64>,
    high: Signal<f64>,
}

impl Plan {
    fn new() -> Self {
        Self {
            size: [signal(8.0), signal(8.0)],
            low: signal(-200.0),
            high: signal(2000.0),
        }
    }

    fn make(self, desk: Desk) {
        let size = self
            .size
            .map(|n| n.get_untracked().clamp(1.0, LONGEST) as u32);
        let first = size.map(|n| -(n as i32 / 2));
        let area = Area {
            first: Sector::new(first[0], first[1]),
            size,
        };
        let [low, high] = [self.low, self.high].map(|v| v.get_untracked() as f32);
        if high <= low {
            return desk.tell("The highest place has to be above the lowest one");
        }
        let path = free_folder(desk);
        let folder = desk.folder();
        let made = Land::create(folder.join(&path), Scale::for_range(low, high), area);
        if let Err(error) = made {
            return desk.tell(format!("{path} could not be made: {error}"));
        }
        place(desk, &path);
    }
}

/// A folder of the project for land that is not there yet.
fn free_folder(desk: Desk) -> String {
    let path = |i: u32| match i {
        1 => "land/land".to_owned(),
        _ => format!("land/land-{i}"),
    };
    let folder = desk.folder();
    let free = (1..).map(path).find(|p| !folder.join(p).exists());
    free.unwrap_or_default()
}

/// Puts the land in a folder of the project into the scene.
fn place(desk: Desk, folder: &str) {
    let mut part = Part::new(LAND);
    let file = format!("{folder}/land.index");
    part.settings.insert("file".into(), Value::Text(file));
    // A project says with the name which material its land has at first.
    let materials = untrack(|| desk.files(&["amaterial"]));
    let mut names = materials.into_iter();
    if let Some(own) = names.find(|m| m.rsplit('/').next() == Some("land.amaterial")) {
        part.settings.insert("material".into(), Value::Text(own));
    }
    desk.add("Land", vec![part]);
    // Over the hills around the middle, so that the eye is not below them.
    let high = Land::open(desk.folder().join(folder))
        .ok()
        .and_then(|land| {
            let sides = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
            let pages = sides.map(|(x, z)| {
                let at = Position::new(Sector::ORIGIN, Vec3::new(x, 0.0, z));
                land.read(PageId::at(at, 1))
            });
            let highest = pages
                .into_iter()
                .flatten()
                .map(|page| page.range[1])
                .max()?;
            Some(land.scale().metres(highest))
        });
    desk.look_at(Vec3::Y * high.unwrap_or(0.0), 350.0);
}

fn number(
    name: &'static str,
    value: Signal<f64>,
    low: f64,
    high: f64,
    unit: &'static str,
) -> Element {
    let field = NumberField::new(name, value, low..=high);
    field.precision(0).unlabelled().unit(unit).into()
}

/// What is shown while there is no land.
fn make(desk: Desk, new: Plan, bring: Bring) -> Element {
    let [x, z] = new.size;
    let sizes = [1.0, 8.0, 64.0, 512.0].map(|n: f64| {
        let choose = move || {
            batch(|| {
                x.set(n);
                z.set(n);
            });
        };
        (1.0, Button::new(format!("{n:.0}"), choose).into())
    });
    let km = |name, value| number(name, value, 1.0, LONGEST, " km");
    let metres = |name, value| number(name, value, -12_000.0, 12_000.0, " m");
    let rows = [
        kit::title("New land", []),
        kit::row("Side, km", sizes.into()),
        kit::row("Size", vec![(1.0, km("Width", x)), (1.0, km("Depth", z))]),
        kit::row(
            "Heights",
            vec![
                (1.0, metres("Lowest", new.low)),
                (1.0, metres("Highest", new.high)),
            ],
        ),
        kit::row(
            "",
            vec![(1.0, Button::new("Make land", move || new.make(desk)).into())],
        ),
        bring.element(),
    ];
    Flex::column().with(rows)
}

/// The tools for land that is there.
fn shape(shaper: &Rc<Shaper>, kind: Kind, bring: Bring) -> Element {
    let values = shaper.values;
    let step = |icon, name, is_back| {
        let own = Rc::clone(shaper);
        kit::button(icon, name, move |_| _ = own.step(is_back))
    };
    let undo = step(icons::UNDO, "Undo a stroke", true);
    let redo = step(icons::REDO, "Redo a stroke", false);
    let own = Rc::clone(shaper);
    let out = kit::button(icons::SAVE, "Write a picture", move |cx| {
        let land = own.with(|strokes| strokes.sculptor.as_ref().map(|s| s.land().clone()));
        let Some(land) = land.flatten() else { return };
        let entry = |name: &'static str, picture| {
            let land = land.clone();
            MenuEntry::item(name, None, move |cx| bring.write(cx, land.clone(), picture))
        };
        let layers = LAYERS.iter().enumerate();
        let layers = layers.map(|(i, name)| entry(name, Picture::Layer(i)));
        let all = std::iter::once(entry("Heights", Picture::Heights)).chain(layers);
        Dropdown::new(all.collect()).open(cx);
    });
    let mut rows = vec![kit::title(kind.name(), [undo, redo, out])];
    rows.extend(bring.running());
    for some in TOOLS.chunks(6) {
        let all = some.iter().map(|kind| {
            let is_on = move || (kind.icon(), values.kind.get() == *kind);
            let tool = kit::changing(is_on, kind.name(), move |_| values.kind.set(*kind));
            (-30.0, tool)
        });
        rows.push(kit::row("", all.collect()));
    }
    rows.extend(kind.rows(values));
    rows.push(kit::title("Brush", []));
    let [low, high] = SIZES;
    rows.push(kit::row(
        "Radius  ·  [ ]",
        vec![(1.0, number("Radius", values.radius, low, high, " m"))],
    ));
    rows.push(slider("Strength", values.strength));
    rows.push(slider("Softness", values.soft));
    let falloffs = ["Smooth", "Straight", "Round", "Sharp"];
    rows.push(kit::row(
        "Edge",
        vec![(1.0, kit::choice("Edge", &falloffs, values.falloff))],
    ));
    let square = Toggle::new(values.is_square).named("Square");
    rows.push(kit::row("Square", vec![(-44.0, square.into())]));
    Flex::column().with(rows)
}

fn slider(name: &'static str, value: Signal<f64>) -> Element {
    let slider = Slider::new(name, value, 0.0..=100.0);
    kit::row("", vec![(1.0, slider.precision(0).unit("%").into())])
}
