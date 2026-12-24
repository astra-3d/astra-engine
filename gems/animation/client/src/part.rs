//! What scenes and scripts can do with movements.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use ae_gem_animation::{Animator, Figure, Gait, Goes, Graph, Motions, Plan, Play, seconds};
use astra_engine_client::prelude::*;
use astra_engine_client::scene::{
    AddPart, Child, Holds, Meshes, PartKind, Property, Settings, Shown,
};
use astra_engine_client::script::tell;

/// The key of the part that lets a model move.
pub const ANIMATION: &str = "animation";

/// What a model does by itself.
#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct Animation {
    motion: String,
    speed: f32,
    /// Standing, walking and running.
    gait: Option<[String; 3]>,
    /// The file of a graph.
    graph: Option<String>,
}

/// The movements could not be read, which was said once.
#[derive(Component)]
pub(crate) struct Still;

/// The movements that were read.
#[derive(Resource, Default)]
pub(crate) struct Library {
    files: HashMap<(PathBuf, Option<SystemTime>), Option<Arc<Motions>>>,
    graphs: HashMap<(PathBuf, Option<SystemTime>, usize), Option<Arc<Plan>>>,
    missed: HashSet<(PathBuf, String)>,
}

fn changed(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl Library {
    fn read(&mut self, path: &Path) -> Option<Arc<Motions>> {
        let key = (path.to_owned(), changed(path));
        let known = self.files.entry(key).or_insert_with(|| {
            Motions::read(path)
                .inspect_err(|error| log::error!(file = %path.display(), "{error}"))
                .ok()
                .map(Arc::new)
        });
        known.clone().filter(|m| !m.all.is_empty())
    }

    /// A graph for a model. The movements stay in the library, so their address is theirs.
    fn graph(&mut self, path: &Path, motions: &Arc<Motions>) -> Option<Arc<Plan>> {
        let key = (
            path.to_owned(),
            changed(path),
            Arc::as_ptr(motions) as usize,
        );
        let known = self.graphs.entry(key).or_insert_with(|| {
            let plan = Graph::read(path).and_then(|graph| graph.plan(Arc::clone(motions)));
            plan.inspect_err(|error| log::error!(file = %path.display(), "{error}"))
                .ok()
        });
        known.clone()
    }

    /// Whether this is missed for the first time.
    fn misses(&mut self, file: &Path, name: &str) -> bool {
        self.missed.insert((file.to_owned(), name.to_owned()))
    }
}

const FITS: &str = "To how fast it goes";
const ONE: &str = "One movement";
const GRAPH: &str = "What a graph says";

const PROPERTIES: &[Property] = &[
    Property::new(
        "does",
        "Does",
        "It stands, walks and runs by how fast it goes, so that its feet do not slide. Or it does \
         one movement again and again. Or a graph says what it does when, which suits heroes and \
         important enemies.",
        Holds::Choice(&[FITS, ONE, GRAPH]),
    ),
    Property::new(
        "graph",
        "Graph",
        "A file of the project with states, the ways between them, and layers for parts of the \
         body.",
        Holds::File(&["agraph"]),
    )
    .only("does", &[GRAPH]),
    Property::new(
        "motion",
        "Movement",
        "Its name in the file of the model. If it is empty, it is the first one.",
        Holds::Text(""),
    )
    .only("does", &[ONE]),
    Property::number(
        "speed",
        "Speed",
        "2 is twice as fast, and less than 0 is backwards.",
        1.0,
        (-10.0, 10.0),
        "",
    )
    .only("does", &[ONE]),
    Property::new(
        "idle",
        "Standing",
        "The name of the movement in the file of the model.",
        Holds::Text("Idle"),
    )
    .only("does", &[FITS]),
    Property::new(
        "walk",
        "Walking",
        "The name of the movement in the file of the model.",
        Holds::Text("Walk"),
    )
    .only("does", &[FITS]),
    Property::new(
        "run",
        "Running",
        "The name of the movement in the file of the model.",
        Holds::Text("Run"),
    )
    .only("does", &[FITS]),
];

fn animation(set: &Settings<'_>) -> Animation {
    let gait = ["idle", "walk", "run"].map(|key| set.text(key).to_owned());
    let fits = set.choice("does") == FITS;
    let has_graph = set.choice("does") == GRAPH;
    Animation {
        motion: set.text("motion").to_owned(),
        speed: if fits || has_graph {
            1.0
        } else {
            set.number("speed")
        },
        gait: fits.then_some(gait),
        graph: has_graph.then(|| set.text("graph").to_owned()),
    }
}

type Moving = (Animator, Figure, Gait, Goes, Still);

pub(crate) fn add(app: &mut App) {
    app.init_resource::<Library>();
    app.add_part(PartKind::with(
        ANIMATION,
        "Animation",
        "Lets a model with bones move. The model is that of its shape.",
        PROPERTIES,
        |world, entity, set, _| {
            let mut entity = world.entity_mut(entity);
            entity.remove::<Moving>().insert(animation(set));
        },
        |world, entity| {
            world.entity_mut(entity).remove::<(Animation, Moving)>();
        },
    ));
}

/// Gives an entity the movements of its model, if it can move and has none yet.
fn wake(world: &mut World, entity: Entity) -> bool {
    if world.get::<Animator>(entity).is_some() {
        return true;
    }
    if world.get::<Still>(entity).is_some() {
        return false;
    }
    let Some(wish) = world.get::<Animation>(entity).cloned() else {
        return false;
    };
    let meshes = world.get_resource::<Meshes>();
    let file = meshes.and_then(|m| m.file(entity)).map(Path::to_owned);
    let motions = file.and_then(|file| world.resource_mut::<Library>().read(&file));
    let Some(motions) = motions else {
        world.entity_mut(entity).insert(Still);
        return false;
    };
    let now = seconds(world.resource::<TickTime>());
    let mut animator = Animator::new(Arc::clone(&motions), now);
    let mut wake = |name: &str| {
        let found = (!name.is_empty()).then(|| find(world, entity, &motions, name));
        found.flatten()
    };
    let first = wake(&wish.motion);
    let gait = wish.gait.map(|names| names.map(|name| wake(&name)));
    let motion = first.or(gait.and_then(|g| g[0])).unwrap_or(0);
    // Otherwise a crowd would breathe as one.
    let length = f64::from(motions.all[motion].length);
    let odd = f64::from(entity.index_u32() % 1009) * 0.618_034;
    let start = if gait.is_some() {
        now - odd.fract() * length
    } else {
        now
    };
    animator.go_over(motion, now, wish.speed, 0.0);
    animator.begin_at(start);
    let graph = wish.graph.filter(|path| !path.is_empty());
    let plan = graph.and_then(|path| {
        let path = world.get_resource::<Shown>()?.folder().join(path);
        world.resource_mut::<Library>().graph(&path, &motions)
    });
    let mut entity = world.entity_mut(entity);
    entity.insert(animator);
    if let Some(plan) = plan {
        entity.insert(Figure::new(plan));
    }
    if let Some(motions) = gait {
        entity.insert(Gait { motions });
    }
    true
}

/// The number of a movement. What is not there is said once.
fn find(world: &mut World, entity: Entity, motions: &Motions, name: &str) -> Option<usize> {
    let found = motions.find(name);
    if found.is_none() {
        let meshes = world.get_resource::<Meshes>();
        let file = meshes.and_then(|m| m.file(entity)).unwrap_or(Path::new(""));
        let file = file.to_owned();
        if world.resource_mut::<Library>().misses(&file, name) {
            let all: Vec<&str> = motions.all.iter().map(|m| m.name.as_str()).collect();
            let all = all.join(", ");
            log::warn!(file = %file.display(), "there is no movement {name}, but there are: {all}");
        }
    }
    found
}

type Asleep = (With<Animation>, Without<Animator>, Without<Still>);

pub(crate) fn is_needed(asleep: Query<(), Asleep>) -> bool {
    !asleep.is_empty()
}

/// Wakes those who have just come.
pub(crate) fn begin(world: &mut World, asleep: &mut QueryState<Entity, Asleep>) {
    let all: Vec<Entity> = asleep.iter(world).collect();
    for entity in all {
        wake(world, entity);
    }
}

/// A movement for [`Animated::animate`].
///
/// ```
/// use ae_gem_animation_client::Act;
///
/// let blow = Act::once("Attack").speed(1.3).fade(0.08);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Act {
    motion: String,
    speed: f32,
    fade: f32,
    is_once: bool,
    joint: String,
    travels: bool,
}

