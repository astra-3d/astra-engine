//! When scripts run.

use std::any::{TypeId, type_name};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, PoisonError};

use ae_app::{App, FixedUpdate, GameSpeed, Leave, Resume, Suspend, Update};
use ae_core::log;
use ae_ecs::change_detection::Tick;
use ae_ecs::entity::EntityHashMap;
use ae_ecs::prelude::*;
use ae_input::Input;
use ae_look::Smooth;
use ae_scene::{AddPart, Follow, More, Opened, Part, PartKind, Regrouped, SceneFile, Shown};
use ae_world::{Sector, Transform};
use serde_json::Value as Json;

use crate::controls::{self, Controls};
use crate::crowd;
use crate::dice::Dice;
use crate::event::{self, Events, Pointed};
use crate::failing::{failed, silence};
use crate::field::{List, sentence, words};
use crate::games::{self, Games};
use crate::message::{self, Ears, Post, deliver};
use crate::steps;
use crate::store::Saves;
use crate::timer::{self, Timers};
use crate::touch::upwards;
use crate::{Me, Meeting, Meetings, SceneOpened, Script, Signal, Signals};

/// A script on an entity.
#[derive(Component)]
pub(crate) struct Live<S: Script> {
    /// None while it runs, so that it can have the world for itself.
    pub script: Option<S>,
    /// Tells it from others that were on the same entity before.
    pub born: u64,
    pub is_awake: bool,
    pub is_started: bool,
    /// Its updates wait, and everything else goes on.
    pub is_resting: bool,
    /// When it started.
    pub since: Tick,
    /// Whether it wants to know if it is seen.
    pub is_watching: bool,
}

/// The part of [`FixedUpdate`] and [`Update`] in which scripts run. Children follow their
/// parents after it.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Scripts;

/// The part of [`FixedUpdate`] in which scripts are told about [`Meetings`]. Everything has
/// moved by then.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Reactions;

/// All scripts are awake before the first of them starts.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
struct Wakes;

/// All scripts start before the first of them runs, so that they can find each other.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
struct Starts;

type End = fn(&mut World);

/// The kinds of scripts that an application has.
#[derive(Resource, Default)]
struct Ends(Vec<(TypeId, [End; 3])>);

/// How saved games reach the scripts of a kind.
#[derive(Clone, Copy)]
pub(crate) struct Keeps {
    pub name: &'static str,
    pub save: fn(&mut World, &mut EntityHashMap<More>),
    pub load: fn(&mut World, Entity, &Json),
}

/// Of all kinds of scripts.
#[derive(Resource, Default)]
pub(crate) struct AllKeep(pub Vec<Keeps>);

/// What a script has asked for that would pull the ground from under it.
pub(crate) enum Wish {
    Destroy(Entity),
    TurnOff(Entity, String),
    TurnOn(Entity, String),
    /// Lets the updates of a script rest or go on.
    Run(Entity, bool, fn(&mut World, Entity, bool)),
    /// Begins the steps of a script.
    Go(u64),
}

/// These come true when the script has done what it does now.
#[derive(Resource, Default)]
pub(crate) struct Wishes(pub Vec<Wish>);

/// The scene that comes after all scripts have run.
#[derive(Resource, Default)]
pub(crate) struct NextScene(pub Option<Next>);

pub(crate) enum Next {
    Again,
    Other(String),
    /// The first scene of a new game.
    Anew(String),
    /// A saved game.
    Saved(String),
}

/// Parts that scripts have turned off, to turn them on again.
#[derive(Component, Default)]
pub(crate) struct Resting(pub Vec<Part>);

/// On an object whose scripts wait, whatever they are, as in a film. Their updates rest, and they
/// are not told: touches, messages and timers still reach them. For gems; scripts have
/// [`set_running`](crate::Me::set_running).
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Waits;

/// Whether there is a script with a `late_update`.
#[derive(Resource, Default)]
struct IsLate(bool);

/// The part of [`Update`] in which scripts are told about [`Signals`], before their `update`.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Answers;

/// In which the messages of scripts arrive.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
struct Mail;

/// In which timers run.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Rings;

/// The part of [`Update`] for scripts that need to see where everything is in this frame, such
/// as cameras. Children have followed their parents by then.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Late;

