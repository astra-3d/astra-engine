//! Thousands of scripts at the same time, on all cores.

use std::any::{Any, TypeId, type_name};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use ae_app::TickTime;
use ae_core::log;
use ae_ecs::component::Mutable;
use ae_ecs::name::Name;
use ae_ecs::prelude::*;
use ae_ecs::tasks::{ComputeTaskPool, TaskPool};
use ae_look::Smooth;
use ae_world::glam::{Quat, Vec3};
use ae_world::{Position, Sector, Transform};

use crate::dice::Dice;
use crate::run::{Live, Waits, settle};
use crate::{Me, Script};

/// Fewer scripts are not worth waking other threads.
const FEW: usize = 64;
/// The most scripts that a thread takes at a time, so that none has to wait long for the last.
const MANY: usize = 512;

type Late = (Entity, Box<dyn FnOnce(&mut Me<'_>) + Send>);

/// One of many scripts that run at the same time, in [`Script::crowd_update`].
///
/// It sees the world as it was before the first of them ran, so it does not matter who comes
/// first. It can change only itself. Everything else waits for [`later`](Self::later).
pub struct One<'w> {
    seen: &'w Seen<'w>,
    entity: Entity,
    place: Position,
    transform: Transform,
    dice: Dice,
    out: &'w mut Out,
    is_unused: bool,
}

/// What all scripts of a crowd look at together.
struct Seen<'w> {
    world: &'w World,
    delta: f32,
    crowd: &'w [(Entity, Position)],
    squares: OnceLock<Squares>,
    /// Where the scripts of other kinds are, for those that were asked for.
    kinds: Mutex<Vec<(TypeId, Places)>>,
}

type Places = Arc<Vec<(Entity, Position)>>;

/// What the scripts of one thread want.
#[derive(Default)]
struct Out {
    columns: Vec<(TypeId, Box<dyn Column>)>,
    late: Vec<Late>,
    kinds: Vec<(TypeId, Places)>,
}

/// New values of one type of component.
trait Column: Any + Send {
    fn write(self: Box<Self>, world: &mut World);
    fn any(&mut self) -> &mut dyn Any;
}

struct Values<C>(Vec<(Entity, C)>);

impl<C: Component<Mutability = Mutable>> Column for Values<C> {
    fn write(self: Box<Self>, world: &mut World) {
        for (entity, value) in self.0 {
            if let Some(mut now) = world.get_mut::<C>(entity) {
                *now = value;
            } else if let Ok(mut entity) = world.get_entity_mut(entity) {
                entity.insert(value);
            }
        }
    }

    fn any(&mut self) -> &mut dyn Any {
        self
    }
}

/// All of a crowd by their place, in squares of some metres.
struct Squares {
    base: Position,
    side: f32,
    first: Vec<u32>,
    next: Vec<u32>,
}

impl Squares {
    fn new(crowd: &[(Entity, Position)]) -> Self {
        let count = (crowd.len() * 2).next_power_of_two();
        let mut new = Self {
            base: crowd.first().map_or(Position::default(), |(_, at)| *at),
            side: 4.0,
            first: vec![u32::MAX; count],
            next: vec![u32::MAX; crowd.len()],
        };
        for (i, (_, at)) in crowd.iter().enumerate() {
            let [x, z] = new.square(*at);
            let slot = new.slot(x, z);
            new.next[i] = std::mem::replace(&mut new.first[slot], i as u32);
        }
        new
    }

    fn square(&self, at: Position) -> [i64; 2] {
        let way = at - self.base;
        [way.x, way.z].map(|v| (v / self.side).floor() as i64)
    }

    fn slot(&self, x: i64, z: i64) -> usize {
        let mixed = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (z as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        (mixed ^ (mixed >> 32)) as usize & (self.first.len() - 1)
    }
}

impl One<'_> {
    /// The object.
    pub fn entity(&self) -> Entity {
        self.entity
    }

    /// How long a tick takes, in seconds.
    pub fn delta(&self) -> f32 {
        self.seen.delta
    }

    /// Where it is, exact everywhere.
    pub fn place(&self) -> Position {
        self.place
    }

    /// Puts it somewhere.
    pub fn set_place(&mut self, place: Position) {
        self.place = place;
    }

    /// Where it is, in metres from the middle of the world.
    pub fn position(&self) -> Vec3 {
        self.place - Position::default()
    }

