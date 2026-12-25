//! Lets birds, drones and ghosts find their way through the air.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use ae_gem_physics::{Body, Character, Collider, Locks, Look, Physics, Shape, Velocity};
use astra_engine::ecs::tasks::{ComputeTaskPool, TaskPool};
use astra_engine::prelude::*;

use crate::air::{Air, Found, Grain, Quest};
use crate::{Destination, Going, Trip, Way};

/// How often a flyer looks whether its way is still free, in ticks.
const LOOK: u32 = 12;
/// How often it looks again where there was no way.
const AGAIN: u32 = 90;
/// A goal that moved less than this is still the same for a way to it, in metres.
const MOVED: f32 = 3.0;
/// How many look for a way at the same time. More have to wait. It does not depend on the
/// machine, so that the same input gives the same result everywhere.
const QUESTS: usize = 8;
/// How many cells each of those looks at in a tick.
const BUDGET: u32 = 400;
/// A search first uses cells that are so large that the way is about this many of them.
const CELLS: f32 = 24.0;
/// How much higher it tries to fly over things, in metres.
const HIGHER: [f32; 7] = [1.0, 3.0, 7.0, 14.0, 28.0, 56.0, 112.0];
/// A way over things that is this many times as long as the straight one is only taken until a
/// search has found a better one.
const LONG: f32 = 2.0;
/// How many ways are remembered, for others who want to go to the same place.
const KNOWN: usize = 48;
/// How many corners of a known way one looks at.
const TRIES: usize = 5;
/// How much more room than they need they leave between them.
const ROOM: f32 = 1.35;
/// The most others that one keeps away from.
const NEAR: usize = 8;

/// Flies where a [`Trip`] leads, around whatever is in the way. It has no weight, and stays in
/// the air where it is when it has nowhere to go.
///
/// It is a free body of the gem for physics, so it bumps into things and can be pushed. Ways are
/// for the ball around its [`Collider`].
///
/// ```
/// use ae_gem_navigation::{Flyer, NavigationGem, Trip, Way};
/// use ae_gem_physics::PhysicsGem;
/// use astra_engine::prelude::*;
///
/// let mut app = App::new();
/// app.add_gem(PhysicsGem).add_gem(NavigationGem);
/// let goal = Position::default() + Vec3::new(4.0, 9.0, 0.0);
/// let drone = (Flyer::default(), Trip::to(goal, 6.0), Transform::at(Vec3::Y * 2.0));
/// let drone = app.world_mut().spawn(drone).id();
/// app.run_ticks(60 * 4).unwrap();
/// assert!(app.world().get::<Way>(drone).unwrap().has_arrived());
/// ```
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Transform, Way, Flight, Body = floating(), Collider = ball())]
pub struct Flyer {
    /// How quickly it changes its speed, in m/s².
    pub quick: f32,
    /// How quickly it turns to where it flies, in degrees in a second. 0 leaves that to others.
    pub turns: f32,
}

impl Default for Flyer {
    fn default() -> Self {
        Self {
            quick: 14.0,
            turns: 300.0,
        }
    }
}

fn floating() -> Body {
    Body {
        gravity: 0.0,
        locks: Locks::UPRIGHT,
        ..Body::default()
    }
}

fn ball() -> Collider {
    Collider::new(Shape::Ball(0.4))
}

/// Where somebody is on the way through the air.
#[derive(Component, Clone, Debug, Default)]
pub(crate) struct Flight {
    trip: Option<Trip>,
    /// The corners of its way. The last one is the goal.
    path: Arc<[Position]>,
    next: usize,
    /// Ticks until it looks again.
    wait: u32,
    radius: f32,
    /// Where the trip leads now.
    goal: Option<Position>,
    is_asking: bool,
    /// How fast it wants to go in this tick, and where to.
    wish: Vec3,
}