/// Which script of a kind an entity has now.
pub(crate) fn birth<S: Script>(world: &World, entity: Entity) -> Option<(Entity, u64)> {
    world.get::<Live<S>>(entity).map(|l| (entity, l.born))
}

pub(crate) fn settle(world: &mut World) {
    let Some(mut wishes) = world.get_resource_mut::<Wishes>() else {
        return;
    };
    if wishes.0.is_empty() {
        return;
    }
    for wish in std::mem::take(&mut wishes.0) {
        match wish {
            Wish::Destroy(entity) => ae_scene::despawn(world, entity),
            Wish::Run(entity, runs, set) => set(world, entity, runs),
            Wish::Go(steps) => steps::go(world, steps, None),
            Wish::TurnOff(entity, kind) => {
                if let Some(part) = ae_scene::take_part(world, entity, &kind)
                    && let Ok(mut entity) = world.get_entity_mut(entity)
                {
                    let mut resting = entity.take::<Resting>().unwrap_or_default();
                    resting.0.push(part);
                    entity.insert(resting);
                }
            }
            Wish::TurnOn(entity, kind) => {
                let resting = world.get_mut::<Resting>(entity);
                let part = resting.and_then(|mut r| {
                    let at = r.0.iter().position(|p| p.kind == kind)?;
                    Some(r.0.remove(at))
                });
                if let Some(part) = part {
                    ae_scene::add_part(world, entity, part);
                }
            }
        }
    }
}