impl Act {
    /// Again and again, until something else begins.
    pub fn new(motion: impl Into<String>) -> Self {
        Self {
            motion: motion.into(),
            speed: 1.0,
            fade: 0.2,
            is_once: false,
            joint: String::new(),
            travels: false,
        }
    }

    /// Once. Then it does again what it did before.
    pub fn once(motion: impl Into<String>) -> Self {
        Self {
            is_once: true,
            fade: 0.12,
            ..Self::new(motion)
        }
    }

    /// How fast it is. 2 is twice as fast, and less than 0 is backwards.
    #[must_use]
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    /// How many seconds it takes to go over to it.
    #[must_use]
    pub fn fade(mut self, seconds: f32) -> Self {
        self.fade = seconds;
        self
    }

    /// Only a joint of the skeleton and all below it, such as an arm that strikes while the legs
    /// walk on. Several parts can do something at the same time.
    #[must_use]
    pub fn only(mut self, joint: impl Into<String>) -> Self {
        self.joint = joint.into();
        self
    }

    /// The shape stays where it is, and [`Animated::animation_travel`] says how far the movement
    /// goes. That is for movements that go away from their object, such as some rolls and blows.
    #[must_use]
    pub fn travels(mut self) -> Self {
        self.travels = true;
        self
    }
}