impl Flight {
    /// From where it is to its goal. For tools.
    pub fn route(&self, from: Position) -> Vec<Position> {
        let left = self.path.get(self.next..).unwrap_or_default();
        [from].into_iter().chain(left.iter().copied()).collect()
    }
}

/// A way that somebody has found.
struct Known {
    grain: Grain,
    path: Arc<[Position]>,
}

struct Asked {
    who: Entity,
    quest: Quest,
    /// What it is about without what is only for this try.
    grain: Grain,
}

/// Those who look for a way, and what they have found.
#[derive(Resource, Default)]
pub(crate) struct Quests {
    waiting: VecDeque<Asked>,
    known: VecDeque<Known>,
    /// How many have arrived somewhere.
    there: HashMap<Spot, u32>,
}

type Flying = (
    Entity,
    &'static Flyer,
    &'static Trip,
    &'static Collider,
    &'static mut Flight,
    &'static mut Way,
    &'static Velocity,
    &'static Sector,
    &'static Transform,
);

struct Eyes<'a> {
    physics: &'a Physics,
    who: Entity,
    layers: u32,
    radius: f32,
}

impl Eyes<'_> {
    /// Whether it can go straight to a place, or as far as to `target`.
    fn is_clear(&self, from: Position, to: Position, target: Option<Entity>) -> bool {
        let way = to - from;
        let look = Look {
            layers: self.layers,
            only_still: true,
            ..Look::except(self.who)
        };
        let far = way.length();
        // It may already touch a wall, along which it wants to go.
        let hit = self
            .physics
            .ball_ray(from, self.radius * 0.95, way, far, &look);
        hit.is_none_or(|hit| Some(hit.entity) == target || hit.distance >= far - 1e-3)
    }
}

/// Where some have arrived: at an entity, or at a place in whole metres.
type Spot = (Option<Entity>, [i32; 3]);

fn spot_of(trip: &Trip) -> Spot {
    match trip.to {
        Destination::Entity(who) => (Some(who), [0; 3]),
        Destination::Place(place) => {
            let at = place - Position::default();
            (None, [at.x, at.y, at.z].map(|v| v.round() as i32))
        }
    }
}

