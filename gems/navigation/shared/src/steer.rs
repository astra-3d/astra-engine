//! Lets walkers go round each other.

use std::collections::HashMap;

use ae_gem_physics::{Character, Footing, Walk};
use astra_engine::prelude::*;

use crate::walk::{is_there, stop};
use crate::{Destination, Going, Trip, Way};

/// How far ahead walkers think of others, in seconds.
const SOON: f32 = 1.2;
/// The most others that one looks at.
const NEAR: usize = 10;
/// The side of a square in which others are looked up, in metres.
const SQUARE: f32 = 2.0;
/// Which ways it tries, in degrees from where it wants to go.
const ASIDE: [f32; 4] = [25.0, 50.0, 80.0, 120.0];
/// How long it waits until it has had enough, in seconds.
const PATIENCE: f32 = 1.5;
/// Then it first keeps this far to its right, in degrees. As all do, they get past each other.
const RIGHT: f32 = -40.0;
/// How often it tries to get past those who have arrived, until it stays with them.
const TRIES: u8 = 3;
/// How much of a new direction it takes on in a tick.
const TURN: f32 = 0.3;

struct Other {
    entity: Entity,
    /// Seen from the middle of the sector of the first one.
    at: Vec3,
    speed: Vec3,
    radius: f32,
    /// Where it has arrived.
    there: Option<Vec3>,
    /// The next one in the same square, or itself.
    next: u32,
}

/// Everybody who walks, found by their place.
#[derive(Default)]
pub(crate) struct Crowd {
    /// How many have arrived, by where that is, in whole metres.
    arrived: HashMap<[i32; 3], u32>,
    others: Vec<Other>,
    first: Vec<u32>,
}

impl Crowd {
    fn square(&self, x: i32, z: i32) -> usize {
        let mixed = (x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77);
        (mixed ^ (mixed >> 15)) as usize & (self.first.len() - 1)
    }

    fn sort(&mut self) {
        let count = (self.others.len() * 2).next_power_of_two().max(16);
        self.first.clear();
        self.first.resize(count, u32::MAX);
        for i in 0..self.others.len() {
            let [x, z] = square_of(self.others[i].at);
            let square = self.square(x, z);
            self.others[i].next = self.first[square];
            self.first[square] = i as u32;
        }
    }

    /// The nearest ones around a place.
    fn near(&self, own: Entity, at: Vec3, found: &mut [(f32, u32); NEAR]) -> usize {
        let [x, z] = square_of(at);
        let mut count = 0;
        let mut looked = [usize::MAX; 9];
        for i in 0..9 {
            let square = self.square(x + i % 3 - 1, z + i / 3 - 1);
            // Two squares can share a place in the list.
            if looked.contains(&square) {
                continue;
            }
            looked[i as usize] = square;
            let mut next = self.first[square];
            while next != u32::MAX {
                let other = &self.others[next as usize];
                let index = next;
                next = other.next;
                let way = other.at - at;
                let far = way.with_y(0.0).length_squared();
                if other.entity == own || far > 9.0 || way.y.abs() > 1.5 {
                    continue;
                }
                // The furthest one makes room.
                let mut at = count.min(NEAR);
                while at > 0 && found[at - 1].0 > far {
                    if at < NEAR {
                        found[at] = found[at - 1];
                    }
                    at -= 1;
                }
                if at < NEAR {
                    found[at] = (far, index);
                    count = (count + 1).min(NEAR);
                }
            }
        }
        count
    }
}

fn metres(at: Vec3) -> [i32; 3] {
    at.round().as_ivec3().to_array()
}

fn square_of(at: Vec3) -> [i32; 2] {
    [at.x, at.z].map(|v| (v / SQUARE).floor() as i32)
}

/// How bad it is to go at a speed, because of one other: from 0 to 1.
fn danger(way: Vec3, speed: Vec3, reach: f32) -> f32 {
    let b = way.dot(speed);
    let a = speed.length_squared();
    if b <= 0.0 || a < 1e-4 {
        return 0.0;
    }
    let c = way.length_squared() - reach * reach;
    if c <= 0.0 {
        // They touch. Only going further into the other one is bad.
        return b / (a.sqrt() * way.length().max(1e-3));
    }
    let root = b * b - a * c;
    if root <= 0.0 {
        return 0.0;
    }
    let time = (b - root.sqrt()) / a;
    (1.0 - time / SOON).max(0.0)
}

type All = (
    Entity,
    &'static Footing,
    &'static Sector,
    &'static Transform,
    Option<&'static Way>,
);
type Walking = (
    Entity,
    &'static Trip,
    &'static mut Way,
    &'static mut Walk,
    &'static Footing,
    &'static Sector,
    &'static Transform,
);

type Walks = With<Character>;