impl From<&str> for Act {
    fn from(motion: &str) -> Self {
        Self::new(motion)
    }
}

/// What scripts hear when a [moment](ae_gem_animation::Moment) of a graph comes, such as a foot
/// that comes down. The object that moves hears it, and all that it is inside of.
///
/// ```
/// use ae_gem_animation_client::Happened;
/// use astra_engine_client::prelude::*;
///
/// script! {
///     /// Is heard when it walks.
///     pub struct Steps {}
/// }
///
/// impl Script for Steps {
///     fn start(&mut self, me: &mut Me) {
///         me.listen(|_: &mut Self, _me: &mut Me, happened: &Happened| {
///             if &*happened.what == "step" {
///                 log::info!("step");
///             }
///         });
///     }
/// }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Happened {
    /// The name of the moment.
    pub what: Arc<str>,
    /// Whose movement it was.
    pub who: Entity,
}

/// Tells scripts what happened in the movements of this tick, and lets those go back to the
/// crowd who have nothing special to do any more.
pub(crate) fn after(
    world: &mut World,
    figures: &mut QueryState<(Entity, &Figure)>,
    mut heard: Local<Vec<Happened>>,
    mut done: Local<Vec<Entity>>,
) {
    for (who, figure) in figures.iter(world) {
        let what = figure.heard().iter().cloned();
        heard.extend(what.map(|what| Happened { what, who }));
        if figure.is_done() {
            done.push(who);
        }
    }
    for happened in heard.drain(..) {
        let mut next = Some(happened.who);
        while let Some(entity) = next {
            tell(world, Some(entity), happened.clone());
            next = world.get::<Child>(entity).map(Child::parent);
        }
    }
    for entity in done.drain(..) {
        world.entity_mut(entity).remove::<Figure>();
    }
}

/// Movements for [`Me`], for objects with the part `Animation`. Names are those in the file of
/// the model, and large and small letters do not matter.
pub trait Animated {
    /// Begins a movement. `me.animate("Wave")` does it again and again, and
    /// `me.animate(Act::once("Attack"))` once. False if the model has none with this name.
    ///
    /// One that stands and walks by itself, or has a graph, goes back to that after a movement
    /// that is done once. One that is done again and again goes on until
    /// [`walk_again`](Self::walk_again).
    fn animate(&mut self, act: impl Into<Act>) -> bool;
    /// Ends what was begun with [`animate`](Self::animate): it stands, walks and runs by itself
    /// again, or does what its graph says.
    fn walk_again(&mut self);
    /// The name of the movement that it does.
    fn animation(&self) -> Option<&str>;
    /// Whether it does this movement.
    fn is_animating(&self, motion: &str) -> bool;
    /// How much of the movement is done, from 0 to 1, such as to know when a sword is in front.
    fn animation_part(&self) -> f32;
    /// How fast the movement is. 1 is as in the file, and at 0 it freezes.
    fn set_animation_speed(&mut self, speed: f32);
    /// Sets a value of its graph: `me.set_animation_value("fear", 0.5)`. False if it has no
    /// graph, or none with this value.
    fn set_animation_value(&mut self, name: &str, value: f32) -> bool;
    /// Turns a value of its graph on or off, which is 1 or 0:
    /// `me.switch_animation("armed", true)`. False if it has no graph, or none with this value.
    fn switch_animation(&mut self, name: &str, is_on: bool) -> bool;
    /// A value of its graph, also one that nobody sets, such as `speed`.
    fn animation_value(&self, name: &str) -> Option<f32>;
    /// Tells its graph that something happens now: `me.fire_animation("jump")`. False if it has
    /// no graph, or none with this value.
    fn fire_animation(&mut self, name: &str) -> bool;
    /// The state in which a layer of its graph is. The first layer is 0.
    fn animation_state(&self, layer: usize) -> Option<&str>;
    /// How far a movement that [travels](Act::travels) has gone in the last tick, in metres in
    /// the world. Ask for it once in each [`fixed_update`](Script::fixed_update), and go so far:
    /// `me.walk(me.animation_travel())`.
    fn animation_travel(&self) -> Vec3;
}

/// The graph of an entity, if it has one or can get it.
fn graph<'a>(me: &'a mut Me<'_>, name: &str) -> Option<Mut<'a, Figure>> {
    let entity = me.entity();
    if !wake(me.world(), entity) {
        return None;
    }
    let figure = me.get::<Figure>();
    if figure.and_then(|f| f.get(name)).is_none() {
        let path = me.get::<Animation>().and_then(|a| a.graph.clone());
        let file = PathBuf::from(path.unwrap_or_default());
        if me.world().resource_mut::<Library>().misses(&file, name) {
            log::warn!(file = %file.display(), "there is no graph with the value {name}");
        }
        return None;
    }
    me.get_mut::<Figure>()
}

