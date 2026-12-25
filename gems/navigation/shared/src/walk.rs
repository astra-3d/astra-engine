//! Each walker looks a little ahead on its way, and asks for what is not known yet.

use std::sync::{Mutex, PoisonError};

use ae_gem_physics::{Character, Collider, Footing, Physics, Walk};
use astra_engine::ecs::tasks::{ComputeTaskPool, TaskPool};
use astra_engine::prelude::*;

use crate::cross::Cross;
use crate::goal::{Ask, BESIDE, Found, Goal, Spot};
use crate::tile::{LINK, NONE, Size, Tile, TileId};
use crate::{Destination, GoalKey, Going, Paths, Traveller, Trip, Walkable, Way};

/// Into how many pieces the work of a tick is divided. It is the same on every machine, so that the
/// same input gives the same result everywhere.
const SHARES: usize = 10;
/// How often a walker looks where to go, in ticks.
const LOOK: u32 = 12;
/// How often it looks again where there was no way.
pub(crate) const AGAIN: u32 = 60;
/// A place that moved less than this is still about the same, in metres.
const MOVED: f32 = 3.0;
/// Whoever has arrived goes back if they were pushed this far, in metres.
const PUSHED: f32 = 1.5;
/// From this near, in metres, it begins with a passage.
const BEGIN: f32 = 1.2;
/// How many cells ahead it looks along the arrows.
const AHEAD: usize = 32;
/// How many cells it sees straight ahead.
const SIGHT: usize = 96;
/// How many cells it looks around for a way out of an area that is closed.
const OUT: i32 = 24;
/// How many gates each core looks at in a tick. More have to wait for the next one.
const GATES: usize = 1500;
/// Goals that nobody needed for this many ticks are forgotten.
const OLD: u64 = 300;
/// With more tiles, those far from every way are forgotten.
const TILES: usize = 8192;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Walker {
    /// The trip that it is on, to notice a new one.
    pub trip: Option<Trip>,
    /// The search that it uses.
    pub key: Option<GoalKey>,
    /// Where it goes straight now.
    pub ahead: Option<Position>,
    /// Ticks until it looks again.
    pub wait: u32,
    pub radius: f32,
    pub size: Option<Size>,
    /// From its place down to its feet.
    pub leg: f32,
    /// How near it can get to the one that it goes after, or 0 for a place.
    pub touch: f32,
    /// Where the trip leads now.
    pub goal: Option<Position>,
    /// Where it stood when it had arrived.
    pub rests: Option<Position>,
    /// How much it has had enough of waiting, from 0 to 1.
    pub hurry: f32,
    /// How often it has lost its patience since it last walked freely.
    pub tries: u8,
    /// Then it tries to its left, because the right did not help.
    pub is_left: bool,
    /// The side on which it goes round others: -1 or 1.
    pub side: f32,
    /// The passage in which it is.
    pub cross: Option<Cross>,
}

impl Walker {
    /// Finds out in the next tick where to go from here.
    pub fn look_again(&mut self) {
        (self.wait, self.ahead, self.key) = (0, None, None);
        (self.hurry, self.tries) = (0.0, 0);
    }
}

/// For which size of walkers the ground has to be measured. `around` is that of the box around
/// it when it stands.
pub(crate) fn size_of(
    around: Vec3,
    character: &Character,
    collider: &Collider,
    skills: Traveller,
) -> Size {
    let radius = around.x.max(around.z) * 0.5;
    let round = |v: f32, to: f32| ((v / to).ceil() * to).clamp(0.0, 6e4) as u16;
    Size {
        radius: round(radius * 100.0 - 0.1, 2.0),
        height: round(around.y * 100.0 - 0.1, 10.0),
        step: (character.step.clamp(0.0, 100.0) * 100.0) as u16,
        slope: character.slope.clamp(0.0, 89.0) as u16,
        layers: collider.layers.meets,
        skills: skills.bits(),
        leap: skills.leap(),
    }
}

enum Need {
    Tile(TileId),
    Goal(GoalKey, Position, Ask),
}

type Walking = (
    Entity,
    &'static Trip,
    &'static mut Way,
    &'static mut Walk,
    &'static Character,
    &'static Collider,
    &'static Footing,
    Option<&'static Traveller>,
    &'static Sector,
    &'static Transform,
);

