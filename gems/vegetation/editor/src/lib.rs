//! The mode "Vegetation" of the editor: it paints plants, and sets the rules by which they grow.
//!
//! ```no_run
//! # fn game() -> astra_engine_client::prelude::App { astra_engine_client::prelude::App::new() }
//! let project = ae_editor::Project::new("my-game", game).panel(ae_gem_vegetation_editor::panel());
//! ```
//!
//! # Network
//!
//! Nothing here replicates or persists, apart from the files of the plants.

mod kinds;
mod planter;

use std::rc::Rc;

use ae_editor::astra::reactive::{Signal, signal, untrack};
use ae_editor::astra::ui::Element;
use ae_editor::astra::widgets::{
    Dropdown, Dynamic, Flex, MenuEntry, NumberField, ScrollArea, Slider,
};
use ae_editor::kit::{self, Icon, icons};
use ae_editor::{Desk, Panel};
use ae_gem_vegetation::{Garden, PLANTS, PlantKind, PlantsFile, ShownPlants};
use astra_engine_client::scene::{ObjectId, Part, Value};

use planter::Planter;

/// The smallest and largest brush, in metres.
const SIZES: [f64; 2] = [0.5, 500.0];

/// The mode with all tools, for [`Project::panel`](ae_editor::Project::panel).
pub fn panel() -> Panel {
    Panel::new("Vegetation", icons::PLANT, body).mode()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Paint,
    One,
    Erase,
    Change,
    Move,
    Grow,
}

const TOOLS: [Tool; 6] = [
    Tool::Paint,
    Tool::One,
    Tool::Erase,
    Tool::Change,
    Tool::Move,
    Tool::Grow,
];

impl Tool {
    fn name(self) -> &'static str {
        match self {
            Self::Paint => "Paint plants",
            Self::One => "Plant one",
            Self::Erase => "Take plants away",
            Self::Change => "Turn plants into these",
            Self::Move => "Move a plant",
            Self::Grow => "Let them grow again",
        }
    }
    fn icon(self) -> Icon {
        match self {
            Self::Paint => icons::BRUSH,
            Self::One => icons::TREE,
            Self::Erase => icons::ERASER,
            Self::Change => icons::SWAP,
            Self::Move => icons::MOVE,
            Self::Grow => icons::LEAF,
        }
    }
}

/// What is set in the panel. Copies are the same.
#[derive(Clone, Copy)]
struct Values {
    tool: Signal<Tool>,
    radius: Signal<f64>,
    strength: Signal<f64>,
    /// What new plants may stand on.
    on_land: Signal<bool>,
    on_objects: Signal<bool>,
    /// The kinds that the brush works with.
    held: Signal<Vec<u8>>,
    /// The kind whose values are shown.
    shown: Signal<Option<u8>>,
    /// Goes up when kinds come or go.
    list: Signal<u32>,
}

/// The object with the plants of the scene, and its file. It is followed.
fn file_of(desk: Desk) -> Option<(ObjectId, String)> {
    let file = |id| match desk.setting(id, PLANTS, "file") {
        Some(Value::Text(file)) if !file.is_empty() => Some(file),
        _ => None,
    };
    let id = desk.find(|_, id| file(id).is_some())?;
    Some((id, file(id)?))
}

/// The plants of the scene, as the scene itself has them.
fn garden_of(desk: Desk) -> Option<Garden> {
    let (object, file) = untrack(|| file_of(desk))?;
    let folder = desk.folder().join(file);
    let folder = folder.parent()?;
    desk.in_scene(object, |world, entity| {
        let shown = world.get_resource::<ShownPlants>()?;
        let is_it = |garden: &&Garden| garden.folder() == folder;
        if let Some(garden) = shown.garden.as_ref().filter(is_it) {
            return Some(garden.clone());
        }
        // The scene has not been drawn since it got them.
        world.get::<PlantsFile>(entity)?;
        let garden = Garden::open(folder).ok()?;
        world.insert_resource(ShownPlants {
            garden: Some(garden.clone()),
            entity: Some(entity),
        });
        Some(garden)
    })?
}

/// Adds a kind with a model, and a garden if the scene has none.
fn add_kind(desk: Desk, values: Values, model: &str) {
    let name = model.rsplit('/').next().unwrap_or(model);
    let name = name.rsplit_once('.').map_or(name, |(name, _)| name);
    let mut kind = PlantKind {
        name: name.replace(['-', '_'], " "),
        models: vec![model.to_owned()],
        ..PlantKind::default()
    };
    if let Some(garden) = garden_of(desk) {
        let Some(id) = garden.free_id() else {
            return desk.tell("There are 256 kinds already");
        };
        kind.id = id;
        let mut kinds = garden.kinds().to_vec();
        kinds.push(kind);
        garden.set_kinds(kinds);
        if let Err(error) = garden.save() {
            desk.tell(format!("The plants could not be saved: {error}"));
        }
        values.held.set(vec![id]);
        values.shown.set(Some(id));
        values.list.update(|n| *n += 1);
        return;
    }
    let path = |i: u32| match i {
        1 => "plants/plants".to_owned(),
        _ => format!("plants/plants-{i}"),
    };
    let folder = desk.folder();
    let free = (1..).map(path).find(|path| !folder.join(path).exists());
    let path = free.unwrap_or_default();
    if let Err(error) = Garden::create(folder.join(&path), vec![kind]) {
        return desk.tell(format!("{path} could not be made: {error}"));
    }
    let mut part = Part::new(PLANTS);
    let file = Value::Text(format!("{path}/kinds.aplants"));
    part.settings.insert("file".into(), file);
    desk.add("Plants", vec![part]);
    values.held.set(vec![0]);
    values.shown.set(Some(0));
    values.list.update(|n| *n += 1);
}

