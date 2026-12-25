//! The part of a scene that lets an object follow a behaviour.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use astra_engine::prelude::*;
use astra_engine::scene::{AddPart, ObjectId, Objects, PartKind, Property, Settings, Shown};
use astra_engine::scene::{Holds as Has, Value};

use super::brain::Brain;
use super::file::{Behaviour, MindError};
use super::kinds::{Abilities, Thing};
use super::ready::Ready;

/// The key of the part that lets an object follow a behaviour.
pub const BEHAVIOUR: &str = "behaviour";

const NUMBER: &str = "A number";
const OBJECT: &str = "An object";

const OWN: &[Property] = &[
    Property::new("name", "Name", "A value of the behaviour.", Has::Text("")),
    Property::new("is", "Is", "What it is.", Has::Choice(&[NUMBER, OBJECT])),
    Property::number(
        "number",
        "Number",
        "1 is on, and 0 is off.",
        0.0,
        (-1e9, 1e9),
        "",
    )
    .only("is", &[NUMBER]),
    Property::new("object", "Object", "Of this scene.", Has::Object).only("is", &[OBJECT]),
];

const PROPERTIES: &[Property] = &[
    Property::new(
        "file",
        "File",
        "A file of the project with states, and the ways between them.",
        Has::File(&["abehaviour"]),
    ),
    Property::new(
        "values",
        "Values",
        "What is different for this object, such as where it walks.",
        Has::List {
            of: &[Property::new(
                Settings::ITEM,
                "Value",
                "A value of the behaviour, and what it is here.",
                Has::Group(OWN),
            )],
            default: &[] as &[Value],
        },
    ),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum First {
    Number(f32),
    Object(ObjectId),
}

/// An object that is to get a brain.
#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct Wants {
    file: String,
    values: Vec<(String, First)>,
}

fn wants(set: &Settings<'_>) -> Wants {
    let values = set.list("values").filter_map(|item| {
        let own = item.group(Settings::ITEM);
        let first = match own.choice("is") {
            OBJECT => First::Object(own.object("object")?),
            _ => First::Number(own.number("number")),
        };
        Some((own.text("name").to_owned(), first))
    });
    Wants {
        file: set.text("file").to_owned(),
        values: values.collect(),
    }
}

/// The behaviours that were read.
#[derive(Resource, Default)]
pub(crate) struct Library(HashMap<(PathBuf, Option<SystemTime>), Option<Arc<Ready>>>);

/// Reads a behaviour with all files inside of it, and finds everything that it names.
///
/// # Errors
///
/// If a file cannot be read, or names something that is not there.
pub fn load(folder: &Path, file: &str, can: &Abilities) -> Result<Ready, MindError> {
    let read = |file: &str| Behaviour::read(folder.join(file));
    Ready::new(&read(file)?.whole(&read)?, can)
}

pub(crate) fn add(app: &mut App) {
    app.init_resource::<Library>()
        .init_resource::<Abilities>()
        .add_part(PartKind::with(
            BEHAVIOUR,
            "Behaviour",
            "It does what a drawing with states says. That is for characters, and as good for \
             doors, quests and rounds.",
            PROPERTIES,
            |world, entity, set, _| {
                let wants = wants(set);
                let mut entity = world.entity_mut(entity);
                // Nothing begins again if nothing has changed.
                if entity.get::<Wants>() != Some(&wants) {
                    entity.remove::<Brain>().insert(wants);
                }
            },
            |world, entity| {
                world.entity_mut(entity).remove::<(Brain, Wants)>();
            },
        ));
}

/// `Changed` is true for new ones too.
type New = (Changed<Wants>, Without<Brain>);

/// Gives brains to those who want one.
pub(crate) fn wake(
    new: Query<(Entity, &Wants), New>,
    objects: Objects<'_, '_>,
    shown: Option<Res<Shown>>,
    can: Res<Abilities>,
    mut library: ResMut<Library>,
    mut commands: Commands,
) {
    for (entity, wants) in &new {
        if wants.file.is_empty() {
            continue;
        }
        let folder = shown.as_ref().map_or(Path::new(""), |s| s.folder());
        let path = folder.join(&wants.file);
        let changed = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let plan = library.0.entry((path, changed)).or_insert_with(|| {
            let read = load(folder, &wants.file, &can);
            let read = read.inspect_err(|error| log::error!(file = wants.file, "{error}"));
            read.ok().map(Arc::new)
        });
        let Some(plan) = plan.clone() else { continue };
        let mut brain = Brain::new(&wants.file, plan);
        for (name, first) in &wants.values {
            let thing = match first {
                First::Number(number) => Thing::Number(*number),
                First::Object(id) => objects.entity(entity, *id).into(),
            };
            if !brain.set(name, thing) && !name.is_empty() {
                log::warn!(file = wants.file, "there is no value \"{name}\"");
            }
        }
        commands.entity(entity).insert(brain);
    }
}

/// Gives another behaviour to all who follow this file of the project, as if it had been changed.
/// They go on in the states in which they are. That is how an editor shows a change at once.
///
/// # Errors
///
/// If it cannot be followed. Then all go on as before.
pub fn change_behaviour(
    world: &mut World,
    file: &str,
    behaviour: &Behaviour,
) -> Result<(), MindError> {
    let folder = world.get_resource::<Shown>().map(|s| s.folder().to_owned());
    let folder = folder.unwrap_or_default();
    let read = |file: &str| Behaviour::read(folder.join(file));
    let whole = behaviour.clone().whole(&read)?;
    let plan = Arc::new(Ready::new(&whole, world.resource::<Abilities>())?);
    for mut brain in world.query::<&mut Brain>().iter_mut(world) {
        if brain.file() == file {
            brain.follow(Arc::clone(&plan));
        }
    }
    Ok(())
}
