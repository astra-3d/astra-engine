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
    Button, Dropdown, Dynamic, Flex, MenuEntry, NumberField, ScrollArea, Slider,
};
use ae_editor::kit::{self, icons};
use ae_editor::{Desk, Held, Panel, Touch, Writer};
use ae_gem_terrain::{
    Area, Falloff, Flattens, LAND, LAYERS, Land, LandBrush, Only, PageId, Picture, Press, Scale,
    Sculptor, ShownLand, Stamp,
};
use astra_engine_client::prelude::{Position, Sector, Vec3};
use astra_engine_client::scene::{Part, Value};

use bring::Bring;
use tools::{Course, Kind, TOOLS, switch};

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

/// A road that is shorter than this, in metres, was a click.
const SHORTEST: f32 = 5.0;

/// What goes on.
#[derive(Default)]
struct Strokes {
    sculptor: Option<Sculptor>,
    /// Where the stroke began, and the height there.
    first: Option<(Position, f32)>,
    /// Where the pointer was last.
    last: Option<Position>,
    /// Where a road goes.
    way: Vec<Position>,
    stamp: Option<Stamp>,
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
    /// Of roads and of rivers.
    courses: [Course; 2],
    /// Of stamps: how high, how far turned in degrees, and whether the next click takes one.
    press: Signal<f64>,
    turn: Signal<f64>,
    is_mirrored: Signal<bool>,
    takes: Signal<bool>,
    /// Whether the brush is bound to some ground, and to which.
    is_bound: Signal<bool>,
    /// So many kilometres are added to a side.
    adds: Signal<f64>,
    slope: [Signal<f64>; 2],
    heights: [Signal<f64>; 2],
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
            courses: [
                Course::new(8.0, 10.0, 0.0, "roads"),
                Course::new(12.0, 5.0, 3.0, "water"),
            ],
            press: signal(20.0),
            turn: signal(0.0),
            is_mirrored: signal(false),
            takes: signal(true),
            is_bound: signal(false),
            adds: signal(1.0),
            slope: [signal(0.0), signal(90.0)],
            heights: [signal(-12_000.0), signal(12_000.0)],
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
            only: self.is_bound.get_untracked().then(|| Only {
                slope: self.slope.map(|v| v.get_untracked() as f32),
                height: self.heights.map(|v| v.get_untracked() as f32),
            }),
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

    /// Adds level land along a side: along x or z, at its low or its high end.
    fn grow(&self, axis: usize, is_low: bool) {
        let count = self.values.adds.get_untracked().clamp(1.0, LONGEST) as u32;
        let done = self.with(|strokes| {
            let sculptor = strokes.sculptor.as_mut()?;
            let mut area = sculptor.land().bounds()?;
            let far = if is_low {
                -(count as i32)
            } else {
                area.size[axis] as i32
            };
            match axis {
                0 => area.first.x += far,
                _ => area.first.z += far,
            }
            area.size[axis] = count;
            let has_room = sculptor.add_sectors(area);
            sculptor.finish();
            Some((has_room, sculptor.land().clone()))
        });
        match done.flatten() {
            Some((true, land)) => self.save(&land),
            Some(_) => self.desk.tell("Land cannot be that large"),
            None => {}
        }
    }

    fn save(&self, land: &Land) {
        self.keeper.save(land.clone());
    }
}

/// A place as the editor counts it, from the middle of the first sector.
fn from_origin(at: Position) -> Vec3 {
    at - Position::new(Sector::ORIGIN, Vec3::ZERO)
}

/// The object with the land of the scene. It is followed.
fn land_of(desk: Desk) -> Option<astra_engine_client::scene::ObjectId> {
    desk.find(
        |desk, id| matches!(desk.setting(id, LAND, "file"), Some(Value::Text(f)) if !f.is_empty()),
    )
}

impl Held for Shaper {
    fn mark(&self) -> (f32, Color) {
        if let Some(course) = self.values.kind.get().course(self.values) {
            return (course.reach()[0], kit::EDGE);
        }
        let color = match self.values.kind.get() {
            Kind::Paint => kit::hex(COLORS[self.values.layer.get()]),
            Kind::Erase | Kind::Dig | Kind::Fill => Color::WHITE,
            _ => kit::EDGE,
        };
        (self.values.radius.get() as f32, color)
    }