/// Decides where each one flies in this tick.
pub(crate) fn think(
    mut quests: ResMut<Quests>,
    physics: Res<Physics>,
    mut flyers: Query<Flying>,
    places: Query<(&Sector, &Transform)>,
    mut left: RemovedComponents<Trip>,
    mut stopped: Query<(&mut Way, &mut Flight), Without<Trip>>,
) {
    for entity in left.read() {
        if let Ok((mut way, mut flight)) = stopped.get_mut(entity) {
            (*way, *flight) = (Way::default(), Flight::default());
        }
    }
    let seen = &*quests;
    let asks = Mutex::new(Vec::new());
    flyers.par_iter_mut().for_each(
        |(who, flyer, trip, collider, mut flight, mut way, velocity, sector, transform)| {
            let (flight, way) = (
                flight.bypass_change_detection(),
                way.bypass_change_detection(),
            );
            let at = Position::new(*sector, transform.translation);
            let old = flight.trip.replace(*trip);
            if old.map(|old| old.to) != Some(trip.to) {
                let is_near = matches!((old.map(|o| o.to), trip.to), (Some(Destination::Place(a)), Destination::Place(b))
                    if (a - b).length() < MOVED);
                if !is_near {
                    (flight.path, flight.next) = (Arc::default(), 0);
                }
                (flight.wait, flight.is_asking) = (0, false);
                way.going = Going::Looking;
                way.walk.trip = Some(*trip);
            }
            flight.wish = Vec3::ZERO;
            let Some([low, high]) = physics.bounds(who) else {
                return;
            };
            flight.radius = (high - low).max_element() * 0.5;
            let radius = flight.radius;
            let (goal, near, target) = match trip.to {
                Destination::Place(place) => (Some(place), trip.near, None),
                Destination::Entity(other) => {
                    let place = places.get(other).ok();
                    let place = place.map(|(s, t)| Position::new(*s, t.translation));
                    let around = physics.bounds(other).map_or(Vec3::ZERO, |[l, h]| h - l);
                    let touch = radius + around.max_element() * 0.5 + 0.1;
                    (place, trip.near.max(touch), Some(other))
                }
            };
            let Some(goal) = goal.filter(|p| p.local.is_finite() && at.local.is_finite()) else {
                way.going = Going::NoWay;
                return;
            };
            let eyes = Eyes {
                physics: &physics,
                who,
                layers: collider.layers.meets,
                radius,
            };
            // Those around the first ones who have arrived are there too.
            let count = seen.there.get(&spot_of(trip)).copied().unwrap_or(0) as f32;
            let near = if count > 0.0 {
                near + radius * ROOM * 2.0 * (count.cbrt() * 0.75).max(1.0)
            } else {
                near
            };
            let slack = if way.going == Going::There { radius + 0.3 } else { 0.0 };
            let rest = (goal - at).length();
            way.left = rest;
            if rest <= near + slack {
                way.going = Going::There;
                flight.goal = Some(goal);
                return;
            }
            if way.going == Going::There {
                way.going = Going::Looking;
                flight.wait = 0;
            }
            let is_moved = flight.goal.is_none_or(|old| (old - goal).length() > 0.5);
            if flight.wait == 0 || is_moved && flight.wait > LOOK {
                flight.wait = LOOK + who.index_u32() % 3;
                flight.goal = Some(goal);
                if eyes.is_clear(at, goal, target) {
                    (flight.path, flight.next) = ([goal].into(), 0);
                    (way.going, flight.is_asking) = (Going::Walking, false);
                } else if !follow(flight, &eyes, at, goal, target)
                    && !adopt(flight, &eyes, at, goal, target, seen)
                {
                    let grain = Grain::new(radius, collider.layers.meets);
                    let over = over(&eyes, at, goal, target);
                    let far: f32 = over.iter().flatten().fold((0.0, at), |(sum, from), to| {
                        (sum + (*to - from).length(), *to)
                    }).0;
                    let is_short = over.is_some() && far < rest * LONG + 10.0;
                    if let Some(over) = over {
                        (flight.path, flight.next) = (over.into(), 0);
                    }
                    if !is_short && !flight.is_asking {
                        let mut asks = asks.lock().unwrap_or_else(PoisonError::into_inner);
                        asks.push((who, at, goal, grain));
                    }
                    flight.is_asking = !is_short;
                }
                if !flight.path.is_empty() {
                    way.going = Going::Walking;
                }
            } else {
                flight.wait -= 1;
            }
            flight.wish = steer(flight, flyer, at, velocity.linear, trip.speed, near);
            if let Some(corner) = flight.path.get(flight.next) {
                let rest = flight.path[flight.next..].windows(2);
                let rest: f32 = rest.map(|two| (two[1] - two[0]).length()).sum();
                way.left = (*corner - at).length() + rest;
            }
        },
    );
    let mut asks = asks.into_inner().unwrap_or_else(PoisonError::into_inner);
    // Threads have asked in any order.
    asks.sort_unstable_by_key(|(who, ..)| who.index_u32());
    for (who, start, goal, grain) in asks {
        quests.waiting.retain(|asked| asked.who != who);
        let first = grain.for_way((goal - start).length(), CELLS);
        quests.waiting.push_back(Asked {
            who,
            quest: Quest::new(start, goal, first),
            grain,
        });
    }
}