/// A menu with the models of the project.
fn choose_model(
    desk: Desk,
    cx: &mut ae_editor::astra::ui::EventCx<'_>,
    take: impl Fn(&str) + Clone + 'static,
) {
    let models = untrack(|| desk.files(&["glb", "gltf"]));
    if models.is_empty() {
        return desk.tell("The project has no models yet. Put files with the ending .glb into it.");
    }
    let entries = models.into_iter().map(|path| {
        let (take, own) = (take.clone(), path.clone());
        MenuEntry::item(path, None, move |_| take(&own))
    });
    Dropdown::new(entries.collect()).open(cx);
}

fn body(desk: Desk) -> Element {
    let values = Values {
        tool: signal(Tool::Paint),
        radius: signal(5.0),
        strength: signal(50.0),
        on_land: signal(true),
        on_objects: signal(true),
        held: signal(vec![]),
        shown: signal(None),
        list: signal(0),
    };
    let planter = Rc::new(Planter::new(desk, values));
    desk.hold_while_on(planter.clone());
    let key = move || {
        let file = file_of(desk);
        (file, values.list.get(), values.shown.get())
    };
    let all = Dynamic::new(key, move |_| untrack(|| shown(desk, values, &planter)));
    kit::plain(ScrollArea::new().with(all))
}

fn number(
    name: &'static str,
    value: Signal<f64>,
    [low, high]: [f64; 2],
    unit: &'static str,
    digits: usize,
) -> Element {
    let field = NumberField::new(name, value, low..=high);
    field.precision(digits).unlabelled().unit(unit).into()
}

fn slider(name: &'static str, value: Signal<f64>) -> Element {
    let slider = Slider::new(name, value, 0.0..=100.0);
    kit::row("", vec![(1.0, slider.precision(0).unit("%").into())])
}

fn shown(desk: Desk, values: Values, planter: &Rc<Planter>) -> Element {
    let garden = garden_of(desk);
    let kinds = garden.as_ref().map(Garden::kinds).unwrap_or_default();
    let is_there = |id: u8| kinds.iter().any(|kind| kind.id == id);
    // Another scene has other kinds.
    if !values.shown.get_untracked().is_some_and(is_there) {
        let first = kinds.first().map(|kind| kind.id);
        values.shown.set(first);
        values.held.set(first.into_iter().collect());
    }
    let add = kit::button(icons::PLUS, "Add a kind of plant", move |cx| {
        choose_model(desk, cx, move |model| add_kind(desk, values, model));
    });
    let Some(garden) = garden.filter(|_| !kinds.is_empty()) else {
        let hint = kit::title("Add a model to begin", []);
        return Flex::column().with([kit::title("Plants", [add]), hint]);
    };
    let step = |icon, name, is_back| {
        let own = Rc::clone(planter);
        kit::button(icon, name, move |_| _ = own.go(is_back))
    };
    let undo = step(icons::UNDO, "Undo a stroke", true);
    let redo = step(icons::REDO, "Redo a stroke", false);
    let name = move || (values.tool.get().name().to_owned(), kit::TITLE);
    let tools = TOOLS.iter().map(|tool| {
        let is_on = move || (tool.icon(), values.tool.get() == *tool);
        let button = kit::changing(is_on, tool.name(), move |_| values.tool.set(*tool));
        (-30.0, button)
    });
    let mut rows = vec![
        kit::head(name, [undo, redo]),
        kit::row("", tools.collect()),
        kit::row(
            "Radius  ·  [ ]",
            vec![(1.0, number("Radius", values.radius, SIZES, " m", 1))],
        ),
        slider("Strength", values.strength),
        kinds::toggle("On land", values.on_land),
        kinds::toggle("On objects", values.on_objects),
        kit::title("Plants", [add]),
    ];
    rows.extend(
        kinds
            .iter()
            .map(|kind| kinds::line(desk, values, planter, kind)),
    );
    let shown = values.shown.get_untracked();
    if let Some(kind) = kinds.iter().find(|kind| Some(kind.id) == shown) {
        rows.extend(kinds::settings(desk, values, planter, &garden, kind));
    }
    Flex::column().with(rows)
}