fn now(me: &Me<'_>) -> f64 {
    me.resource::<TickTime>().map_or(0.0, seconds)
}

impl Animated for Me<'_> {
    fn animate(&mut self, act: impl Into<Act>) -> bool {
        let act = act.into();
        let (entity, now) = (self.entity(), now(self));
        if !wake(self.world(), entity) {
            return false;
        }
        let motions = self.get::<Animator>().map(|a| Arc::clone(a.motions()));
        let Some(motions) = motions else {
            return false;
        };
        let Some(motion) = find(self.world(), entity, &motions, &act.motion) else {
            return false;
        };
        let has_graph = self.get::<Figure>().is_some_and(|f| !f.plan().is_empty());
        if has_graph || act.travels || !act.joint.is_empty() {
            if self.get::<Figure>().is_none() {
                self.insert(Figure::over(motions));
            }
            let play = Play {
                motion,
                joint: &act.joint,
                speed: act.speed,
                fade: act.fade,
                is_once: act.is_once,
                travels: act.travels,
            };
            let plays = self.get_mut::<Figure>().is_some_and(|mut f| f.play(play));
            if !plays
                && self
                    .world()
                    .resource_mut::<Library>()
                    .misses(Path::new(""), &act.joint)
            {
                log::warn!("there is no joint {}", act.joint);
            }
            return plays;
        }
        if !act.is_once {
            self.world().entity_mut(entity).remove::<Gait>();
        }
        if let Some(mut animator) = self.get_mut::<Animator>() {
            if act.is_once {
                animator.once(motion, now, act.speed, act.fade);
            } else {
                animator.repeat(motion, now, act.speed, act.fade);
            }
        }
        true
    }

    fn walk_again(&mut self) {
        let entity = self.entity();
        if let Some(mut figure) = self.get_mut::<Figure>() {
            figure.stop();
        }
        if self.get::<Gait>().is_some() || !wake(self.world(), entity) {
            return;
        }
        let names = self.get::<Animation>().and_then(|a| a.gait.clone());
        let motions = self.get::<Animator>().map(|a| Arc::clone(a.motions()));
        if let (Some(names), Some(motions)) = (names, motions) {
            let motions = names.map(|name| motions.find(&name));
            self.insert(Gait { motions });
        }
    }

    fn animation(&self) -> Option<&str> {
        let animator = self.get::<Animator>()?;
        let motion = self.get::<Figure>().and_then(Figure::motion);
        let motion = motion.map_or(animator.motion(), |(motion, _)| motion);
        let motion = animator.motions().all.get(motion)?;
        Some(&motion.name)
    }

    fn is_animating(&self, motion: &str) -> bool {
        let animator = self.get::<Animator>();
        let Some((animator, motion)) = animator.and_then(|a| Some((a, a.motions().find(motion)?)))
        else {
            return false;
        };
        let figure = self.get::<Figure>();
        let has_graph = figure.is_some_and(|f| !f.plan().is_empty());
        figure.is_some_and(|f| f.does(motion)) || (!has_graph && animator.motion() == motion)
    }

    fn animation_part(&self) -> f32 {
        if let Some((_, part)) = self.get::<Figure>().and_then(Figure::motion) {
            return part;
        }
        let now = now(self);
        self.get::<Animator>().map_or(0.0, |a| a.part(now) as f32)
    }

    fn set_animation_speed(&mut self, speed: f32) {
        let figure = self.get_mut::<Figure>();
        if figure.is_some_and(|mut f| f.set_speed(speed)) {
            return;
        }
        let now = now(self);
        if let Some(mut animator) = self.get_mut::<Animator>() {
            animator.set_speed(speed, now);
        }
    }

    fn set_animation_value(&mut self, name: &str, value: f32) -> bool {
        graph(self, name).is_some_and(|mut graph| graph.set(name, value))
    }

    fn switch_animation(&mut self, name: &str, is_on: bool) -> bool {
        self.set_animation_value(name, f32::from(is_on))
    }

    fn animation_value(&self, name: &str) -> Option<f32> {
        self.get::<Figure>()?.get(name)
    }

    fn fire_animation(&mut self, name: &str) -> bool {
        graph(self, name).is_some_and(|mut graph| graph.fire(name))
    }

    fn animation_state(&self, layer: usize) -> Option<&str> {
        self.get::<Figure>()?.state(layer)
    }

    fn animation_travel(&self) -> Vec3 {
        let way = self.get::<Figure>().map_or(Vec3::ZERO, Figure::travel);
        self.rotation() * (way * self.scale())
    }
}
