//! When scripts run.

use std::any::{TypeId, type_name};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::{Mutex, PoisonError};

use ae_app::{App, FixedUpdate, Update};
use ae_core::log;
use ae_ecs::name::Name;
use ae_ecs::prelude::*;
use ae_platform::Input;
use ae_render::Smooth;
use ae_scene::{AddPart, Follow, PartKind};
use ae_world::{Sector, Transform};

use crate::field::{List, sentence, words};
use crate::{Me, Meeting, Meetings, Script};

/// A script on an entity.
#[derive(Component)]
pub(crate) struct Live<S: Script> {
    /// None while it runs, so that it can have the world for itself.
    pub script: Option<S>,
    is_started: bool,
}

/// The part of [`FixedUpdate`] and [`Update`] in which scripts run. Children follow their
/// parents after it.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Scripts;

/// The part of [`FixedUpdate`] in which scripts are told about [`Meetings`]. Everything has
/// moved by then.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Reactions;

/// All scripts start before the first of them runs, so that they can find each other.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
struct Starts;

type End = fn(&mut World);

/// The kinds of scripts that an application has.
#[derive(Resource, Default)]
struct Ends(Vec<(TypeId, End)>);

/// Objects that a script has destroyed. They go when it has done what it does now.
#[derive(Resource, Default)]
pub(crate) struct Doomed(pub Vec<Entity>);