/// Goes on along the way that it has, with the furthest corner that it sees. False if there is
/// no use in it any more.
fn follow(
    flight: &mut Flight,
    eyes: &Eyes<'_>,
    at: Position,
    goal: Position,
    target: Option<Entity>,
) -> bool {
    let Some(last) = flight.path.last().copied() else {
        return false;
    };
    let left = flight.path.len() - flight.next;
    if (last - goal).length() > 0.5 {
        // The goal has moved, and is seen from the end of the way, or not.
        if (last - goal).length() > MOVED * 4.0 || !eyes.is_clear(last, goal, target) {
            return false;
        }
        let mut path = flight.path.to_vec();
        if left > 1 && path.len() > 1 {
            path.pop();
        }
        path.push(goal);
        flight.path = path.into();
    }
    for ahead in (0..left.min(4)).rev() {
        if eyes.is_clear(at, flight.path[flight.next + ahead], None) {
            flight.next += ahead;
            return true;
        }
    }
    false
}

/// The way over what is between it and its goal: up, across and down again. In the open, that is
/// nearly always there, and costs a few looks and no search.
fn over(
    eyes: &Eyes<'_>,
    at: Position,
    goal: Position,
    target: Option<Entity>,
) -> Option<Vec<Position>> {
    let way = goal - at;
    if way.with_y(0.0).length() < eyes.radius * 4.0 {
        return None;
    }
    let mut last = 0.0;
    for more in HIGHER {
        let up = way.y.max(0.0) + more;
        let (over_it, over_goal) = (at + Vec3::Y * up, goal + Vec3::Y * (up - way.y));
        // Something is above it, and there is no use in trying higher.
        if !eyes.is_clear(at + Vec3::Y * last, over_it, None)
            || !eyes.is_clear(over_goal, goal, target)
        {
            return None;
        }
        last = up;
        if !eyes.is_clear(over_it, over_goal, None) {
            continue;
        }
        // It rises and sinks on the way, as far as there is room.
        let along = over_goal - over_it;
        let (mut from, mut back) = (0.0, 0.0);
        let mut part = 0.25;
        for _ in 0..5 {
            if eyes.is_clear(at, over_it + along * (from + part), None) {
                from += part;
            }
            if eyes.is_clear(over_goal + along * -(back + part), goal, target) {
                back += part;
            }
            part *= 0.5;
        }
        return Some(vec![
            over_it + along * from,
            over_goal + along * -back,
            goal,
        ]);
    }
    None
}

/// Takes the way of somebody else who went to the same place, from where it sees it.
fn adopt(
    flight: &mut Flight,
    eyes: &Eyes<'_>,
    at: Position,
    goal: Position,
    target: Option<Entity>,
    quests: &Quests,
) -> bool {
    let grain = Grain::new(eyes.radius, eyes.layers);
    let mut tries = TRIES;
    for known in quests.known.iter().rev() {
        let Some(end) = known.path.last() else {
            continue;
        };
        if known.grain != grain || (*end - goal).length() > MOVED {
            continue;
        }
        for i in (0..known.path.len()).rev() {
            if tries == 0 {
                return false;
            }
            tries -= 1;
            if eyes.is_clear(at, known.path[i], target) {
                (flight.path, flight.next) = (Arc::clone(&known.path), i);
                flight.is_asking = false;
                return true;
            }
        }
    }
    false
}

/// How fast it wants to go, and where to.
fn steer(
    flight: &mut Flight,
    flyer: &Flyer,
    at: Position,
    now: Vec3,
    speed: f32,
    near: f32,
) -> Vec3 {
    let Some(mut corner) = flight.path.get(flight.next).copied() else {
        return Vec3::ZERO;
    };
    let mut way = corner - at;
    let round = (flight.radius * 0.6).max(now.length() * 0.03);
    if flight.next + 1 < flight.path.len() && way.length() < round {
        flight.next += 1;
        corner = flight.path[flight.next];
        way = corner - at;
        // It may be able to go straight from here.
        flight.wait = 0;
    }
    let far = way.length();
    let ahead = way / far.max(1e-4);
    // It must be slow enough at the corner to get around it.
    let slow = match flight.path.get(flight.next + 1) {
        Some(after) => {
            let turn = (*after - corner).normalize_or_zero().dot(ahead);
            speed * turn.clamp(0.25, 1.0)
        }
        None => 0.0,
    };
    let left = if slow > 0.0 {
        far
    } else {
        (far - near * 0.5).max(0.0)
    };
    let most = (slow * slow + 1.6 * flyer.quick * left).sqrt();
    ahead * speed.min(most.max(0.2))
}