    /// Puts it somewhere, in metres from the middle of the world.
    pub fn set_position(&mut self, position: Vec3) {
        self.place = Position::default() + position;
    }

    /// Moves it along the axes of the world.
    pub fn walk(&mut self, way: Vec3) {
        self.place = self.place + way;
    }

    /// Moves it along its own axes: x is to its right, y is up, and -z is ahead.
    pub fn walk_ahead(&mut self, way: Vec3) {
        self.walk(self.transform.rotation * way);
    }

    /// How it is turned.
    pub fn rotation(&self) -> Quat {
        self.transform.rotation
    }

    /// Turns it to a fixed direction.
    pub fn set_rotation(&mut self, rotation: Quat) {
        self.transform.rotation = rotation;
    }

    /// The direction in which it looks.
    pub fn forward(&self) -> Vec3 {
        self.transform.rotation * Vec3::NEG_Z
    }

    /// Lets it look along a way, on level ground.
    pub fn look_along(&mut self, way: Vec3) {
        if way.with_y(0.0).length_squared() > 1e-8 {
            self.transform.rotation = Quat::from_rotation_y((-way.x).atan2(-way.z));
        }
    }

    /// Where another object was before this tick.
    pub fn place_of(&self, other: Entity) -> Option<Position> {
        place_of(self.seen.world, other)
    }

    /// The way to another object, in metres.
    pub fn way_to(&self, other: Entity) -> Option<Vec3> {
        self.place_of(other).map(|place| place - self.place)
    }

    /// The nearest object with another kind of script, up to a distance. Every one of the crowd
    /// looks at all of them, so this is for few, such as players.
    pub fn nearest<S: Script>(&mut self, reach: f32) -> Option<Entity> {
        let own = TypeId::of::<S>();
        let known = self.out.kinds.iter().position(|(kind, _)| *kind == own);
        let at = known.unwrap_or_else(|| {
            let places = self.seen.places::<S>();
            self.out.kinds.push((own, places));
            self.out.kinds.len() - 1
        });
        let all = self.out.kinds[at].1.iter();
        let far = all.map(|(entity, place)| (*entity, (*place - self.place).length_squared()));
        let far = far.filter(|(entity, far)| *entity != self.entity && *far <= reach * reach);
        far.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(e, _)| e)
    }

    /// Looks at each of the same crowd that is up to 20 m away, with the way to it.
    pub fn each_near(&self, reach: f32, mut each: impl FnMut(Entity, Vec3)) {
        let reach = reach.clamp(0.0, 20.0);
        let squares = (self.seen.squares).get_or_init(|| Squares::new(self.seen.crowd));
        let [low, high] =
            [-reach, reach].map(|r| squares.square(self.place + Vec3::new(r, 0.0, r)));
        for z in low[1]..=high[1] {
            for x in low[0]..=high[0] {
                let mut next = squares.first[squares.slot(x, z)];
                while let Some((entity, place)) = self.seen.crowd.get(next as usize) {
                    next = squares.next[next as usize];
                    let way = *place - self.place;
                    let is_near = way.length_squared() <= reach * reach;
                    // Others can share a slot, and would be seen twice.
                    if is_near && *entity != self.entity && squares.square(*place) == [x, z] {
                        each(*entity, way);
                    }
                }
            }
        }
    }

    /// Any number from 0 up to, but not, 1.
    pub fn random(&mut self) -> f32 {
        self.dice.part()
    }

    /// Chance with more functions, as [`Me::dice`](crate::Me::dice).
    pub fn dice(&mut self) -> &mut Dice {
        &mut self.dice
    }

    /// A component as it was before this tick.
    pub fn get<C: Component>(&self) -> Option<&C> {
        self.seen.world.get::<C>(self.entity)
    }

    /// A component of another object as it was before this tick.
    pub fn get_of<C: Component>(&self, other: Entity) -> Option<&C> {
        self.seen.world.get::<C>(other)
    }

    /// Something that there is only once in the world.
    pub fn resource<R: Resource>(&self) -> Option<&R> {
        self.seen.world.get_resource::<R>()
    }

    /// The whole world as it was before this tick, for everything that is not here.
    pub fn peek(&self) -> &World {
        self.seen.world
    }

    /// Gives it a component, or another value of one that it has. It is there after all of the
    /// crowd have run. For the place, use [`walk`](Self::walk) and the like.
    pub fn put<C: Component<Mutability = Mutable>>(&mut self, value: C) {
        let own = TypeId::of::<C>();
        let known = self.out.columns.iter().position(|(kind, _)| *kind == own);
        let at = known.unwrap_or_else(|| {
            let new: Box<dyn Column> = Box::new(Values::<C>(Vec::new()));
            self.out.columns.push((own, new));
            self.out.columns.len() - 1
        });
        if let Some(values) = self.out.columns[at].1.any().downcast_mut::<Values<C>>() {
            values.0.push((self.entity, value));
        }
    }

    /// Does something that reaches further, such as sending a message, after all of the crowd
    /// have run. This happens one after the other, so it is for what is rare.
    pub fn later(&mut self, act: impl FnOnce(&mut Me<'_>) + Send + 'static) {
        self.out.late.push((self.entity, Box::new(act)));
    }

    /// Only the empty function of [`Script`] says this.
    pub(crate) fn mark_unused(&mut self) {
        self.is_unused = true;
    }
}

