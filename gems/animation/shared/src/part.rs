//! What scenes and scripts can do with movements.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use astra_engine::prelude::*;
use astra_engine::scene::{AddPart, Child, Form, Holds, PartKind, Property, Settings, Shown};
use astra_engine::script::tell;

use crate::touch::joint_spot;
use crate::{
    Aim, Animator, Face, Falls, Figure, Gait, Goal, Goes, Graph, GraphError, Held, Motions, Plan,
    Play, seconds,
};

/// The key of the part that lets a model move.
pub const ANIMATION: &str = "animation";

/// The key of the part that puts an object into a hand.
pub const HELD: &str = "held";

/// What a model does by itself.
#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct Animation {
    motion: String,
    speed: f32,
    /// Standing, walking and running.
    gait: Option<[String; 3]>,
    /// The file of a graph.
    graph: Option<String>,
    /// The feet look for the ground.
    feet: bool,
    /// Files with movements of others.
    more: Vec<String>,
    /// The eyes blink by themselves.
    blinks: bool,
}

/// The movements could not be read, which was said once.
#[derive(Component)]
pub(crate) struct Still;

/// A file, and when it was changed.
type Version = (PathBuf, Option<SystemTime>);

/// The movements that were read.
#[derive(Resource, Default)]
pub(crate) struct Library {
    files: HashMap<Vec<Version>, Option<Arc<Motions>>>,
    graphs: HashMap<(PathBuf, Option<SystemTime>, usize), Option<Arc<Plan>>>,
    missed: HashSet<(PathBuf, String)>,
}