/// Goes on with the searches.
pub(crate) fn search(
    mut quests: ResMut<Quests>,
    mut air: ResMut<Air>,
    physics: Res<Physics>,
    mut flyers: Query<(&Collider, &mut Flight, &mut Way, &Sector, &Transform)>,
) {
    let quests = &mut *quests;
    quests.waiting.retain(|asked| {
        let flyer = flyers.get(asked.who);
        flyer.is_ok_and(|(_, flight, ..)| flight.is_asking)
    });
    if quests.waiting.is_empty() {
        return;
    }
    let pool = ComputeTaskPool::get_or_init(TaskPool::default);
    let count = quests.waiting.len().min(QUESTS);
    let known = &*air;
    let world = &*physics;
    let found = pool.scope(|scope| {
        for asked in quests.waiting.range_mut(..count) {
            scope.spawn(async move { asked.quest.work(world, known, BUDGET) });
        }
    });
    for i in (0..count).rev() {
        let new = std::mem::take(&mut quests.waiting[i].quest.new);
        air.keep(new);
        let Some(found) = &found[i] else { continue };
        let Some(mut asked) = quests.waiting.remove(i) else {
            continue;
        };
        let Ok((collider, mut flight, mut way, sector, transform)) = flyers.get_mut(asked.who)
        else {
            continue;
        };
        let eyes = Eyes {
            physics: world,
            who: asked.who,
            layers: collider.layers.meets,
            radius: flight.radius,
        };
        let at = Position::new(*sector, transform.translation);
        let path = match found {
            Found::Way(way) => shorten(&eyes, at, way),
            Found::No => None,
        };
        if let Some(path) = path {
            let path: Arc<[Position]> = path.into();
            quests.known.push_back(Known {
                grain: asked.grain,
                path: Arc::clone(&path),
            });
            if quests.known.len() > KNOWN {
                quests.known.pop_front();
            }
            (flight.path, flight.next, flight.is_asking) = (path, 0, false);
            flight.wait = LOOK;
            way.going = Going::Walking;
        } else if asked.quest.grain().coarse > 0 {
            // Smaller cells find narrower gaps.
            let (_, goal) = asked.quest.ends();
            let grain = asked.quest.grain().finer();
            asked.quest = Quest::new(at, goal, grain);
            quests.waiting.push_front(asked);
        } else {
            flight.is_asking = false;
            flight.wait = AGAIN;
            if flight.path.is_empty() {
                way.going = Going::NoWay;
            }
        }
    }
}

/// Leaves out the corners that a way does not need. Nothing if something is in the way after all.
fn shorten(eyes: &Eyes<'_>, from: Position, way: &[Position]) -> Option<Vec<Position>> {
    let mut path = Vec::new();
    let (mut at, mut next) = (from, 0);
    while next < way.len() {
        // Twice as far each time, and then back to where it was still free.
        let is_clear = |i: usize| eyes.is_clear(at, way[i], None);
        if !is_clear(next) {
            // The first cell can be behind an edge, but the one after it is not.
            if next == 0 && way.len() > 1 && is_clear(1) {
                next = 1;
            } else {
                return None;
            }
        }
        let (mut good, mut step) = (next, 1);
        while good + step < way.len() && is_clear(good + step) {
            good += step;
            step *= 2;
        }
        while step > 0 {
            if good + step < way.len() && is_clear(good + step) {
                good += step;
            }
            step /= 2;
        }
        at = way[good];
        path.push(at);
        next = good + 1;
    }
    Some(path)
}

struct Other {
    who: Entity,
    at: Vec3,
    radius: f32,
    /// How far it reaches up and down as a post, for those who walk.
    high: f32,
    speed: Vec3,
}

/// The side of a cube in which others are looked up, in metres.
const CUBE: f32 = 3.0;