/// Lets those whose turn it is look where to go.
pub(crate) fn think(
    mut paths: ResMut<Paths>,
    physics: Res<Physics>,
    mut walkers: Query<Walking, Walkable>,
    places: Query<(&Sector, &Transform)>,
    mut left: RemovedComponents<Trip>,
    mut stopped: Query<(&mut Way, &mut Walk), Without<Trip>>,
) {
    for entity in left.read() {
        if let Ok((mut way, mut walk)) = stopped.get_mut(entity) {
            *way = Way::default();
            walk.velocity = Vec3::ZERO;
        }
    }
    let seen = &*paths;
    let needs = Mutex::new(Vec::new());
    walkers.par_iter_mut().for_each(
        |(entity, trip, mut way, mut walk, character, collider, footing, skills, sector, transform)| {
            let way = way.bypass_change_detection();
            let old = way.walk.trip.map(|old| old.to);
            let is_new = old != Some(trip.to);
            let is_moved = matches!((old, trip.to), (Some(Destination::Place(a)), Destination::Place(b))
                if (a - b).length_squared() < MOVED * MOVED);
            if is_new && is_moved && way.walk.cross.is_none() {
                // It goes on walking, and looks at once whether that is still right.
                way.walk.wait = 0;
                if way.going != Going::Walking {
                    way.going = Going::Looking;
                }
            } else if is_new {
                // Nobody lets go of a ladder because they have to go somewhere else.
                let (size, cross) = (way.walk.size, way.walk.cross);
                let (radius, leg) = (way.walk.radius, way.walk.leg);
                *way = Way::default();
                way.walk = Walker {
                    size,
                    cross,
                    radius,
                    leg,
                    ..Walker::default()
                };
            }
            way.walk.trip = Some(*trip);
            if way.walk.cross.is_some() {
                way.going = Going::Walking;
                return;
            }
            let place = Position {
                sector: *sector,
                local: transform.translation,
            };
            let is_near = way.walk.ahead.is_some_and(|ahead| {
                let reach = way.walk.size.map_or(0.25, |s| s.cell() * 0.5);
                (ahead - place).with_y(0.0).length_squared() < reach * reach
            });
            if way.walk.wait > 0 && !is_near {
                way.walk.wait -= 1;
                return;
            }
            // Not all in the same tick.
            let spread = if is_new && !is_moved { entity.index_u32() % LOOK } else { 0 };
            way.walk.wait = LOOK - spread;
            let Some([low, high]) = physics.bounds(entity) else {
                way.walk.wait = 0;
                return;
            };
            // It finds the same ways while it crouches.
            let around = high - low + Vec3::Y * footing.low();
            way.walk.radius = around.x.max(around.z) * 0.5;
            way.walk.leg = (place - low).y;
            let skills = skills.copied().unwrap_or_default();
            let size = size_of(around, character, collider, skills);
            way.walk.size = Some(size);
            way.walk.touch = 0.0;
            let goal = match trip.to {
                Destination::Place(place) => Some(place),
                Destination::Entity(entity) => places.get(entity).ok().map(|(sector, at)| {
                    let local = at.translation;
                    let place = Position {
                        sector: *sector,
                        local,
                    };
                    // What can be hit has feet, and its middle is above them.
                    let bounds = physics.bounds(entity);
                    let around = bounds.map_or(Vec3::ZERO, |[low, high]| high - low);
                    // Two that touch cannot get nearer, however wide they are.
                    way.walk.touch = way.walk.radius + around.x.max(around.z) * 0.5 + TOUCH;
                    let low = bounds.map_or(0.0, |[low, _]| (low - place).y);
                    place + Vec3::Y * low
                }),
            };
            way.walk.goal = goal;
            let finite = |p: &Position| p.local.is_finite();
            let Some(goal) = goal.filter(finite).filter(|_| finite(&place)) else {
                stop(way, &mut walk, Going::NoWay);
                return;
            };
            let feet = place + Vec3::Y * -way.walk.leg;
            if way.going == Going::There {
                // At a full place it stays in the crowd around it, unless somebody pushes it away.
                let stays = matches!(trip.to, Destination::Place(_));
                let is_pushed = |rests: Position| (place - rests).length() > PUSHED;
                let stays = stays && !way.walk.rests.is_none_or(is_pushed);
                if stays || is_there(trip, way, goal, feet) {
                    return;
                }
            }
            let mut ask = |need| {
                let mut needs = needs.lock().unwrap_or_else(PoisonError::into_inner);
                needs.push((entity.index_u32(), need));
            };
            look(seen, size, way, &mut walk, feet, goal, &mut ask);
        },
    );
    let paths = &mut *paths;
    let tick = paths.tick;
    let mut needs = needs.into_inner().unwrap_or_else(PoisonError::into_inner);
    // Threads have written it in any order. What one walker needs stays in its own order.
    needs.sort_by_key(|(who, _)| *who);
    for (_, need) in needs {
        match need {
            Need::Tile(tile) => paths.want(tile),
            Need::Goal(key, place, ask) => {
                let goal = paths.goals.entry(key);
                let goal = goal.or_insert_with(|| Goal::new(place, key.size, tick));
                let is_same = |a: &Ask| a.tile == ask.tile && a.piece == ask.piece;
                if !goal.asks.iter().any(is_same) {
                    goal.asks.push(ask);
                }
            }
        }
    }
}