/// Lets one script of an entity do something.
fn call<S: Script>(
    world: &mut World,
    entity: Entity,
    is_tick: bool,
    what: &str,
    call: impl FnOnce(&mut S, &mut Me<'_>),
) {
    let Some(mut live) = world.get_mut::<Live<S>>(entity) else {
        return;
    };
    let Some(mut script) = live.script.take() else {
        return;
    };
    let mut me = Me::new(world, entity, is_tick);
    let done = catch_unwind(AssertUnwindSafe(|| call(&mut script, &mut me)));
    if let Err(panic) = done {
        // The message of a panic does not say on which object it was.
        let object = world.get::<Name>(entity).map_or("?", Name::as_str);
        log::error!("{}::{what} on \"{object}\" failed", S::NAME);
        resume_unwind(panic);
    }
    if let Some(mut live) = world.get_mut::<Live<S>>(entity) {
        live.script = Some(script);
    }
    let gone = world
        .get_resource_mut::<Doomed>()
        .map(|mut d| std::mem::take(&mut d.0));
    for entity in gone.unwrap_or_default() {
        ae_scene::despawn(world, entity);
    }
}

type Found<'s, S> = &'s mut QueryState<(Entity, &'static Live<S>)>;

fn start<S: Script>(world: &mut World, found: Found<'_, S>, mut new: Local<Vec<Entity>>) {
    let all = found.iter(world).filter(|(_, live)| !live.is_started);
    new.extend(all.map(|(entity, _)| entity));
    for entity in new.drain(..) {
        if let Some(mut live) = world.get_mut::<Live<S>>(entity) {
            live.is_started = true;
            call::<S>(world, entity, false, "start", S::start);
        }
    }
}

fn update<S: Script>(world: &mut World, found: Found<'_, S>, mut all: Local<Vec<Entity>>) {
    let ready = found.iter(world).filter(|(_, live)| live.is_started);
    all.extend(ready.map(|(entity, _)| entity));
    for entity in all.drain(..) {
        call::<S>(world, entity, false, "update", S::update);
    }
}

fn fixed_update<S: Script>(world: &mut World, found: Found<'_, S>, mut all: Local<Vec<Entity>>) {
    let ready = found.iter(world).filter(|(_, live)| live.is_started);
    all.extend(ready.map(|(entity, _)| entity));
    let place = |world: &World, entity: Entity| {
        let sector = *world.get::<Sector>(entity)?;
        Some((sector, *world.get::<Transform>(entity)?))
    };
    for entity in all.drain(..) {
        let before = place(world, entity);
        call::<S>(world, entity, true, "fixed_update", S::fixed_update);
        // What moves in ticks is drawn between them, or it would stutter.
        if before != place(world, entity)
            && let Ok(mut entity) = world.get_entity_mut(entity)
            && !entity.contains::<Smooth>()
        {
            entity.insert(Smooth::default());
        }
    }
}

/// Tells the scripts of one kind what their objects have met.
fn react<S: Script>(world: &mut World, mut all: Local<Vec<(Entity, Meeting)>>) {
    let meetings = world.resource::<Meetings>().0.iter();
    let own = meetings.filter(|(entity, _)| {
        let live = world.get::<Live<S>>(*entity);
        live.is_some_and(|l| l.is_started)
    });
    all.extend(own);
    for (entity, meeting) in all.drain(..) {
        let what = match meeting {
            Meeting::Hit(_) => "on_collision_enter",
            Meeting::Left(_) => "on_collision_exit",
            Meeting::Entered(_) => "on_trigger_enter",
            Meeting::Exited(_) => "on_trigger_exit",
        };
        call::<S>(world, entity, true, what, |script, me| match meeting {
            Meeting::Hit(hit) => script.on_collision_enter(me, &hit),
            Meeting::Left(other) => script.on_collision_exit(me, other),
            Meeting::Entered(other) => script.on_trigger_enter(me, other),
            Meeting::Exited(other) => script.on_trigger_exit(me, other),
        });
    }
}

fn finish<S: Script>(world: &mut World, entity: Entity) {
    let started = world.get::<Live<S>>(entity).is_some_and(|l| l.is_started);
    if started {
        call::<S>(world, entity, false, "on_destroy", S::on_destroy);
    }
    if let Ok(mut entity) = world.get_entity_mut(entity) {
        entity.remove::<Live<S>>();
    }
}

fn finish_all<S: Script>(world: &mut World) {
    let mut found = world.query_filtered::<Entity, With<Live<S>>>();
    for entity in found.iter(world).collect::<Vec<_>>() {
        finish::<S>(world, entity);
    }
}

/// Ends all scripts, as if their objects were gone. For programs that throw a world away.
pub fn end(world: &mut World) {
    let ends = world.get_resource::<Ends>().map(|e| e.0.clone());
    for (_, end) in ends.unwrap_or_default() {
        end(world);
    }
}

/// The part that a script is. It is made once, as its texts live as long as the program.
fn kind<S: Script>() -> PartKind {
    static KINDS: Mutex<Option<HashMap<TypeId, PartKind>>> = Mutex::new(None);
    let mut kinds = KINDS.lock().unwrap_or_else(PoisonError::into_inner);
    let kinds = kinds.get_or_insert_default();
    let make = || {
        let mut list = List::default();
        S::list(&mut list);
        let about = match sentence(S::ABOUT) {
            text if text.is_empty() => "A script of the project.",
            text => text.leak(),
        };
        let name = words(S::NAME, true).leak();
        let build = |world: &mut World, entity, set: &ae_scene::Settings<'_>, _: &_| {
            // One that runs already keeps what it knows, and only its settings change.
            if let Some(mut live) = world.get_mut::<Live<S>>(entity) {
                if let Some(script) = &mut live.script {
                    script.read(set);
                }
                return;
            }
            let mut script = S::default();
            script.read(set);
            world.entity_mut(entity).insert(Live {
                script: Some(script),
                is_started: false,
            });
        };
        PartKind::with(S::NAME, name, about, list.0.leak(), build, finish::<S>)
            .written_in(S::SOURCE)
    };
    kinds.entry(TypeId::of::<S>()).or_insert_with(make).clone()
}

/// Adds scripts to an application.
pub trait AddScript {
    /// Adds a kind of script, which scenes can use and the editor offers.
    fn add_script<S: Script>(&mut self) -> &mut Self;
}

impl AddScript for App {
    fn add_script<S: Script>(&mut self) -> &mut Self {
        self.init_resource::<Input>()
            .init_resource::<Ends>()
            .init_resource::<Meetings>()
            .init_resource::<Doomed>();
        let id = TypeId::of::<S>();
        let mut ends = self.world_mut().resource_mut::<Ends>();
        if ends.0.iter().any(|(other, _)| *other == id) {
            log::warn!("the script {} was added twice", type_name::<S>());
            return self;
        }
        let is_first = ends.0.is_empty();
        ends.0.push((id, finish_all::<S>));
        if is_first {
            self.configure_sets(FixedUpdate, (Starts, Scripts, Follow, Reactions).chain())
                .configure_sets(Update, (Starts, Scripts, Follow).chain());
        }
        self.add_part(kind::<S>())
            .add_systems(FixedUpdate, start::<S>.in_set(Starts))
            .add_systems(FixedUpdate, fixed_update::<S>.in_set(Scripts))
            .add_systems(FixedUpdate, react::<S>.in_set(Reactions))
            .add_systems(Update, start::<S>.in_set(Starts))
            .add_systems(Update, update::<S>.in_set(Scripts))
    }
}