fn cube(at: Vec3) -> [i32; 3] {
    [at.x, at.y, at.z].map(|v| (v / CUBE).floor() as i32)
}

type Moving = (
    Entity,
    &'static Flyer,
    &'static Flight,
    &'static Way,
    &'static mut Velocity,
    &'static Sector,
    &'static Transform,
);

/// Everybody who flies, by their place.
#[derive(Default)]
pub(crate) struct Flock {
    others: Vec<Other>,
    cubes: HashMap<[i32; 3], Vec<u32>>,
}

/// Gives all of them their speed, and keeps them apart.
pub(crate) fn fly(
    mut quests: ResMut<Quests>,
    mut flyers: Query<Moving>,
    walkers: Query<(Entity, &Sector, &Transform), With<Character>>,
    (physics, time): (Res<Physics>, Res<TickTime>),
    mut flock: Local<Flock>,
) {
    quests.there.clear();
    flock.others.clear();
    let Some(base) = (flyers.iter().next()).map(|(.., s, t)| Position::new(*s, t.translation))
    else {
        return;
    };
    if flock.cubes.len() > 8192 {
        flock.cubes.clear();
    }
    flock.cubes.values_mut().for_each(Vec::clear);
    for (who, _, flight, way, velocity, sector, transform) in &flyers {
        let at = Position::new(*sector, transform.translation) - base;
        if way.going == Going::There
            && let Some(trip) = &flight.trip
        {
            *quests.there.entry(spot_of(trip)).or_default() += 1;
        }
        let Flock { others, cubes } = &mut *flock;
        cubes.entry(cube(at)).or_default().push(others.len() as u32);
        others.push(Other {
            who,
            at,
            radius: flight.radius.max(0.05),
            high: 0.0,
            speed: velocity.linear,
        });
    }
    // Those who walk do not look up, so whoever flies goes around them.
    for (who, sector, transform) in &walkers {
        let Some([low, high]) = physics.bounds(who) else {
            continue;
        };
        let half = (high - low) * 0.5;
        let radius = half.x.max(half.z);
        let at = Position::new(*sector, transform.translation) - base;
        let Flock { others, cubes } = &mut *flock;
        cubes.entry(cube(at)).or_default().push(others.len() as u32);
        others.push(Other {
            who,
            at,
            radius,
            high: (half.y - radius).max(0.0),
            speed: Vec3::ZERO,
        });
    }
    let delta = time.delta.as_secs_f32();
    let flock = &*flock;
    flyers
        .par_iter_mut()
        .for_each(|(who, flyer, flight, _, mut velocity, sector, transform)| {
            let at = Position::new(*sector, transform.translation) - base;
            let wish = flight.wish;
            let wish = wish + apart(flock, who, at, flight.radius, wish);
            let most = flyer.quick * delta;
            let mut new = *velocity;
            new.linear += (wish - new.linear).clamp_length_max(most);
            let level = flight.wish.with_y(0.0);
            new.angular = Vec3::ZERO;
            if flyer.turns > 0.0 && level.length() > 0.3 {
                let ahead = (transform.rotation * Vec3::NEG_Z).with_y(0.0);
                let turn = ahead.cross(level).y.atan2(ahead.dot(level));
                let most = flyer.turns.to_radians();
                new.angular.y = (turn * 6.0).clamp(-most, most);
            }
            velocity.set_if_neq(new);
        });
}