/// Those who are this near to each other, in metres, count as touching.
const TOUCH: f32 = 0.1;

pub(crate) fn is_there(trip: &Trip, way: &Way, goal: Position, feet: Position) -> bool {
    let rest = goal - feet;
    let is_level = rest.y.abs() < 1.5;
    // Whoever has arrived does not go back for a few centimetres.
    let slack = if way.going == Going::There { 0.3 } else { 0.0 };
    is_level && rest.with_y(0.0).length() <= trip.near.max(way.walk.touch) + slack
}

pub(crate) fn stop(way: &mut Way, walk: &mut Walk, going: Going) {
    way.going = going;
    way.walk.ahead = None;
    if walk.velocity != Vec3::ZERO {
        walk.velocity = Vec3::ZERO;
    }
}

/// The search for a goal. A place that stays has one of its own, as the next cell can be behind a
/// wall. For somebody who moves, it is enough to know about where they are, from far away.
fn key_of(trip: &Trip, size: Size, goal: Position, far: f32, before: Option<GoalKey>) -> GoalKey {
    let (tile, [x, z]) = size.at(goal);
    let side = i64::from(crate::tile::SIDE as i32);
    let key = |who, coarse: u8| {
        let along = |tile: i32, cell: i32| (i64::from(tile) * side + i64::from(cell)) >> coarse;
        let height = (goal.local.y / 2.5).floor() as i64;
        GoalKey {
            who,
            size,
            coarse,
            at: [along(tile.x, x), height, along(tile.z, z)],
        }
    };
    let Destination::Entity(who) = trip.to else {
        return key(None, 0);
    };
    let cells = (far / 8.0 / size.cell()).max(1.0);
    let coarse = (cells.log2() as u8).min(4);
    // Never from a finer one to a coarser one as long as nobody moved, or it could go back and
    // forth between the two.
    let kept = before.filter(|b| b.coarse < coarse && key(Some(who), b.coarse) == *b);
    kept.unwrap_or_else(|| key(Some(who), coarse))
}

/// Finds the furthest place on its way to which it can go straight.
fn look(
    paths: &Paths,
    size: Size,
    way: &mut Way,
    walk: &mut Walk,
    feet: Position,
    goal: Position,
    ask: &mut impl FnMut(Need),
) {
    let Some(trip) = way.walk.trip else { return };
    let tiles = &paths.tiles;
    let spot = match tiles.find(size, feet, 3, 1.0) {
        Found::Spot(spot) => spot,
        Found::Missing(tile) => {
            ask(Need::Tile(tile));
            way.walk.wait = 0;
            return;
        }
        Found::Nothing => {
            // It falls, or stands where nobody can. It keeps on as before.
            if paths.zones().any(|z| !z.cost.is_finite() && z.holds(feet))
                && let Found::Spot(spot) = tiles.find(size, feet, OUT, 1.0)
            {
                // It has to leave a place that is closed.
                way.going = Going::Walking;
                way.walk.ahead = tiles.place(spot);
            }
            return;
        }
    };
    let Some(piece) = tiles.piece(spot) else {
        return;
    };
    let rest = goal - feet;
    way.left = rest.length();
    if tiles.is_clear(spot, goal, SIGHT) {
        way.going = Going::Walking;
        way.walk.ahead = Some(goal);
        way.walk.key = None;
        return;
    }
    let question = |spot: Spot, piece, place| Ask {
        tile: spot.tile,
        piece,
        place,
    };
    let key = key_of(&trip, size, goal, rest.length(), way.walk.key);
    if way.walk.key != Some(key) {
        let found = paths.goals.get(&key);
        let found = found.and_then(|g| g.answer(spot.tile, piece, paths.tick));
        if found.is_some() || way.walk.key.is_none() {
            way.walk.key = Some(key);
        }
        if found.is_none() {
            ask(Need::Goal(key, goal, question(spot, piece, feet)));
        }
    }
    // As long as the new search takes, the one before still shows about the right way.
    let Some(using) = way.walk.key else { return };
    let search = paths.goals.get(&using);
    let answer = search.and_then(|g| g.answer(spot.tile, piece, paths.tick));
    let (Some(search), Some(answer)) = (search, answer) else {
        way.walk.key = None;
        ask(Need::Goal(key, goal, question(spot, piece, feet)));
        way.walk.wait = 1;
        return;
    };
    let Some(field) = answer else {
        stop(way, walk, Going::NoWay);
        way.walk.wait = AGAIN;
        return;
    };
    way.left = field.far[usize::from(spot.floor)];
    let mut points = [spot; AHEAD];
    let mut count = 0;
    let mut passage = None;
    let (mut at, mut field, mut piece) = (spot, field, piece);
    while count < AHEAD {
        let arrow = field.ways[usize::from(at.floor)];
        if arrow == NONE {
            break;
        }
        if arrow >= LINK {
            let tile = tiles.get(at.tile);
            let start = tile.and_then(|t| t.starts().nth(usize::from(arrow - LINK)));
            passage = start.map(|(_, _, link)| (*link, at));
            break;
        }
        let next = match tiles.next(at, usize::from(arrow)) {
            Ok(next) => next,
            Err(Some(missing)) => {
                ask(Need::Tile(missing));
                break;
            }
            Err(None) => break,
        };
        if next.tile != at.tile || tiles.piece(next) != Some(piece) {
            let Some(there) = tiles.piece(next) else {
                break;
            };
            match search.answer(next.tile, there, paths.tick) {
                Some(Some(more)) => (field, piece) = (more, there),
                Some(None) => break,
                None => {
                    let place = tiles.place(next).unwrap_or(feet);
                    ask(Need::Goal(
                        using,
                        search.wanted,
                        question(next, there, place),
                    ));
                    points[count] = next;
                    count += 1;
                    break;
                }
            }
        }
        points[count] = next;
        count += 1;
        at = next;
    }
    way.going = Going::Walking;
    if let Some((link, start)) = passage {
        let near = BEGIN.max(size.cell() * 1.5);
        let place = tiles.place(start);
        let is_near = place.is_some_and(|place| {
            (place - feet).with_y(0.0).length() < near && tiles.is_clear(spot, place, SIGHT)
        });
        if count == 0 || is_near {
            way.walk.cross = Some(Cross::new(link));
            return;
        }
    }
    if count == 0 {
        // It is where the search ends, which is as near as one gets.
        way.walk.ahead = Some(goal);
        way.walk.key = None;
        if rest.with_y(0.0).length() < BESIDE.max(size.cell() * 3.0) {
            way.walk.rests = Some(feet + Vec3::Y * way.walk.leg);
            stop(way, walk, Going::There);
        }
        return;
    }
    let mut i = count - 1;
    while i > 0 {
        let place = tiles.place(points[i]);
        if place.is_some_and(|p| tiles.is_clear(spot, p, SIGHT)) {
            break;
        }
        i = i * 2 / 3;
    }
    way.walk.ahead = tiles.place(points[i]);
}