fn mail(world: &mut World, ears: &mut QueryState<(Entity, &'static Ears)>) {
    settle(world);
    deliver(world, ears);
    if world.resource::<Saves>().is_due() {
        world.resource_mut::<Saves>().write();
    }
    games::save(world);
    let Some(next) = world.resource_mut::<NextScene>().0.take() else {
        return;
    };
    let next = match next {
        Next::Saved(name) => {
            games::load(world, &name);
            return;
        }
        Next::Anew(path) => {
            world.resource_mut::<Games>().values.clear();
            ae_scene::forget_kept(world);
            Next::Other(path)
        }
        next => next,
    };
    if let Next::Other(path) = &next
        && ae_scene::loaded(world, path).is_some_and(|part| part < 1.0)
    {
        // It opens as soon as it is there.
        world.resource_mut::<NextScene>().0 = Some(next);
        return;
    }
    let file = match &next {
        Next::Again => Ok(Arc::new(
            world.get_resource_or_init::<Shown>().source().clone(),
        )),
        Next::Anew(path) | Next::Saved(path) | Next::Other(path) => {
            match ae_scene::take_loaded(world, path) {
                Some(file) => Ok(file),
                None => {
                    let shown = world.get_resource_or_init::<Shown>();
                    SceneFile::read(shown.folder().join(path)).map(Arc::new)
                }
            }
        }
    };
    match file {
        Ok(file) => {
            message::forget(world);
            // What was paused with the old scene would not begin at all.
            world.insert_resource(GameSpeed::default());
            ae_scene::open(world, &file);
            let mut opened = world.get_resource_or_init::<Opened>();
            if let Next::Other(path) = next {
                opened.0 = path;
            }
            let path = opened.0.clone();
            message::tell(world, None, SceneOpened(path));
        }
        Err(error) => {
            let path = if let Next::Other(path) = &next {
                path
            } else {
                ""
            };
            log::error!(scene = path, "{error}");
        }
    }
}

/// Lets one script of an entity do something. Says whether it does nothing at that time, because
/// its kind has no such function.
pub(crate) fn call<S: Script>(
    world: &mut World,
    entity: Entity,
    is_tick: bool,
    what: &str,
    call: impl FnOnce(&mut S, &mut Me<'_>),
) -> bool {
    let is_unused = call_only(world, entity, is_tick, what, call);
    settle(world);
    is_unused
}

/// The same from inside of another script, whose wishes have to wait for its end.
pub(crate) fn call_only<S: Script>(
    world: &mut World,
    entity: Entity,
    is_tick: bool,
    what: &str,
    call: impl FnOnce(&mut S, &mut Me<'_>),
) -> bool {
    let live = world.get_mut::<Live<S>>(entity);
    let Some(mut script) = live.and_then(|mut l| l.script.take()) else {
        return false;
    };
    let mut me = Me::new(world, entity, is_tick);
    let done = catch_unwind(AssertUnwindSafe(|| call(&mut script, &mut me)));
    let is_unused = me.is_unused();
    if let Err(panic) = done {
        failed(world, entity, &format!("{}::{what}", S::NAME), panic);
        // It stays out of the world, so nobody finds it any more.
        silence::<S>(world, entity);
        return false;
    }
    if let Some(mut live) = world.get_mut::<Live<S>>(entity) {
        live.script = Some(script);
    }
    is_unused
}

/// Lets the updates of a script rest or go on, and tells it.
pub(crate) fn set_running<S: Script>(world: &mut World, entity: Entity, runs: bool) {
    let Some(mut live) = world.get_mut::<Live<S>>(entity) else {
        return;
    };
    if live.is_resting != runs {
        return;
    }
    live.is_resting = !runs;
    if !live.is_started {
        return;
    }
    if runs {
        call::<S>(world, entity, false, "on_enable", S::on_enable);
    } else {
        call::<S>(world, entity, false, "on_disable", S::on_disable);
    }
}

/// Whether a script is still there and does not rest. Another one can have changed that since the
/// list of all was made.
fn is_running<S: Script>(world: &World, entity: Entity) -> bool {
    world.get::<Live<S>>(entity).is_some_and(Live::runs) && world.get::<Waits>(entity).is_none()
}

impl<S: Script> Live<S> {
    pub fn runs(&self) -> bool {
        self.is_started && !self.is_resting
    }
}

/// Lets all scripts draw what they show in [`on_sketch`](Script::on_sketch) although no game runs,
/// in place of the lines that were there. For an editor that shows a scene.
pub fn sketch_still(world: &mut World) {
    let Some(mut sketch) = world.get_resource_mut::<crate::Sketch>() else {
        return;
    };
    sketch.wipe();
    let ends = world.get_resource::<Ends>().map(|e| e.0.clone());
    for (_, [.., draw]) in ends.unwrap_or_default() {
        draw(world);
    }
}

type Found<'s, S> = &'s mut QueryState<(Entity, &'static Live<S>)>;
type Runs<'s, S> = &'s mut QueryState<(Entity, &'static Live<S>), Without<Waits>>;

fn wake<S: Script>(world: &mut World, found: Found<'_, S>, mut new: Local<Vec<Entity>>) {
    let all = found.iter(world).filter(|(_, live)| !live.is_awake);
    new.extend(all.map(|(entity, _)| entity));
    for entity in new.drain(..) {
        rouse::<S>(world, entity);
    }
}

fn rouse<S: Script>(world: &mut World, entity: Entity) {
    if let Some(mut live) = world.get_mut::<Live<S>>(entity)
        && !std::mem::replace(&mut live.is_awake, true)
    {
        call::<S>(world, entity, false, "awake", S::awake);
    }
}

fn start<S: Script>(world: &mut World, found: Found<'_, S>, mut new: Local<Vec<Entity>>) {
    let all = found.iter(world).filter(|(_, live)| !live.is_started);
    new.extend(all.map(|(entity, _)| entity));
    for entity in new.drain(..) {
        // It may have come while others woke.
        rouse::<S>(world, entity);
        let since = world.change_tick();
        world.increment_change_tick();
        if let Some(mut live) = world.get_mut::<Live<S>>(entity) {
            live.is_started = true;
            live.since = since;
            event::watch::<S>(world, entity);
            call::<S>(world, entity, false, "start", S::start);
        }
    }
}

fn update<S: Script>(
    world: &mut World,
    found: Runs<'_, S>,
    mut all: Local<Vec<Entity>>,
    mut is_unused: Local<bool>,
) {
    if *is_unused {
        return;
    }
    let ready = found.iter(world).filter(|(_, live)| live.runs());
    all.extend(ready.map(|(entity, _)| entity));
    for entity in all.drain(..) {
        if !is_running::<S>(world, entity) {
            continue;
        }
        *is_unused |= call::<S>(world, entity, false, "update", S::update);
    }
}

fn late_update<S: Script>(
    world: &mut World,
    found: Runs<'_, S>,
    mut all: Local<Vec<Entity>>,
    mut is_unused: Local<bool>,
) {
    if *is_unused {
        return;
    }
    let ready = found.iter(world).filter(|(_, live)| live.runs());
    all.extend(ready.map(|(entity, _)| entity));
    for entity in all.drain(..) {
        if !is_running::<S>(world, entity) {
            continue;
        }
        *is_unused |= call::<S>(world, entity, false, "late_update", S::late_update);
        if !*is_unused {
            world.resource_mut::<IsLate>().0 = true;
        }
    }
}

fn fixed_update<S: Script>(
    world: &mut World,
    found: Runs<'_, S>,
    mut all: Local<Vec<Entity>>,
    mut is_unused: Local<bool>,
) {
    if *is_unused {
        return;
    }
    let ready = found.iter(world).filter(|(_, live)| live.runs());
    all.extend(ready.map(|(entity, _)| entity));
    let place = |world: &World, entity: Entity| {
        let sector = *world.get::<Sector>(entity)?;
        Some((sector, *world.get::<Transform>(entity)?))
    };
    for entity in all.drain(..) {
        if !is_running::<S>(world, entity) {
            continue;
        }
        let before = place(world, entity);
        *is_unused |= call::<S>(world, entity, true, "fixed_update", S::fixed_update);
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
            Meeting::Broke => "on_joint_break",
        };
        call::<S>(world, entity, true, what, |script, me| match meeting {
            Meeting::Hit(hit) => script.on_collision_enter(me, &hit),
            Meeting::Left(other) => script.on_collision_exit(me, other),
            Meeting::Entered(other) => script.on_trigger_enter(me, other),
            Meeting::Exited(other) => script.on_trigger_exit(me, other),
            Meeting::Broke => script.on_joint_break(me),
        });
    }
}

/// Tells the scripts of one kind what the player has done with their object, or with something
/// inside of it.
fn answer<S: Script>(world: &mut World, mut all: Local<Vec<(Entity, Entity, Signal)>>) {
    for &(source, signal) in &world.resource::<Signals>().0 {
        let is_ready = |e: &Entity| world.get::<Live<S>>(*e).is_some_and(|l| l.is_started);
        let own = upwards(world, source).filter(is_ready);
        all.extend(own.map(|entity| (entity, source, signal)));
    }
    for (entity, source, signal) in all.drain(..) {
        _ = match signal {
            Signal::Clicked => call::<S>(world, entity, false, "on_click", |script, me| {
                script.on_click(me, source);
            }),
            Signal::Changed(value) => call::<S>(world, entity, false, "on_change", |script, me| {
                script.on_change(me, source, value);
            }),
            Signal::Written => call::<S>(world, entity, false, "on_write", |script, me| {
                script.on_write(me, source);
            }),
            Signal::Entered => call::<S>(world, entity, false, "on_enter", |script, me| {
                script.on_enter(me, source);
            }),
        };
    }
}

fn finish<S: Script>(world: &mut World, entity: Entity) {
    let started = world.get::<Live<S>>(entity).is_some_and(|l| l.is_started);
    if started {
        call::<S>(world, entity, false, "on_destroy", S::on_destroy);
    }
    if let Some(who) = birth::<S>(world, entity) {
        steps::finish(world, who);
    }
    event::unwatch::<S>(world, entity);
    message::deafen::<S>(world, entity);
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

/// Ends all scripts, as if the game was over. For programs that throw a world away. An
/// application that [runs](App::run) does it by itself.
pub fn end(world: &mut World) {
    let ends = world.get_resource::<Ends>().map(|e| e.0.clone());
    let ends = ends.unwrap_or_default();
    // All of them hear that it is over before the first one goes.
    for step in 0..2 {
        for (_, steps) in &ends {
            steps[step](world);
        }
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
                let is_awake = live.is_awake;
                if let Some(script) = &mut live.script {
                    script.read(set);
                    if is_awake {
                        let what = "on_settings_changed";
                        call_only::<S>(world, entity, false, what, S::on_settings_changed);
                    }
                }
                return;
            }
            let mut script = S::default();
            script.read(set);
            let born = world.resource_mut::<Timers>().new_timer();
            world.entity_mut(entity).insert(Live {
                script: Some(script),
                born,
                is_awake: false,
                is_started: false,
                is_resting: false,
                since: Tick::new(0),
                is_watching: false,
            });
        };
        PartKind::with(S::NAME, name, about, list.0.leak(), build, finish::<S>)
            .written_in(S::SOURCE)
            .looked_after(crate::edit::edit::<S>)
    };
    kinds.entry(TypeId::of::<S>()).or_insert_with(make).clone()
}

/// Adds scripts to an application.
pub trait AddScript {
    /// Adds a kind of script, which scenes can use and the editor offers.
    fn add_script<S: Script>(&mut self) -> &mut Self;

    /// Adds what all scripts need, without a script. Gems that use [`Me`] or
    /// [`Crowd`](crate::Crowd) call it, as a project may have no script at all.
    fn add_scripting(&mut self) -> &mut Self;
}

impl AddScript for App {
    fn add_scripting(&mut self) -> &mut Self {
        if self.world().contains_resource::<Ends>() {
            return self;
        }
        self.init_resource::<Input>()
            .init_resource::<Ends>()
            .init_resource::<Meetings>()
            .init_resource::<Signals>()
            .init_resource::<Events>()
            .init_resource::<Pointed>()
            .init_resource::<Regrouped>()
            .init_resource::<Saves>()
            .init_resource::<Controls>()
            .init_resource::<Wishes>()
            .init_resource::<NextScene>()
            .init_resource::<IsLate>()
            .init_resource::<Timers>()
            .init_resource::<Post>()
            .init_resource::<Dice>()
            .init_resource::<Games>()
            .init_resource::<AllKeep>();
        let tick = (Rings, Wakes, Starts, Scripts, Mail, Follow, Reactions);
        let frame = (Rings, Wakes, Starts, Answers, Scripts, Mail, Follow, Late);
        crate::sketch::add(self);
        let is_late = |late: Res<IsLate>| late.0;
        // What late scripts have moved takes its children along in the same frame.
        let follow = ae_scene::__follow
            .run_if(is_late)
            .run_if(ae_scene::__is_needed);
        self.configure_sets(FixedUpdate, tick.chain())
            .configure_sets(Update, frame.chain())
            .add_systems(FixedUpdate, controls::begin.before(Rings))
            .add_systems(Update, controls::begin.before(Rings))
            .add_systems(Update, controls::end.after(Late))
            .add_systems(Leave, end)
            .add_systems(Update, event::gather.after(Starts).before(Answers))
            .add_systems(FixedUpdate, timer::ring.in_set(Rings))
            .add_systems(FixedUpdate, mail.in_set(Mail))
            .add_systems(FixedUpdate, mail.after(Reactions))
            .add_systems(Update, timer::pass.in_set(Rings))
            .add_systems(Update, mail.in_set(Mail))
            .add_systems(Update, follow.after(Late));
        self
    }

    fn add_script<S: Script>(&mut self) -> &mut Self {
        self.add_scripting();
        let id = TypeId::of::<S>();
        let mut ends = self.world_mut().resource_mut::<Ends>();
        if ends.0.iter().any(|(other, _)| *other == id) {
            log::warn!("the script {} was added twice", type_name::<S>());
            return self;
        }
        ends.0.push((
            id,
            [event::quit::<S>, finish_all::<S>, event::sketch_still::<S>],
        ));
        let mut keeps = self.world_mut().resource_mut::<AllKeep>();
        keeps.0.push(games::keeps::<S>());
        self.add_part(kind::<S>())
            .add_systems(FixedUpdate, wake::<S>.in_set(Wakes))
            .add_systems(Update, wake::<S>.in_set(Wakes))
            .add_systems(Suspend, event::suspend::<S>)
            .add_systems(Resume, event::resume::<S>)
            .add_systems(FixedUpdate, start::<S>.in_set(Starts))
            .add_systems(
                FixedUpdate,
                (fixed_update::<S>, crowd::crowd_update::<S>)
                    .chain()
                    .in_set(Scripts),
            )
            .add_systems(
                FixedUpdate,
                (react::<S>, event::stay::<S>, event::bump::<S>)
                    .chain()
                    .in_set(Reactions),
            )
            .add_systems(Update, start::<S>.in_set(Starts))
            .add_systems(
                Update,
                (event::hear::<S>, answer::<S>).chain().in_set(Answers),
            )
            .add_systems(Update, update::<S>.in_set(Scripts))
            .add_systems(
                Update,
                (late_update::<S>, event::sketch::<S>).chain().in_set(Late),
            )
    }
}