/// The speed with which somebody gets out of the way of others.
fn apart(flock: &Flock, who: Entity, at: Vec3, radius: f32, wish: Vec3) -> Vec3 {
    let [x, y, z] = cube(at);
    let mut push = Vec3::ZERO;
    let mut count = 0;
    for i in 0..27 {
        let next = [x + i % 3 - 1, y + i / 3 % 3 - 1, z + i / 9 - 1];
        for other in flock.cubes.get(&next).into_iter().flatten() {
            let other = &flock.others[*other as usize];
            let mut way = at - other.at;
            way.y -= way.y.clamp(-other.high, other.high);
            let room = radius + other.radius;
            // Whoever comes towards it is met earlier.
            let closing = -(wish - other.speed).dot(way.normalize_or_zero());
            let room = room * ROOM + closing.clamp(0.0, 8.0) * 0.15;
            let far = way.length();
            if other.who == who || far >= room {
                continue;
            }
            // Two at the same place go different ways.
            let index = who.index_u32().wrapping_mul(0x9E37_79B1);
            let any = Quat::from_rotation_y((index >> 8) as f32) * Vec3::new(1.0, 0.3, 0.0);
            let out = if far > 1e-3 { way / far } else { any };
            // And a little to the right, or two who meet head-on would stop.
            let aside = wish.normalize_or_zero().cross(Vec3::Y) * 0.4;
            push += (out + aside) * (1.0 - far / room) * 4.0;
            count += 1;
            if count >= NEAR {
                return push;
            }
        }
    }
    push
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NavigationGem;
    use ae_gem_physics::PhysicsGem;

    fn app() -> App {
        let mut app = App::new();
        app.add_gem(PhysicsGem).add_gem(NavigationGem);
        app.set_tick_rate(TickRate::new(60).unwrap());
        app
    }

    fn block(app: &mut App, size: [f32; 3], place: [f32; 3]) -> Entity {
        let form = Collider::new(Shape::Box(size.into()));
        let world = app.world_mut();
        world.spawn((form, Transform::at(place.into()))).id()
    }

    fn at(x: f32, y: f32, z: f32) -> Position {
        Position::default() + Vec3::new(x, y, z)
    }

    fn drone(app: &mut App, from: [f32; 3], trip: Trip) -> Entity {
        let place = Transform::at(from.into());
        app.world_mut().spawn((Flyer::default(), trip, place)).id()
    }

    fn place(app: &App, who: Entity) -> Vec3 {
        app.world().get::<Transform>(who).unwrap().translation
    }

    fn going(app: &App, who: Entity) -> Going {
        app.world().get::<Way>(who).unwrap().going()
    }

    fn arrive(app: &mut App, all: &[Entity], most: u32) -> u32 {
        for tick in 0..most {
            if all.iter().all(|e| going(app, *e) == Going::There) {
                return tick;
            }
            app.run_ticks(1).unwrap();
        }
        let left = all.iter().filter(|e| going(app, **e) != Going::There);
        let left: Vec<_> = left.map(|e| (going(app, *e), place(app, *e))).collect();
        panic!(
            "{} are not there: {:?}",
            left.len(),
            &left[..left.len().min(5)]
        );
    }

    /// A house of 12 m with one window high up at its far side.
    fn house(app: &mut App) {
        block(app, [100.0, 1.0, 100.0], [0.0, -0.5, 0.0]);
        block(app, [12.0, 0.5, 12.0], [0.0, 8.0, 0.0]);
        for x in [-6.0, 6.0] {
            block(app, [0.5, 8.0, 12.0], [x, 4.0, 0.0]);
        }
        block(app, [12.0, 8.0, 0.5], [0.0, 4.0, 6.0]);
        // Around the window, from x 1 to 3 and y 4 to 6.
        block(app, [7.0, 8.0, 0.5], [-2.5, 4.0, -6.0]);
        block(app, [3.0, 8.0, 0.5], [4.5, 4.0, -6.0]);
        block(app, [2.0, 4.0, 0.5], [2.0, 2.0, -6.0]);
        block(app, [2.0, 2.0, 0.5], [2.0, 7.0, -6.0]);
    }

    #[test]
    fn it_flies_through_a_window() {
        let mut app = app();
        house(&mut app);
        let one = drone(
            &mut app,
            [0.0, 1.0, 20.0],
            Trip::to(at(-3.0, 1.0, 0.0), 6.0),
        );
        let ticks = arrive(&mut app, &[one], 60 * 25);
        assert!((place(&app, one) - Vec3::new(-3.0, 1.0, 0.0)).length() < 0.5);
        // Over the roof it is about 45 m.
        assert!(ticks < 60 * 16, "{ticks}");
        // Out again to somebody who moves.
        let cat = app
            .world_mut()
            .spawn(Transform::at(Vec3::new(0.0, 1.0, 20.0)))
            .id();
        app.world_mut()
            .entity_mut(one)
            .insert(Trip::after(cat, 6.0));
        for _ in 0..60 * 14 {
            let mut cat = app.world_mut().get_mut::<Transform>(cat).unwrap();
            cat.translation.x = (cat.translation.x + 0.03).min(15.0);
            app.run_ticks(1).unwrap();
        }
        assert_eq!(going(&app, one), Going::There);
        assert!((place(&app, one) - Vec3::new(15.0, 1.0, 20.0)).length() < 2.0);
    }

    #[test]
    fn it_notices_when_the_way_is_closed_and_opened() {
        let mut app = app();
        house(&mut app);
        let shutter = block(&mut app, [2.4, 2.4, 0.4], [2.0, 5.0, -6.5]);
        let one = drone(
            &mut app,
            [0.0, 1.0, -20.0],
            Trip::to(at(-3.0, 1.0, 0.0), 6.0),
        );
        let mut ticks = 0;
        while going(&app, one) != Going::NoWay {
            app.run_ticks(1).unwrap();
            ticks += 1;
            assert!(ticks < 60 * 20);
        }
        app.world_mut()
            .get_mut::<Transform>(shutter)
            .unwrap()
            .translation
            .x = 30.0;
        arrive(&mut app, &[one], 60 * 25);
    }

    #[test]
    fn a_swarm_flies_together_and_the_same_each_time() {
        let run = || {
            let mut app = app();
            house(&mut app);
            let all: Vec<Entity> = (0..60)
                .map(|i| {
                    let i = i as f32;
                    let from = [i % 8.0 * 1.2 - 4.0, 1.0 + (i / 8.0).floor(), 14.0];
                    drone(&mut app, from, Trip::to(at(0.0, 3.0, -25.0), 7.0))
                })
                .collect();
            arrive(&mut app, &all, 60 * 25);
            all.iter().map(|e| place(&app, *e)).collect::<Vec<_>>()
        };
        let first = run();
        for (i, a) in first.iter().enumerate() {
            assert!(a.is_finite() && (*a - Vec3::new(0.0, 3.0, -25.0)).length() < 6.0);
            for b in &first[..i] {
                assert!((*a - *b).length() > 0.5, "{a} {b}");
            }
        }
        assert_eq!(first, run());
    }

    #[test]
    fn it_goes_around_somebody_who_stands_in_the_way() {
        let mut app = app();
        block(&mut app, [60.0, 1.0, 60.0], [0.0, -0.5, 0.0]);
        let guard = (Character::default(), Transform::at(Vec3::Y * 0.9));
        app.world_mut().spawn(guard);
        app.run_ticks(30).unwrap();
        let one = drone(&mut app, [-8.0, 1.0, 0.0], Trip::to(at(8.0, 1.0, 0.0), 6.0));
        // Straight on, it would take 2.7 s.
        arrive(&mut app, &[one], 60 * 5);
    }

    #[test]
    fn without_a_trip_it_stays_in_the_air() {
        let mut app = app();
        let one = drone(&mut app, [0.0, 5.0, 0.0], Trip::to(at(50.0, 5.0, 0.0), 8.0));
        app.run_ticks(60).unwrap();
        app.world_mut().entity_mut(one).remove::<Trip>();
        app.run_ticks(120).unwrap();
        let before = place(&app, one);
        assert!(before.x > 3.0 && (before.y - 5.0).abs() < 0.01);
        app.run_ticks(60).unwrap();
        assert!((place(&app, one) - before).length() < 0.01);
    }
}