/// Does the work that walkers asked for: goes on with searches, and measures the ground.
pub(crate) fn search(mut paths: ResMut<Paths>, physics: Res<Physics>) {
    let paths = &mut *paths;
    let pool = ComputeTaskPool::get_or_init(TaskPool::default);
    let tick = paths.tick;
    let mut busy: Vec<(&GoalKey, &mut Goal)> = (paths.goals.iter_mut())
        .filter(|(_, goal)| !goal.asks.is_empty())
        .collect();
    busy.sort_unstable_by_key(|(key, _)| **key);
    let mut missing = Vec::new();
    if !busy.is_empty() {
        let tiles = &paths.tiles;
        let each = busy.len().div_ceil(SHARES);
        let found = pool.scope(|scope| {
            for some in busy.chunks_mut(each) {
                scope.spawn(async move {
                    let (mut missing, mut budget) = (Vec::new(), GATES);
                    for (_, goal) in some {
                        goal.work(tiles, &mut budget, &mut missing);
                    }
                    missing
                });
            }
        });
        missing.extend(found.into_iter().flatten());
    }
    let asked = paths
        .asked
        .get_mut()
        .unwrap_or_else(PoisonError::into_inner);
    // Scripts ask from several threads.
    asked.sort_unstable();
    missing.append(asked);
    for tile in missing {
        paths.want(tile);
    }
    if !paths.wanted.is_empty() {
        let count = paths.wanted.len().min(SHARES);
        let some: Vec<TileId> = paths.wanted.drain(..count).collect();
        let (physics, seen) = (&*physics, &*paths);
        let made = pool.scope(|scope| {
            for tile in some {
                scope.spawn(async move { (tile, Tile::make(physics, seen, tile)) });
            }
        });
        for (tile, made) in made {
            paths.keep(tile, made);
        }
    }
    if tick.is_multiple_of(64) {
        let goals = &mut paths.goals;
        goals.retain(|_, goal| {
            let used = goal.used.load(std::sync::atomic::Ordering::Relaxed);
            !goal.asks.is_empty() || used + OLD > tick
        });
        if paths.tiles.0.len() > TILES {
            let goals = &paths.goals;
            let tiles = &mut paths.tiles.0;
            tiles.retain(|id, _| goals.values().any(|goal| goal.knows(*id)));
        }
    }
}