fn place_of(world: &World, entity: Entity) -> Option<Position> {
    Some(Position {
        sector: *world.get::<Sector>(entity)?,
        local: world.get::<Transform>(entity)?.translation,
    })
}

impl Seen<'_> {
    fn places<S: Script>(&self) -> Places {
        let own = TypeId::of::<S>();
        let mut kinds = self.kinds.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, places)) = kinds.iter().find(|(kind, _)| *kind == own) {
            return Arc::clone(places);
        }
        let mut places = Vec::new();
        if let Some(mut all) = self.world.try_query_filtered::<Entity, With<Live<S>>>() {
            let all = all.iter(self.world);
            places.extend(all.filter_map(|e| Some((e, place_of(self.world, e)?))));
        }
        let places = Arc::new(places);
        kinds.push((own, Arc::clone(&places)));
        places
    }
}

/// Something that is out of the world while it runs.
struct Job<T> {
    entity: Entity,
    what: T,
    transform: Transform,
    /// Whether it has another place now.
    moved: Option<Position>,
    is_turned: bool,
}

/// Runs something of a gem for many objects at the same time, as [`Script::crowd_update`] does
/// for scripts. Keep it in a `Local`, so that its memory is used again.
///
/// Take from each object what has to change, [`add`](Self::add) it, and [`run`](Self::run).
pub struct Crowd<T> {
    jobs: Vec<Job<T>>,
    places: Vec<(Entity, Position)>,
}

impl<T> Default for Crowd<T> {
    fn default() -> Self {
        Self {
            jobs: Vec::new(),
            places: Vec::new(),
        }
    }
}

impl<T> std::fmt::Debug for Crowd<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Crowd")
            .field("count", &self.jobs.len())
            .finish()
    }
}

impl<T: Send> Crowd<T> {
    /// Adds an object with something that was taken out of the world.
    pub fn add(&mut self, entity: Entity, sector: Sector, transform: Transform, what: T) {
        let local = transform.translation;
        self.places.push((entity, Position { sector, local }));
        self.jobs.push(Job {
            entity,
            what,
            transform,
            moved: None,
            is_turned: false,
        });
    }