    fn core(&self) -> f32 {
        if let Some(course) = self.values.kind.get().course(self.values) {
            let [all, own] = course.reach();
            return own / all.max(1e-3);
        }
        1.0 - self.values.soft.get() as f32 / 100.0
    }

    fn trail(&self) -> Option<(Vec<Vec3>, f32)> {
        let strokes = self.strokes.borrow();
        let kind = self.values.kind.get_untracked();
        if kind == Kind::Ramp {
            let ends = [strokes.first?.0, strokes.last?];
            let half = self.values.radius.get_untracked() as f32;
            return Some((ends.map(from_origin).into(), half));
        }
        let half = kind.course(self.values)?.way().width / 2.0;
        // A long one is drawn with fewer points.
        let step = strokes.way.len().div_ceil(500).max(1);
        let last = strokes.way.last().into_iter();
        let places = strokes.way.iter().step_by(step).chain(last);
        let mut places: Vec<Vec3> = places.copied().map(from_origin).collect();
        // The last one may be there twice, and then the line would have no direction there.
        places.dedup();
        Some((places, half))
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
        // How high what was taken for a stamp is.
        let mut is_taken = None;
        let done = self.with(|strokes| {
            let Some(sculptor) = &mut strokes.sculptor else {
                return Ok(());
            };
            if touch.is_first {
                let height = sculptor.height(at)?.unwrap_or(touch.place.y);
                strokes.first = Some((at, height));
                strokes.seed = strokes.seed.wrapping_add(1);
                strokes.way.clear();
                if kind == Kind::Cut {
                    return sculptor.remove_sector(at.sector);
                }
                if kind == Kind::Stamp {
                    if values.takes.get_untracked() {
                        strokes.stamp = sculptor.copy(at, brush.radius)?;
                        is_taken = strokes.stamp.as_ref().and_then(|stamp| stamp.height);
                        return Ok(());
                    }
                    let height = values.press.get_untracked() as f32;
                    let press = Press {
                        height: if touch.is_opposite { -height } else { height },
                        turn: (values.turn.get_untracked() as f32).to_radians(),
                        is_mirrored: values.is_mirrored.get_untracked(),
                    };
                    let stamp = strokes.stamp.as_ref();
                    return stamp.map_or(Ok(()), |stamp| sculptor.stamp(at, &brush, stamp, press));
                }
            }
            if kind.course(values).is_some() {
                strokes.way.push(at);
            }
            strokes.last = Some(at);
            let Some((_, height)) = strokes.first else {
                return Ok(());
            };
            let tool = kind.tool(values, touch.is_opposite, height, strokes.seed);
            tool.map_or(Ok(()), |tool| sculptor.touch(at, &brush, tool))
        });
        if let Some(height) = is_taken {
            batch(|| {
                values.press.set(f64::from(height));
                values.takes.set(false);
            });
        }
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
            let done = match (kind, ends) {
                (Kind::Ramp, Some(((from, _), to))) => {
                    sculptor.ramp(from, to, brush.radius * 2.0, brush.soft)
                }
                (_, Some(_)) => kind.course(values).map_or(Ok(()), |course| {
                    let far = |pair: &[Position]| (pair[1] - pair[0]).length();
                    if strokes.way.windows(2).map(far).sum::<f32>() < SHORTEST {
                        self.desk.tell("Hold the button and draw a longer line");
                        return Ok(());
                    }
                    sculptor.way(&strokes.way, &course.way())
                }),
                _ => Ok(()),
            };
            strokes.way.clear();
            if let Err(error) = done {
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
        if let Some(course) = self.values.kind.get_untracked().course(self.values) {
            return course.resize(times);
        }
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
    if kind == Kind::Stamp {
        rows.push(source(shaper));
    }
    rows.extend(kind.rows(values));
    if kind.course(values).is_none() && kind != Kind::Cut {
        rows.extend(brush_rows(values, kind));
    }
    // A road goes where it is drawn, whatever the ground is like.
    if !matches!(
        kind,
        Kind::Road | Kind::River | Kind::Ramp | Kind::Dig | Kind::Fill | Kind::Cut
    ) {
        rows.push(kit::title("Only some ground", []));
        rows.push(switch("On", values.is_bound));
        let two = |name, a, b| kit::row(name, vec![(1.0, a), (1.0, b)]);
        let [flat, steep] = values.slope;
        rows.push(two(
            "Slope",
            number("Least slope", flat, 0.0, 90.0, "°"),
            number("Most slope", steep, 0.0, 90.0, "°"),
        ));
        let metres = |name, value| {
            let field = number(name, value, -12_000.0, 12_000.0, " m");
            kit::row(name, vec![(1.0, field)])
        };
        let [low, high] = values.heights;
        rows.extend([metres("Lowest", low), metres("Highest", high)]);
    }
    rows.push(kit::title("Larger land", []));
    let adds = number("Kilometres", values.adds, 1.0, LONGEST, " km");
    rows.push(kit::row("Add", vec![(1.0, adds)]));
    let sides = [
        ("West", 0, true),
        ("East", 0, false),
        ("North", 1, true),
        ("South", 1, false),
    ];
    let sides = sides.map(|(name, axis, is_low)| {
        let own = Rc::clone(shaper);
        let add = move || own.grow(axis, is_low);
        (1.0, Button::new(name, add).into())
    });
    rows.push(kit::row("", sides.into()));
    Flex::column().with(rows)
}

/// How large the brush is, and how it works.
fn brush_rows(values: Values, kind: Kind) -> Vec<Element> {
    let mut rows = vec![kit::title("Brush", [])];
    let [low, high] = SIZES;
    rows.push(kit::row(
        "Radius  ·  [ ]",
        vec![(1.0, number("Radius", values.radius, low, high, " m"))],
    ));
    if !matches!(kind, Kind::Ramp | Kind::Dig | Kind::Fill) {
        rows.push(slider("Strength", values.strength));
    }
    rows.push(slider("Softness", values.soft));
    let falloffs = ["Smooth", "Straight", "Round", "Sharp"];
    rows.push(kit::row(
        "Edge",
        vec![(1.0, kit::choice("Edge", &falloffs, values.falloff))],
    ));
    rows.push(switch("Square", values.is_square));
    rows
}

/// Where a stamp comes from: from land, or from a picture.
fn source(shaper: &Rc<Shaper>) -> Element {
    let values = shaper.values;
    let says = move || {
        let text = if values.takes.get() {
            "Click the land that it is taken from"
        } else {
            "Click where it goes"
        };
        (text.to_owned(), kit::LABEL)
    };
    let take = move || (icons::COPY, values.takes.get());
    let take = kit::changing(take, "Take it from land", move |_| values.takes.set(true));
    let own = Rc::clone(shaper);
    let open = kit::button(icons::OPEN, "Take it from a picture", move |cx| {
        let files = untrack(|| own.desk.files(&["png", "tif", "tiff", "r16", "raw"]));
        if files.is_empty() {
            return own.desk.tell("The project has no pictures yet");
        }
        let entries = files.into_iter().map(|path| {
            let (own, name) = (Rc::clone(&own), path.clone());
            MenuEntry::item(name, None, move |_| {
                match Stamp::open(own.desk.folder().join(&path)) {
                    Ok(stamp) => {
                        own.strokes.borrow_mut().stamp = Some(stamp);
                        values.takes.set(false);
                    }
                    Err(error) => own.desk.tell(format!("{path} could not be read: {error}")),
                }
            })
        });
        Dropdown::new(entries.collect()).open(cx);
    });
    kit::head(says, [take, open])
}

fn slider(name: &'static str, value: Signal<f64>) -> Element {
    let slider = Slider::new(name, value, 0.0..=100.0);
    kit::row("", vec![(1.0, slider.precision(0).unit("%").into())])
}