fn changed(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl Library {
    /// The movements of a model, with those of other files.
    fn read(&mut self, path: &Path, folder: &Path, more: &[String]) -> Option<Arc<Motions>> {
        let files = std::iter::once(path.to_owned()).chain(more.iter().map(|f| folder.join(f)));
        let key = files
            .map(|f| (changed(&f), f))
            .map(|(at, f)| (f, at))
            .collect();
        let known = self.files.entry(key).or_insert_with(|| {
            let mut motions = Motions::read(path)
                .inspect_err(|error| log::error!(file = %path.display(), "{error}"))
                .ok()?;
            for file in more {
                if let Err(error) = motions.add_file(folder, file) {
                    log::error!(file, "{error}");
                }
            }
            if motions.all.is_empty() && !motions.shapes.is_empty() {
                // A face can do something without any movement.
                motions.all.push(motions.still("Still".to_owned(), 1.0));
            }
            Some(Arc::new(motions))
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
        "feet",
        "Feet on the ground",
        "The feet follow steps and slopes. It needs a model with two legs.",
        Holds::Switch(true),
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
    Property::new(
        "blinks",
        "Eyes blink",
        "Every few seconds, by themselves. Only for models with shapes that close the eyes, such \
         as eyeBlinkLeft.",
        Holds::Switch(true),
    ),
    Property::new(
        "more",
        "More movements",
        "Files with movements: clips that were made in the editor, and models that were made for \
         somebody else. People can do the movements of all other people, however tall they are and \
         whatever their joints are called.",
        Holds::List {
            of: &[Property::new(
                Settings::ITEM,
                "File",
                "A clip, or a model with movements.",
                Holds::File(&["aclip", "glb", "gltf"]),
            )],
            default: &[],
        },
    ),
];

fn animation(set: &Settings<'_>) -> Animation {
    let gait = ["idle", "walk", "run"].map(|key| set.text(key).to_owned());
    let fits = set.choice("does") == FITS;
    let has_graph = set.choice("does") == GRAPH;
    let more = set.list("more");
    let more = more.map(|item| item.text(Settings::ITEM).to_owned());
    let mut more: Vec<String> = more.filter(|file| !file.is_empty()).collect();
    crate::clip::in_order(&mut more);
    Animation {
        motion: set.text("motion").to_owned(),
        speed: if fits || has_graph {
            1.0
        } else {
            set.number("speed")
        },
        gait: fits.then_some(gait),
        feet: has_graph && set.switch("feet"),
        blinks: set.switch("blinks"),
        graph: has_graph.then(|| set.text("graph").to_owned()),
        more,
    }
}

type Moving = (Animator, Figure, Face, Gait, Goes, Still);

pub(crate) fn add(app: &mut App) {
    add_held(app);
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

/// The file of the model that an entity has as its shape.
fn model(world: &World, entity: Entity) -> Option<&Path> {
    match world.get::<Form>(entity)? {
        Form::Model(file) => Some(file),
        _ => None,
    }
}

/// On an object that is to be in a hand, until its character is awake.
#[derive(Component, Clone, Debug)]
pub(crate) struct Wants {
    joint: String,
}

const HOLDING: &[Property] = &[Property::new(
    "joint",
    "Held by",
    "A joint of the skeleton, by its name or by what it is: left hand, right hand, head, chest, \
     hips and others.",
    Holds::Text("right hand"),
)];

fn add_held(app: &mut App) {
    app.add_part(PartKind::with(
        HELD,
        "Held",
        "Goes where a hand goes, or another joint of the character that it is inside of. Put it \
         to its place while the character stands as in its file.",
        HOLDING,
        |world, entity, set, _| {
            let joint = set.text("joint").to_owned();
            let mut entity = world.entity_mut(entity);
            entity.remove::<Held>().insert(Wants { joint });
        },
        |world, entity| {
            world.entity_mut(entity).remove::<(Held, Wants)>();
        },
    ));
}

/// Puts things into the hands of those who are awake.
pub(crate) fn take(
    waiting: Query<(Entity, &Wants, &Child), Without<Held>>,
    parents: Query<(Option<&Animator>, Option<&Child>)>,
    mut commands: Commands,
) {
    for (thing, wants, child) in &waiting {
        let mut way = child.local();
        let mut at = child.parent();
        let found = loop {
            let Ok((animator, above)) = parents.get(at) else {
                break None;
            };
            if let Some(animator) = animator {
                break Some((at, animator));
            }
            let Some(above) = above else { break None };
            way = above.local() * way;
            at = above.parent();
        };
        // Its character may still wake up.
        let Some((by, animator)) = found else {
            continue;
        };
        let (_, turn, place) = way.to_scale_rotation_translation();
        let motions = animator.motions();
        let mut thing = commands.entity(thing);
        match Held::new(by, motions, &wants.joint, Some(place), turn) {
            Some(held) => _ = thing.insert(held),
            None => {
                log::warn!("there is no joint {}", wants.joint);
                thing.remove::<Wants>();
            }
        }
    }
}

/// Gives an entity the movements of its model, if it can move and has none yet.
pub(crate) fn wake(world: &mut World, entity: Entity) -> bool {
    if world.get::<Animator>(entity).is_some() {
        return true;
    }
    if world.get::<Still>(entity).is_some() {
        return false;
    }
    let Some(wish) = world.get::<Animation>(entity).cloned() else {
        return false;
    };
    let file = model(world, entity).map(Path::to_owned);
    let folder = world.get_resource::<Shown>().map(|s| s.folder().to_owned());
    let folder = folder.unwrap_or_default();
    let motions = file.and_then(|file| {
        world
            .resource_mut::<Library>()
            .read(&file, &folder, &wish.more)
    });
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
    // A head on a stone does not walk, and nobody has to be told so.
    let gait = wish
        .gait
        .filter(|_| motions.build.hips.is_some() || motions.all.len() > 1);
    let gait = gait.map(|names| names.map(|name| wake(&name)));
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
        let mut library = world.resource_mut::<Library>();
        library.graph(&folder.join(path), &motions)
    });
    let mut entity = world.entity_mut(entity);
    entity.insert(animator);
    if !motions.shapes.is_empty() {
        let mut face = Face::new(Arc::clone(&motions));
        let chance = entity.id().index_u32().wrapping_mul(7919);
        face.set_blinks(wish.blinks.then_some(chance));
        entity.insert(face);
    }
    if let Some(plan) = plan {
        let mut figure = Figure::new(plan);
        if wish.feet {
            figure.set_feet(true);
        }
        entity.insert(figure);
    }
    if let Some(motions) = gait {
        entity.insert(Gait { motions });
    }
    true
}

/// Gives another graph to all who do what this file of the project says, as if it had been
/// changed. They go on in the states in which they are. That is how an editor shows a change
/// at once.
///
/// # Errors
///
/// If the graph does not fit to one of their models. Those keep what they have.
pub fn change_graph(world: &mut World, file: &str, graph: &Graph) -> Result<(), GraphError> {
    let mut all = world.query::<(Entity, &Animation, &Animator)>();
    let all = all
        .iter(world)
        .filter(|(_, a, _)| a.graph.as_deref() == Some(file));
    let all: Vec<_> = all
        .map(|(entity, wish, animator)| (entity, wish.feet, Arc::clone(animator.motions())))
        .collect();
    let mut plans: Vec<Arc<Plan>> = Vec::new();
    let mut trouble = Ok(());
    for (entity, feet, motions) in all {
        let known = plans.iter().find(|p| Arc::ptr_eq(p.motions(), &motions));
        let plan = match known {
            Some(plan) => Arc::clone(plan),
            None => match graph.plan(motions) {
                Ok(plan) => {
                    plans.push(Arc::clone(&plan));
                    plan
                }
                Err(error) => {
                    trouble = Err(error);
                    continue;
                }
            },
        };
        if let Some(mut figure) = world.get_mut::<Figure>(entity) {
            figure.change(plan);
        } else {
            let mut figure = Figure::new(plan);
            figure.set_feet(feet);
            world.entity_mut(entity).insert(figure);
        }
    }
    trouble
}

/// The number of a movement. What is not there is said once.
pub(crate) fn find(
    world: &mut World,
    entity: Entity,
    motions: &Motions,
    name: &str,
) -> Option<usize> {
    let found = motions.find(name);
    if found.is_none() {
        let file = model(world, entity).unwrap_or(Path::new(""));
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
/// use ae_gem_animation::Act;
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
    mirrored: bool,
    section: [f32; 2],
    aim: Option<Aim>,
    then: Vec<Act>,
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
            mirrored: false,
            section: [0.0, 1.0],
            aim: None,
            then: Vec::new(),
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

    /// Left and right change places: a blow with the right hand is one with the left.
    #[must_use]
    pub fn mirrored(mut self) -> Self {
        self.mirrored = true;
        self
    }

    /// Leaves out the beginning of the movement, up to this part of it, from 0 to 1.
    #[must_use]
    pub fn starts_at(mut self, part: f32) -> Self {
        self.section[0] = part;
        self
    }

    /// Leaves out its end, from this part of it on. A movement that is done again and again
    /// repeats what is between [`starts_at`](Self::starts_at) and this, such as a bow that is
    /// held drawn.
    #[must_use]
    pub fn ends_at(mut self, part: f32) -> Self {
        self.section[1] = part;
        self
    }

    /// Does another movement afterwards, with the same part of the body: at the end, or after one
    /// that is done again and again with [`next_animation`](Animated::next_animation). It has its own
    /// speed and fade.
    ///
    /// ```
    /// use ae_gem_animation::Act;
    ///
    /// // Draws a bow, holds it, and shoots with `me.next_animation()`.
    /// let shot = Act::once("Bow").ends_at(0.4)
    ///     .then(Act::new("Bow").starts_at(0.4).ends_at(0.5))
    ///     .then(Act::once("Bow").starts_at(0.5));
    /// ```
    #[must_use]
    pub fn then(mut self, mut next: Act) -> Self {
        let more = std::mem::take(&mut next.then);
        self.then.push(next);
        self.then.extend(more);
        self
    }

    /// Lets the body be at a place in the world when so much of the movement is done, from 0 to
    /// 1, such as the edge that it climbs, or in front of somebody whom it strikes.
    /// [`Animated::animation_travel`] says how far to go in each tick, as with
    /// [`travels`](Self::travels), but longer or shorter steps so that it fits.
    #[must_use]
    pub fn arrives(mut self, place: Position, by: f32) -> Self {
        let facing = self.aim.and_then(|a| a.facing);
        self.aim = Some(Aim { place, facing, by });
        self.travels = true;
        self
    }

    /// Lets it look in a direction when it [arrives](Self::arrives).
    /// [`Animated::animation_turn`] says how far to turn in each tick.
    #[must_use]
    pub fn facing(mut self, direction: Vec3) -> Self {
        if let Some(aim) = &mut self.aim {
            aim.facing = Some(direction);
        }
        self
    }

    fn play(&self, motion: usize) -> Play<'_> {
        Play {
            motion,
            joint: &self.joint,
            speed: self.speed,
            fade: self.fade,
            is_once: self.is_once,
            travels: self.travels,
            mirrored: self.mirrored,
            section: self.section,
            aim: self.aim,
        }
    }

    /// Whether it can only be done by a [`Figure`].
    fn is_special(&self) -> bool {
        let is_whole = self.section == [0.0, 1.0] && self.then.is_empty();
        self.travels || self.mirrored || !self.joint.is_empty() || !is_whole
    }
}

impl From<&str> for Act {
    fn from(motion: &str) -> Self {
        Self::new(motion)
    }
}

/// What scripts hear when a [moment](crate::Moment) of a graph comes, such as a foot
/// that comes down. The object that moves hears it, and all that it is inside of.
///
/// ```
/// use ae_gem_animation::Happened;
/// use astra_engine::prelude::*;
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
    /// It has ended. Only moments that go on for a while do.
    pub is_over: bool,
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
        heard.extend(what.map(|what| Happened {
            what,
            who,
            is_over: false,
        }));
        let what = figure.ended().iter().cloned();
        heard.extend(what.map(|what| Happened {
            what,
            who,
            is_over: true,
        }));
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
    /// Goes on to what comes [after](Act::then) the movement that was begun last, or ends it.
    fn next_animation(&mut self);
    /// Gives way to a blow with a part of the body and comes back by itself, while everything
    /// else goes on: `me.flinch("head", Vec3::X * 6.0)`. The kick is a speed in the world in m/s:
    /// 3 is a push, and 10 is a hard blow. It needs no movement in the file, and works for
    /// animals too. False if there is no such joint.
    fn flinch(&mut self, joint: &str, kick: Vec3) -> bool;
    /// Like [`flinch`](Self::flinch), at a place in the world, such as where a bullet has hit. The
    /// nearest part of the body gives way.
    fn flinch_at(&mut self, place: Position, kick: Vec3) -> bool;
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
    /// How far a movement that [travels](Act::travels) has turned in the last tick, in radians to
    /// the left: `me.turn(Quat::from_rotation_y(me.animation_turn()))`.
    fn animation_turn(&self) -> f32;
    /// Whether the graph is in a state of its first layer, or in one inside of it: `Air` is also
    /// so in `Air/Land`.
    fn is_in_state(&self, state: &str) -> bool;
    /// Whether a [moment](crate::Moment) that has an end goes on, such as the time in which a
    /// sword can hurt.
    fn is_during(&self, moment: &str) -> bool;
    /// Puts the feet on steps and slopes, or no longer. An object with a graph does this by
    /// itself. False if the model has no two legs.
    fn set_feet_on_ground(&mut self, is_on: bool) -> bool;
    /// Turns its head to a place or an object, as long as that is not behind it:
    /// `me.look_with_head(enemy)`. False if the model has no head.
    fn look_with_head(&mut self, goal: impl Into<Goal>) -> bool;
    /// Looks ahead again.
    fn look_ahead(&mut self);
    /// Reaches for a place or an object with a hand: `me.reach("right hand", door_handle)`. A foot
    /// can do it too, such as on a pedal: `left foot`. It goes on until [`take_back`](Self::take_back), and follows what moves. False if the model has no
    /// such hand.
    fn reach(&mut self, hand: &str, goal: impl Into<Goal>) -> bool;
    /// Like [`reach`](Self::reach), and the hand is turned with the thing, such as the left hand
    /// on a rifle. `turn` is how the hand is turned as seen from the thing.
    fn reach_turned(&mut self, hand: &str, goal: impl Into<Goal>, turn: Quat) -> bool;
    /// Takes a hand back that reached for something.
    fn take_back(&mut self, hand: &str);
    /// Takes an object into a hand, or onto another joint: `me.hold(sword, "right hand")`. Its
    /// middle comes to the joint, and it is turned as the model is in its file. One that falls
    /// or collides should be told not to first. False if there is no such joint.
    fn hold(&mut self, thing: Entity, joint: &str) -> bool;
    /// Lets an object go that it holds. It stays where it is.
    fn put_down(&mut self, thing: Entity);
    /// Says how fast and where it wants to go, in m/s, for a state of its graph that chooses its
    /// movements by itself: `me.want_to_go(wish)`. Tell it what the player asks for, before that
    /// is evened out, and it starts, stops and turns in time. Without it, it goes by how it
    /// walks.
    fn want_to_go(&mut self, velocity: Vec3);
    /// Falls to the ground like a real body: `me.fall(blow * 3.0)`, where the blow is a speed in
    /// m/s that it gets in addition. It cannot walk until [`get_up`](Self::get_up). The object
    /// comes along, also a character that the model is inside of. False if the model is not
    /// built like a person.
    fn fall(&mut self, kick: Vec3) -> bool;
    /// Gets up from the ground, in some seconds. A movement that is begun at the same time, such
    /// as one of the file that gets up, is seen more and more.
    fn get_up(&mut self, seconds: f32);
    /// Whether it falls, lies on the ground or gets up.
    fn is_down(&self) -> bool;
    /// Whether it has fallen and does not move any more.
    fn lies_still(&self) -> bool;
    /// Shows so much of a shape that blends, from 0 to 1, whatever its movements say:
    /// `me.set_shape("jawOpen", 0.4, 0.1)` opens the mouth in a tenth of a second. A name without
    /// a side means both: `mouthSmile` is `mouthSmile_L` and `mouthSmile_R`. False if the model
    /// has no such shape.
    fn set_shape(&mut self, name: &str, value: f32, seconds: f32) -> bool;
    /// Gives a shape back to its movements, in some seconds. With an empty name all of them.
    fn free_shape(&mut self, name: &str, seconds: f32);
    /// How much of a shape is seen. 0 if the model does not have it.
    fn shape(&self, name: &str) -> f32;
    /// Lets the eyes blink by themselves, or no longer, such as for somebody who sleeps.
    fn set_blinking(&mut self, is_on: bool);
    /// Where a joint is, such as `right hand` or a name in the file.
    fn joint_position(&self, joint: &str) -> Option<Position>;
}

/// The figure of an entity. One in a crowd becomes a hero for that.
fn figure<'a>(me: &'a mut Me<'_>) -> Option<Mut<'a, Figure>> {
    let entity = me.entity();
    if !wake(me.world(), entity) {
        return None;
    }
    if me.get::<Figure>().is_none() {
        let motions = Arc::clone(me.get::<Animator>()?.motions());
        me.insert(Figure::over(motions));
    }
    me.get_mut::<Figure>()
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
        if has_graph || act.is_special() {
            if self.get::<Figure>().is_none() {
                self.insert(Figure::over(motions));
            }
            let mut next = Vec::new();
            for act in &act.then {
                // One that is not there is left out, which is told.
                let motions = self.get::<Animator>().map(|a| Arc::clone(a.motions()));
                let motion = motions.and_then(|m| find(self.world(), entity, &m, &act.motion));
                next.extend(motion.map(|motion| (act, motion)));
            }
            let plays = self.get_mut::<Figure>().is_some_and(|mut figure| {
                let plays = figure.play(act.play(motion));
                for (next, motion) in next {
                    let joint = &*act.joint;
                    figure.play_then(Play {
                        joint,
                        ..next.play(motion)
                    });
                }
                plays
            });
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

    fn next_animation(&mut self) {
        if let Some(mut figure) = self.get_mut::<Figure>() {
            figure.go_on();
        }
    }

    fn flinch(&mut self, joint: &str, kick: Vec3) -> bool {
        figure(self).is_some_and(|mut f| f.hit(joint, kick))
    }

    fn flinch_at(&mut self, place: Position, kick: Vec3) -> bool {
        let figure = figure(self).map(|mut f| f.hit_at(place, kick));
        figure.is_some()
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

    fn animation_turn(&self) -> f32 {
        self.get::<Figure>().map_or(0.0, Figure::turned)
    }

    fn is_in_state(&self, state: &str) -> bool {
        self.get::<Figure>().is_some_and(|f| f.is_in(0, state))
    }

    fn is_during(&self, moment: &str) -> bool {
        self.get::<Figure>().is_some_and(|f| f.is_during(moment))
    }

    fn set_feet_on_ground(&mut self, is_on: bool) -> bool {
        figure(self).is_some_and(|mut f| f.set_feet(is_on))
    }

    fn look_with_head(&mut self, goal: impl Into<Goal>) -> bool {
        let goal = Some(goal.into());
        figure(self).is_some_and(|mut f| f.look_at(goal))
    }

    fn want_to_go(&mut self, velocity: Vec3) {
        if let Some(mut figure) = self.get_mut::<Figure>() {
            figure.want(Some(velocity));
        }
    }

    fn look_ahead(&mut self) {
        if let Some(mut figure) = self.get_mut::<Figure>() {
            figure.look_at(None);
        }
    }

    fn reach(&mut self, hand: &str, goal: impl Into<Goal>) -> bool {
        let goal = Some(goal.into());
        figure(self).is_some_and(|mut f| f.reach(hand, goal))
    }

    fn reach_turned(&mut self, hand: &str, goal: impl Into<Goal>, turn: Quat) -> bool {
        let goal = Some(goal.into());
        figure(self).is_some_and(|mut f| f.reach_turned(hand, goal, Some(turn)))
    }

    fn take_back(&mut self, hand: &str) {
        if let Some(mut figure) = self.get_mut::<Figure>() {
            figure.reach(hand, None);
        }
    }

    fn hold(&mut self, thing: Entity, joint: &str) -> bool {
        let entity = self.entity();
        if !wake(self.world(), entity) {
            return false;
        }
        let motions = self.get::<Animator>().map(|a| Arc::clone(a.motions()));
        let held = motions.and_then(|m| Held::new(entity, &m, joint, None, Quat::IDENTITY));
        let (Some(held), Ok(mut thing)) = (held, self.world().get_entity_mut(thing)) else {
            return false;
        };
        thing.insert(held);
        true
    }

    fn put_down(&mut self, thing: Entity) {
        let entity = self.entity();
        if let Ok(mut thing) = self.world().get_entity_mut(thing)
            && thing.get::<Held>().is_some_and(|h| h.by == entity)
        {
            thing.remove::<(Held, Wants)>();
        }
    }

    fn fall(&mut self, kick: Vec3) -> bool {
        if self.get::<Falls>().is_some() {
            return true;
        }
        let can = figure(self).is_some_and(|f| f.plan().motions().build.is_person());
        if can {
            self.insert(Falls::new(kick));
        }
        can
    }

    fn get_up(&mut self, seconds: f32) {
        if let Some(mut falls) = self.get_mut::<Falls>() {
            falls.get_up(seconds);
        }
    }

    fn is_down(&self) -> bool {
        let is_down = self.get::<Figure>().is_some_and(Figure::is_down);
        is_down || self.get::<Falls>().is_some()
    }

    fn lies_still(&self) -> bool {
        self.get::<Falls>().is_some_and(Falls::is_at_rest)
    }

    fn set_shape(&mut self, name: &str, value: f32, seconds: f32) -> bool {
        let entity = self.entity();
        if !wake(self.world(), entity) {
            return false;
        }
        let face = self.get_mut::<Face>();
        let is_there = face.is_some_and(|mut face| face.set(name, value, seconds));
        if !is_there
            && self
                .world()
                .resource_mut::<Library>()
                .misses(Path::new(""), name)
        {
            log::warn!("there is no shape {name}");
        }
        is_there
    }

    fn free_shape(&mut self, name: &str, seconds: f32) {
        if let Some(mut face) = self.get_mut::<Face>() {
            face.free(name, seconds);
        }
    }

    fn shape(&self, name: &str) -> f32 {
        self.get::<Face>()
            .and_then(|f| f.get(name))
            .unwrap_or_default()
    }

    fn set_blinking(&mut self, is_on: bool) {
        let entity = self.entity();
        if wake(self.world(), entity)
            && let Some(mut face) = self.get_mut::<Face>()
        {
            face.set_blinks(is_on.then_some(entity.index_u32().wrapping_mul(7919)));
        }
    }

    fn joint_position(&self, joint: &str) -> Option<Position> {
        let animator = self.get::<Animator>()?;
        let joint = animator.motions().joint(joint)?;
        let spot = joint_spot(animator, self.get::<Figure>(), joint, now(self));
        let way = self.rotation() * (spot.translation * self.scale());
        Some(self.place() + way)
    }
}
