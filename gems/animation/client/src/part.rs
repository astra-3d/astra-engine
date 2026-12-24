//! What scenes and scripts can do with movements.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use ae_gem_animation::{Animator, Gait, Goes, Motions, seconds};
use astra_engine_client::prelude::*;
use astra_engine_client::scene::{AddPart, Holds, Meshes, PartKind, Property, Settings};

/// The key of the part that lets a model move.
pub const ANIMATION: &str = "animation";

/// What a model does by itself.
#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct Animation {
    motion: String,
    speed: f32,
    /// Standing, walking and running.
    gait: Option<[String; 3]>,
}

/// The movements could not be read, which was said once.
#[derive(Component)]
pub(crate) struct Still;

/// The movements that were read.
#[derive(Resource, Default)]
pub(crate) struct Library {
    files: HashMap<(PathBuf, Option<SystemTime>), Option<Arc<Motions>>>,
    missed: HashSet<(PathBuf, String)>,
}

impl Library {
    fn read(&mut self, path: &Path) -> Option<Arc<Motions>> {
        let changed = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        let key = (path.to_owned(), changed);
        let known = self.files.entry(key).or_insert_with(|| {
            Motions::read(path)
                .inspect_err(|error| log::error!(file = %path.display(), "{error}"))
                .ok()
                .map(Arc::new)
        });
        known.clone().filter(|m| !m.all.is_empty())
    }
}

const FITS: &str = "To how fast it goes";
const ONE: &str = "One movement";

const PROPERTIES: &[Property] = &[
    Property::new(
        "does",
        "Does",
        "It stands, walks and runs by how fast it goes, so that its feet do not slide. Or it does \
         one movement again and again.",
        Holds::Choice(&[FITS, ONE]),
    ),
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
    Animation {
        motion: set.text("motion").to_owned(),
        speed: if fits { 1.0 } else { set.number("speed") },
        gait: fits.then_some(gait),
    }
}

type Moving = (Animator, Gait, Goes, Still);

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
    let mut entity = world.entity_mut(entity);
    entity.insert(animator);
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
        let key = (file.to_owned(), name.to_owned());
        let mut library = world.resource_mut::<Library>();
        if library.missed.insert(key.clone()) {
            let all: Vec<&str> = motions.all.iter().map(|m| m.name.as_str()).collect();
            let all = all.join(", ");
            log::warn!(file = %key.0.display(), "there is no movement {name}, but there are: {all}");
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
}

impl Act {
    /// Again and again, until something else begins.
    pub fn new(motion: impl Into<String>) -> Self {
        Self {
            motion: motion.into(),
            speed: 1.0,
            fade: 0.2,
            is_once: false,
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
}

impl From<&str> for Act {
    fn from(motion: &str) -> Self {
        Self::new(motion)
    }
}

/// Movements for [`Me`], for objects with the part `Animation`. Names are those in the file of
/// the model, and large and small letters do not matter.
pub trait Animated {
    /// Begins a movement. `me.animate("Wave")` does it again and again, and
    /// `me.animate(Act::once("Attack"))` once. False if the model has none with this name.
    ///
    /// One that stands and walks by itself goes back to that after a movement that is done once.
    /// One that is done again and again ends it, until [`walk_again`](Self::walk_again).
    fn animate(&mut self, act: impl Into<Act>) -> bool;
    /// Stands, walks and runs by itself again.
    fn walk_again(&mut self);
    /// The name of the movement that it does.
    fn animation(&self) -> Option<&str>;
    /// Whether it does this movement.
    fn is_animating(&self, motion: &str) -> bool;
    /// How much of the movement is done, from 0 to 1, such as to know when a sword is in front.
    fn animation_part(&self) -> f32;
    /// How fast the movement is. 1 is as in the file, and at 0 it freezes.
    fn set_animation_speed(&mut self, speed: f32);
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
        let motion = animator.motions().all.get(animator.motion())?;
        Some(&motion.name)
    }

    fn is_animating(&self, motion: &str) -> bool {
        let animator = self.get::<Animator>();
        animator.is_some_and(|a| a.motions().find(motion) == Some(a.motion()))
    }

    fn animation_part(&self) -> f32 {
        let now = now(self);
        self.get::<Animator>().map_or(0.0, |a| a.part(now) as f32)
    }

    fn set_animation_speed(&mut self, speed: f32) {
        let now = now(self);
        if let Some(mut animator) = self.get_mut::<Animator>() {
            animator.set_speed(speed, now);
        }
    }
}