pub(crate) fn steer(
    mut characters: ParamSet<(Query<All, Walks>, Query<Walking, Walks>)>,
    mut crowd: Local<Crowd>,
    time: Res<TickTime>,
) {
    let delta = time.delta.as_secs_f32();
    if characters.p1().is_empty() || delta <= 0.0 {
        return;
    }
    let all = characters.p0();
    let base = all.iter().next().map_or(Sector::ORIGIN, |(_, _, s, ..)| *s);
    let base = Position::new(base, Vec3::ZERO);
    crowd.others.clear();
    let others = all.iter().map(|(entity, footing, sector, transform, way)| {
        let there = way.filter(|w| w.going == Going::There);
        let radius = way.map_or(0.0, |w| w.walk.radius);
        Other {
            entity,
            at: sector.way_from(base.sector) + transform.translation,
            speed: footing.speed().with_y(0.0),
            radius: if radius > 0.0 { radius } else { 0.4 },
            there: there.and_then(|w| w.walk.goal).map(|g| g - base),
            next: u32::MAX,
        }
    });
    crowd.others.extend(others);
    let Crowd {
        arrived, others, ..
    } = &mut *crowd;
    arrived.clear();
    for goal in others.iter().filter_map(|other| other.there) {
        *arrived.entry(metres(goal)).or_default() += 1;
    }
    crowd.sort();
    let crowd = &*crowd;
    let step = |(entity, trip, mut way, mut walk, footing, sector, transform): <Walking as astra_engine::ecs::query::QueryData>::Item<'_, '_>| {
        let way = way.bypass_change_detection();
        if way.going != Going::Walking || way.walk.cross.is_some() {
            return;
        }
        let (Some(ahead), Some(goal)) = (way.walk.ahead, way.walk.goal) else {
            return;
        };
        let place = Position {
            sector: *sector,
            local: transform.translation,
        };
        if is_there(trip, way, goal, place + Vec3::Y * -way.walk.leg) {
            way.walk.rests = Some(place);
            return stop(way, &mut walk, Going::There);
        }
        let rest = (ahead - place).with_y(0.0);
        let far = rest.length();
        let speed = trip.speed.max(0.0).min(far / delta);
        let mut wish = rest.normalize_or_zero() * speed;
        // Two crowds that both wait for the other one would do so forever.
        let is_held = footing.speed().dot(wish) < 0.3 * speed * speed;
        let more = if is_held { delta } else { -delta * 2.0 };
        way.walk.hurry = (way.walk.hurry + more / PATIENCE).max(0.0);
        if way.walk.hurry > 1.0 {
            // That did not help. It goes straight on for a while, and then tries the other side,
            // which could be the one without a wall.
            way.walk.hurry = 0.0;
            way.walk.is_left = !way.walk.is_left;
            way.walk.tries = way.walk.tries.saturating_add(1);
        } else if way.walk.hurry == 0.0 {
            way.walk.tries = 0;
        }
        let hurry = way.walk.hurry;
        if hurry > 0.6 {
            let turn = if way.walk.is_left { -RIGHT } else { RIGHT };
            wish = Quat::from_rotation_y(turn.to_radians()) * wish;
        }

        let at = place - base;
        let radius = way.walk.radius;
        let mut near = [(0.0, 0); NEAR];
        let count = crowd.near(entity, at, &mut near);
        let near = &near[..count];
        // Those who already are where it goes. One joins them, and does not go round them.
        let to = goal - base;
        let is_same = |other: &Other| other.there.is_some_and(|g| g.distance_squared(to) < 0.25);
        if let Destination::Place(_) = trip.to {
            // Not everybody has room in the same place.
            let is_full = near.iter().any(|(far, i)| {
                let other = &crowd.others[*i as usize];
                let touch = radius + other.radius + 0.15;
                *far < touch * touch && is_same(other)
            });
            // So many fill a circle of this size. Without a limit, those in a long queue would all
            // stop where they are. In a narrow room they take more of it, so whoever has tried for a
            // while stays too.
            let count = crowd.arrived.get(&metres(to)).copied().unwrap_or(0) as f32;
            let room = trip.near + radius * (3.0 + 2.6 * count.sqrt());
            let is_around = (to - at).with_y(0.0).length_squared() < room * room;
            if is_full && (is_around || way.walk.tries >= TRIES) {
                way.walk.rests = Some(place);
                return stop(way, &mut walk, Going::There);
            }
        }
        let bad = |speed: Vec3| {
            let each = near.iter().map(|(_, i)| {
                let other = &crowd.others[*i as usize];
                if is_same(other) {
                    return 0.0;
                }
                let to = (other.at - at).with_y(0.0);
                danger(to, speed - other.speed, radius + other.radius + 0.05)
            });
            each.sum::<f32>() * 2.5 * (1.0 - 0.85 * hurry)
        };
        let mut best = (bad(wish), wish, 0.0);
        if best.0 > 0.05 {
            // To stand is better than to push.
            let still = (1.6, Vec3::ZERO, way.walk.side);
            if still.0 < best.0 {
                best = still;
            }
            for degrees in ASIDE {
                for side in [1.0, -1.0] {
                    let turn = Quat::from_rotation_y((degrees * side).to_radians());
                    let new = turn * wish;
                    // It keeps to a side, or it would tremble in front of somebody.
                    let habit = if side == way.walk.side { 0.0 } else { 0.15 };
                    let cost = degrees / 90.0 + habit + bad(new);
                    if cost < best.0 {
                        best = (cost, new, side);
                    }
                }
            }
        }
        way.walk.side = best.2;
        let new = walk.velocity.with_y(0.0).lerp(best.1, TURN);
        // The last bit is not worth a curve.
        let new = if far < speed * 0.3 { best.1 } else { new };
        walk.bypass_change_detection().velocity = new;
    };
    characters.p1().par_iter_mut().for_each(step);
}