    /// Runs all that were added, and gives each back with `back`. After that comes what they
    /// have changed about themselves, and then what they wanted to do
    /// [later](One::later). The result does not depend on how many cores there are, but on the
    /// order in which they were added. `name` is said if one of them fails.
    pub fn run(
        &mut self,
        world: &mut World,
        name: &str,
        run: impl Fn(&mut T, &mut One<'_>) + Sync,
        back: impl FnMut(&mut World, Entity, T),
    ) {
        self.go(world, name, run, back);
    }

    /// Says whether they do nothing at all.
    fn go(
        &mut self,
        world: &mut World,
        name: &str,
        act: impl Fn(&mut T, &mut One<'_>) + Sync,
        mut back: impl FnMut(&mut World, Entity, T),
    ) -> bool {
        let mut is_unused = false;
        let jobs = &mut self.jobs;
        if jobs.is_empty() {
            return is_unused;
        }
        let roll = world.get_resource_or_init::<Dice>().roll();
        let seen = Seen {
            world,
            delta: world
                .get_resource::<TickTime>()
                .map_or(0.0, |t| t.delta.as_secs_f32()),
            crowd: &self.places,
            squares: OnceLock::new(),
            kinds: Mutex::default(),
        };
        let run = |jobs: &mut [Job<T>], first: usize| run(&seen, jobs, first, roll, &act);
        let outs = if jobs.len() < FEW {
            vec![run(jobs, 0)]
        } else {
            let pool = ComputeTaskPool::get_or_init(TaskPool::default);
            let each = jobs
                .len()
                .div_ceil(pool.thread_num().max(1) * 2)
                .clamp(FEW / 2, MANY);
            pool.scope(|scope| {
                for (i, some) in jobs.chunks_mut(each).enumerate() {
                    let run = &run;
                    scope.spawn(async move { run(some, i * each) });
                }
            })
        };
        let mut panicked = None;
        let mut late = Vec::new();
        let mut columns = Vec::new();
        for (out, unused, panic) in outs {
            is_unused |= unused;
            columns.extend(out.columns);
            late.extend(out.late);
            panicked = panicked.or(panic);
        }
        self.places.clear();
        for job in jobs.drain(..) {
            back(world, job.entity, job.what);
            if job.moved.is_none() && !job.is_turned {
                continue;
            }
            let Ok(mut entity) = world.get_entity_mut(job.entity) else {
                continue;
            };
            if let Some(moved) = job.moved
                && let Some(mut sector) = entity.get_mut::<Sector>()
            {
                sector.set_if_neq(moved.sector);
            }
            if let Some(mut transform) = entity.get_mut::<Transform>() {
                *transform = job.transform;
            }
            // What moves in ticks is drawn between them, or it would stutter.
            if !entity.contains::<Smooth>() {
                entity.insert(Smooth::default());
            }
        }
        for (_, column) in columns {
            column.write(world);
        }
        for (entity, act) in late {
            if world.get_entity(entity).is_ok() {
                act(&mut Me::new(world, entity, true));
                settle(world);
            }
        }
        if let Some((entity, panic)) = panicked {
            let object = world.get::<Name>(entity).map_or("?", Name::as_str);
            log::error!("{name} on \"{object}\" failed");
            resume_unwind(panic);
        }
        is_unused
    }
}

type Found<'s, S> = &'s mut QueryState<
    (
        Entity,
        &'static mut Live<S>,
        &'static Sector,
        &'static Transform,
    ),
    Without<Waits>,
>;

pub(crate) fn crowd_update<S: Script>(
    world: &mut World,
    found: Found<'_, S>,
    mut crowd: Local<Crowd<S>>,
    mut is_unused: Local<bool>,
) {
    if *is_unused {
        return;
    }
    for (entity, mut live, sector, transform) in found.iter_mut(world) {
        if !live.runs() {
            continue;
        }
        if let Some(script) = live.bypass_change_detection().script.take() {
            crowd.add(entity, *sector, *transform, script);
        }
    }
    let name = type_name::<S>();
    *is_unused |= crowd.go(
        world,
        name,
        crate::failing::crowd_update::<S>,
        |world, entity, script| {
            if let Some(mut live) = world.get_mut::<Live<S>>(entity) {
                live.bypass_change_detection().script = Some(script);
            }
        },
    );
}

type Panic = (Entity, Box<dyn Any + Send>);

fn run<T>(
    seen: &Seen<'_>,
    jobs: &mut [Job<T>],
    first: usize,
    roll: u64,
    act: &impl Fn(&mut T, &mut One<'_>),
) -> (Out, bool, Option<Panic>) {
    let mut out = Out::default();
    let mut is_unused = false;
    for (i, job) in jobs.iter_mut().enumerate() {
        let before = seen.crowd[first + i].1;
        let mut one = One {
            seen,
            entity: job.entity,
            place: before,
            transform: job.transform,
            // The same whichever thread it is on.
            dice: Dice::of(roll, (first + i) as u64),
            out: &mut out,
            is_unused: false,
        };
        let what = &mut job.what;
        let done = catch_unwind(AssertUnwindSafe(|| act(what, &mut one)));
        is_unused |= one.is_unused;
        job.is_turned = one.transform.rotation != job.transform.rotation;
        job.moved = (one.place != before && one.place.local.is_finite()).then_some(one.place);
        job.transform = one.transform;
        if let Some(moved) = job.moved {
            job.transform.translation = moved.local;
        }
        if let Err(panic) = done {
            return (out, is_unused, Some((job.entity, panic)));
        }
        if is_unused {
            break;
        }
    }
    (out, is_unused, None)
}
