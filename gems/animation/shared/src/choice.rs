//! Movements that choose themselves.
//!
//! All moments of some movements are written down in advance with a few numbers each: where the
//! body goes in the next second, where the feet are and how fast they move. Some times in a
//! second the numbers of a character, and those of the way that it wants to go, are compared with
//! all of them, and it goes on from the moment that is most alike. So nobody has to draw states
//! for starting, stopping, turning round and going backwards.
//!
//! This is the plain method that was shown in public in 2016, with whole bodies and plain
//! distances. Methods with a phase for each limb and with neural networks belong to others, and
//! are not used here.

use astra_engine::math::Vec4;
use astra_engine::prelude::*;

use crate::lend::ahead;
use crate::{Motions, Spot};

/// Moments in a second.
pub(crate) const RATE: f32 = 30.0;
/// The numbers of one moment: 28, in rows of four.
const ROWS: usize = 7;
type Features = [Vec4; ROWS];
/// How many seconds from now the way is compared.
pub(crate) const AHEAD: [f32; 3] = [0.3, 0.6, 0.95];
/// Moments that follow each other are kept together, and boxes around their numbers say how near
/// any of them could be.
const SMALL: usize = 8;
const LARGE: usize = 64;

/// Where the body is on the ground, and where it looks: turned to its left, in radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Ground {
    pub place: Vec2,
    pub turn: f32,
}

impl Ground {
    /// Another one, seen from here.
    pub fn seen(self, other: Self) -> Self {
        Self {
            place: Vec2::from_angle(self.turn).rotate(other.place - self.place),
            turn: other.turn - self.turn,
        }
    }

    /// What is seen from here as `inner`, seen from outside.
    pub fn around(self, inner: Self) -> Self {
        Self {
            place: self.place + Vec2::from_angle(-self.turn).rotate(inner.place),
            turn: self.turn + inner.turn,
        }
    }

    fn mix(self, to: Self, part: f32) -> Self {
        Self {
            place: self.place.lerp(to.place, part),
            turn: self.turn + (to.turn - self.turn) * part,
        }
    }
}

/// One movement among those that can be chosen.
#[derive(Clone, Debug)]
struct Piece {
    motion: usize,
    first: usize,
    /// How many moments it has. The last one is the end.
    count: usize,
    is_loop: bool,
    /// The shape goes away from its place in the file, and has to be brought back.
    travels: bool,
}

/// Everything that can be chosen from, for one skeleton.
#[derive(Clone, Debug)]
pub(crate) struct Choice {
    pieces: Vec<Piece>,
    grounds: Vec<Ground>,
    /// Whether the left and the right foot stand.
    stands: Vec<[bool; 2]>,
    features: Vec<Features>,
    /// What the numbers were less, and by what they were multiplied.
    middle: Features,
    weight: Features,
    small: Vec<[Features; 2]>,
    large: Vec<[Features; 2]>,
    /// Moments from which one should not go on, as they are near an end.
    is_end: Vec<bool>,
}

/// A moment among all of them, and how much is gone of the way to the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Moment {
    pub piece: usize,
    pub at: f32,
}

/// Where a character is and wants to be, seen from itself and with a size of 1.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wish {
    /// Where it will be at each of [`AHEAD`].
    pub ways: [Ground; 3],
    /// How fast it really goes now.
    pub now: Vec2,
}

fn turned(rotation: Quat) -> f32 {
    let way = rotation * Vec3::NEG_Z;
    f32::atan2(-way.x, -way.z)
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// A turn on the ground as a point sees it. To the left is against x where z is ahead.
fn onto(turn: f32) -> Vec2 {
    let (sin, cos) = turn.sin_cos();
    Vec2::new(-sin, -cos)
}

/// Evens out what trembles or swings with each step.
fn even(all: &[Ground], reach: usize) -> Vec<Ground> {
    let weight = |k: usize, i: usize| {
        let x = k.abs_diff(i) as f32 / (reach as f32 * 0.5);
        (-0.5 * x * x).exp()
    };
    let near = |i: usize| i.saturating_sub(reach)..(i + reach + 1).min(all.len());
    (0..all.len())
        .map(|i| {
            // As many on each side, or the ends would be pulled inwards.
            let reach = i.min(all.len() - 1 - i);
            let near = near(i).filter(|k| k.abs_diff(i) <= reach);
            let mut sum = Ground::default();
            let mut whole = 0.0;
            for k in near {
                let w = weight(k, i);
                sum.place += all[k].place * w;
                sum.turn += all[k].turn * w;
                whole += w;
            }
            Ground {
                place: sum.place / whole,
                turn: sum.turn / whole,
            }
        })
        .collect()
}

/// How often the numbers count, by what they say.
fn importance() -> Features {
    let ways = [1.2, 1.2, 1.2];
    let looks = [1.0, 1.0, 1.0];
    let [a, b, c] = ways;
    let [d, e, f] = looks;
    let (hips, foot, speed) = (1.0, 0.8, 1.0);
    [
        Vec4::new(a, a, b, b),
        Vec4::new(c, c, d, d),
        Vec4::new(e, e, f, f),
        Vec4::new(hips, hips, hips, hips),
        Vec4::new(foot, foot, foot, foot),
        Vec4::new(foot, foot, speed, speed),
        Vec4::splat(speed),
    ]
}

/// Which numbers are of the same kind, and so have one spread: ways, looks, the speed of the
/// hips, their height, feet and their speed.
const KINDS: [u8; ROWS * 4] = [
    0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 2, 2, 2, 3, 4, 4, 4, 4, 4, 4, 5, 5, 5, 5, 5, 5,
];

fn row_of(way: [Ground; 3], hips: [Vec3; 2], feet: [[Vec3; 2]; 2]) -> Features {
    let [a, b, c] = way.map(|w| w.place);
    let [d, e, f] = way.map(|w| onto(w.turn));
    let [[l, l_speed], [r, r_speed]] = feet;
    let [at, speed] = hips;
    [
        Vec4::new(a.x, a.y, b.x, b.y),
        Vec4::new(c.x, c.y, d.x, d.y),
        Vec4::new(e.x, e.y, f.x, f.y),
        speed.extend(at.y),
        Vec4::new(l.x, l.y, l.z, r.x),
        Vec4::new(r.y, r.z, l_speed.x, l_speed.y),
        Vec4::new(l_speed.z, r_speed.x, r_speed.y, r_speed.z),
    ]
}

/// How far a moment is, or more than `most` if it is further than that.
#[inline]
fn far(a: &Features, b: &Features, most: f32) -> f32 {
    let row = |i: usize| {
        let gap = a[i] - b[i];
        gap * gap
    };
    let near = (row(0) + row(1) + row(2)).element_sum();
    if near > most {
        return near;
    }
    near + (row(3) + row(4) + row(5) + row(6)).element_sum()
}

#[inline]
fn far_from_box([low, high]: &[Features; 2], b: &Features) -> f32 {
    let mut sum = Vec4::ZERO;
    for i in 0..ROWS {
        let gap = (low[i] - b[i]).max(b[i] - high[i]).max(Vec4::ZERO);
        sum += gap * gap;
    }
    sum.element_sum()
}

fn boxes(features: &[Features], size: usize) -> Vec<[Features; 2]> {
    let of = |all: &[Features]| {
        let mut around = [all[0]; 2];
        for one in all {
            for i in 0..ROWS {
                around[0][i] = around[0][i].min(one[i]);
                around[1][i] = around[1][i].max(one[i]);
            }
        }
        around
    };
    features.chunks(size).map(of).collect()
}

/// The poses of one movement, seen from the ground on which they are.
struct Read {
    grounds: Vec<Ground>,
    /// How far it goes until it begins again.
    whole: Ground,
    is_loop: bool,
    travels: bool,
    hips: Vec<Vec3>,
    feet: Vec<[Vec3; 2]>,
    toes: Vec<[Vec3; 2]>,
}

fn read(motions: &Motions, motion: usize) -> Option<Read> {
    let build = &motions.build;
    let (hips, [Some(left), Some(right)]) = (build.hips?, build.legs) else {
        return None;
    };
    let rest = motions.upright();
    let front = ahead(build, &rest)?;
    let own = &motions.all[motion];
    let steps = ((own.length * RATE).round() as usize).max(1);
    let mut poses: Vec<Vec<Spot>> = Vec::with_capacity(steps + 1);
    for step in 0..=steps {
        let mut pose = Vec::new();
        motions.sample(motion, step as f32 / steps as f32, &mut pose);
        motions.stand(&mut pose);
        poses.push(pose);
    }
    let place = |pose: &[Spot], joint: usize| pose[joint].translation;
    let first = &poses[0];
    let last = &poses[steps];
    let far = flat(place(last, hips) - place(first, hips)).length();
    // One that turns on the spot travels too.
    let to_front = Quat::from_rotation_arc(Vec3::NEG_Z, front).inverse();
    let look = |pose: &[Spot]| {
        let change = pose[hips].rotation * rest[hips].rotation.inverse();
        turned(to_front * change * to_front.inverse())
    };
    let mut before = look(first);
    let raw: Vec<Ground> = poses
        .iter()
        .map(|pose| {
            let now = look(pose);
            let pi = std::f32::consts::PI;
            let way = (now - before + pi).rem_euclid(2.0 * pi) - pi;
            before += way;
            Ground {
                place: flat(place(pose, hips)),
                turn: before,
            }
        })
        .collect();
    let widest = |f: fn(&Ground) -> f32| {
        let all = raw.iter().map(f);
        all.clone().fold(f32::MIN, f32::max) - all.fold(f32::MAX, f32::min)
    };
    let travels = far > 0.2 || widest(|g| g.place.x) > 0.4 || widest(|g| g.place.y) > 0.4;
    let travels = travels || widest(|g| g.turn) > 1.2;
    let points = |pose: &[Spot]| {
        let foot = |limb: crate::Limb, i: usize| {
            let end = place(pose, limb.end);
            [end, build.toes[i].map_or(end, |t| place(pose, t))]
        };
        [foot(left, 0), foot(right, 1)]
    };
    let mut grounds = if travels {
        even(&raw, 9)
    } else {
        vec![Ground::default(); steps + 1]
    };
    // Seen from the ground, both ends of a loop are the same pose.
    let seen = |ground: Ground, p: Vec3| {
        let at = ground.seen(Ground {
            place: flat(p),
            turn: 0.0,
        });
        Vec3::new(at.place.x, p.y, at.place.y)
    };
    let is_loop = {
        let ends = [(first, grounds[0]), (last, grounds[steps])];
        let [a, b] = ends.map(|(pose, ground)| {
            let [l, r] = points(pose);
            [l[0], r[0], l[1], r[1], place(pose, hips)].map(|p| seen(ground, p))
        });
        own.length > 0.3 && std::iter::zip(a, b).all(|(a, b)| a.distance(b) < 0.06)
    };
    let hips: Vec<Vec3> = poses
        .iter()
        .zip(&grounds)
        .map(|(pose, ground)| seen(*ground, place(pose, hips)))
        .collect();
    let limbs = |which: usize| {
        let all = poses.iter().zip(&grounds);
        all.map(|(pose, ground)| points(pose).map(|p| seen(*ground, p[which])))
            .collect::<Vec<_>>()
    };
    let (feet, toes) = (limbs(0), limbs(1));
    if !travels && own.ground_speed > 0.0 {
        // It walks on the spot, so the ground goes to where the lower foot goes.
        let mut way = Vec2::ZERO;
        for i in 0..steps {
            let foot = usize::from(toes[i][1].y < toes[i][0].y);
            way += flat(toes[i + 1][foot] - toes[i][foot]);
        }
        let way = -way.normalize_or(-flat(front));
        for (i, ground) in grounds.iter_mut().enumerate() {
            ground.place = way * own.ground_speed * own.length * (i as f32 / steps as f32);
        }
    }
    Some(Read {
        whole: grounds[0].seen(grounds[steps]),
        grounds,
        is_loop,
        travels,
        hips,
        feet,
        toes,
    })
}

impl Read {
    fn steps(&self) -> usize {
        self.grounds.len() - 1
    }

    /// Where it is at a moment, also after the end.
    fn ground(&self, step: usize) -> Ground {
        let steps = self.steps();
        if step <= steps {
            return self.grounds[step];
        }
        if self.is_loop {
            let mut from = self.grounds[0];
            for _ in 0..step / steps {
                from = from.around(self.whole);
            }
            let inner = self.grounds[0].seen(self.grounds[step % steps]);
            return from.around(inner);
        }
        // It goes on as at the end.
        let before = self.grounds[steps - 1.min(steps)];
        let way = before.seen(self.grounds[steps]);
        let more = (step - steps) as f32;
        let end = self.grounds[steps];
        end.around(Ground {
            place: way.place * more,
            turn: way.turn * more,
        })
    }

    /// How fast something moves over the ground, seen from the body.
    fn speed(&self, step: usize, of: impl Fn(usize) -> Vec3) -> Vec3 {
        let step = step.min(self.steps() - 1);
        let way = self.grounds[step].seen(self.grounds[step + 1]);
        let next = of(step + 1);
        let there = way.around(Ground::default()).place
            + Vec2::from_angle(-way.turn).rotate(Vec2::new(next.x, next.z));
        (Vec3::new(there.x, next.y, there.y) - of(step)) * RATE
    }

    fn features(&self, step: usize) -> Features {
        let here = self.ground(step);
        let ways = AHEAD.map(|t| here.seen(self.ground(step + (t * RATE).round() as usize)));
        let foot = |side: usize| {
            let of = |i: usize| self.feet[i][side];
            [of(step), self.speed(step, of)]
        };
        let hips = [self.hips[step], self.speed(step, |i| self.hips[i])];
        row_of(ways, hips, [foot(0), foot(1)])
    }

    fn stands(&self, step: usize, sole: [f32; 2], size: f32) -> [bool; 2] {
        [0, 1].map(|side| {
            // The ball of the foot stays longest.
            let slow = self.speed(step, |i| self.toes[i][side]);
            let ankle = self.speed(step, |i| self.feet[i][side]);
            let slow = slow.with_y(0.0).length().min(ankle.with_y(0.0).length());
            slow < 0.45 * size && self.toes[step][side].y < sole[side] + 0.05 * size
        })
    }
}

impl Choice {
    /// Reads all movements that can be chosen. None if there are none, or the body has no legs.
    pub fn new(motions: &Motions, all: &[usize]) -> Option<Self> {
        let size = motions.size() / 1.8;
        let mut choice = Self {
            pieces: Vec::new(),
            grounds: Vec::new(),
            stands: Vec::new(),
            features: Vec::new(),
            middle: [Vec4::ZERO; ROWS],
            weight: [Vec4::ZERO; ROWS],
            small: Vec::new(),
            large: Vec::new(),
            is_end: Vec::new(),
        };
        for &motion in all {
            let read = read(motions, motion)?;
            let steps = read.steps();
            choice.pieces.push(Piece {
                motion,
                first: choice.features.len(),
                count: steps + 1,
                is_loop: read.is_loop,
                travels: read.travels,
            });
            let lowest = |side: usize| {
                let all = read.toes.iter().map(|t| t[side].y);
                all.fold(f32::MAX, f32::min).max(0.0)
            };
            let sole = [lowest(0), lowest(1)];
            for step in 0..=steps {
                choice.features.push(read.features(step));
                choice.stands.push(read.stands(step, sole, size));
                // What comes after the end of a movement is not known.
                let left = (steps - step) as f32 / RATE;
                choice.is_end.push(!read.is_loop && left < 0.4);
            }
            choice.grounds.extend(read.grounds);
        }
        choice.normalize();
        (!choice.features.is_empty()).then_some(choice)
    }

    /// Makes numbers of all kinds alike, whether they are metres or metres per second.
    fn normalize(&mut self) {
        let count = self.features.len().max(1) as f32;
        let mut spread = [[0.0; 2]; 6];
        let importance = importance();
        for i in 0..ROWS {
            let sum = self.features.iter().fold(Vec4::ZERO, |s, f| s + f[i]);
            self.middle[i] = sum / count;
            let sum = self.features.iter().fold(Vec4::ZERO, |s, f| {
                let gap = f[i] - self.middle[i];
                s + gap * gap
            });
            for k in 0..4 {
                let kind = &mut spread[usize::from(KINDS[i * 4 + k])];
                kind[0] += sum[k] / count;
                kind[1] += 1.0;
            }
        }
        for i in 0..ROWS {
            for k in 0..4 {
                let [sum, many] = spread[usize::from(KINDS[i * 4 + k])];
                self.weight[i][k] = importance[i][k] / (sum / many).sqrt().max(0.02);
            }
        }
        for one in &mut self.features {
            for ((one, middle), weight) in one.iter_mut().zip(&self.middle).zip(&self.weight) {
                *one = (*one - *middle) * *weight;
            }
        }
        self.small = boxes(&self.features, SMALL);
        self.large = boxes(&self.features, LARGE);
    }

    /// The movement of a moment, and how much of it is done.
    pub fn motion(&self, moment: Moment) -> (usize, f32) {
        let piece = &self.pieces[moment.piece];
        (piece.motion, moment.at / (piece.count - 1) as f32)
    }

    /// Goes on. False at the end.
    pub fn go(&self, moment: &mut Moment, seconds: f32) -> bool {
        let piece = &self.pieces[moment.piece];
        let end = (piece.count - 1) as f32;
        moment.at += seconds * RATE;
        if piece.is_loop {
            moment.at = moment.at.rem_euclid(end);
            return true;
        }
        moment.at = moment.at.min(end);
        moment.at < end - 0.3 * RATE.min(end)
    }

    fn step(&self, moment: Moment) -> usize {
        let piece = &self.pieces[moment.piece];
        piece.first + (moment.at.round() as usize).min(piece.count - 1)
    }

    /// Where the body is in the movement, if the shape has to be brought back from there.
    pub fn ground(&self, moment: Moment) -> Option<Ground> {
        let piece = &self.pieces[moment.piece];
        if !piece.travels {
            return None;
        }
        let step = (moment.at as usize).min(piece.count - 2);
        let [a, b] = [step, step + 1].map(|s| self.grounds[piece.first + s]);
        Some(a.mix(b, moment.at - step as f32))
    }

    /// Takes a pose of the whole body back from where the movement has gone.
    pub fn bring_back(&self, motions: &Motions, moment: Moment, pose: &mut [Spot]) {
        let (Some(ground), Some(hips)) = (self.ground(moment), motions.build.hips) else {
            return;
        };
        let mut above = Spot::IDENTITY;
        let mut next = motions.joints[hips].parent;
        while let Some(parent) = next {
            above = pose[parent].around(above);
            next = motions.joints[parent].parent;
        }
        let now = above.around(pose[hips]);
        let place = ground
            .seen(Ground {
                place: flat(now.translation),
                turn: 0.0,
            })
            .place;
        let place = Vec3::new(place.x, now.translation.y, place.y);
        let turn = Quat::from_rotation_y(-ground.turn) * now.rotation;
        let back = above.rotation.inverse();
        pose[hips].translation = back * (place - above.translation) / above.scale.max(1e-6);
        pose[hips].rotation = (back * turn).normalize();
    }

    /// How fast the body goes at a moment, in metres per second of the model.
    pub fn speed(&self, moment: Moment) -> f32 {
        let piece = &self.pieces[moment.piece];
        // Over a third of a second, or it would swing with each step.
        let step = moment.at as usize;
        let low = step.saturating_sub(5);
        let high = (step + 5).min(piece.count - 1);
        let [a, b] = [low, high].map(|s| self.grounds[piece.first + s].place);
        a.distance(b) * RATE / (high - low).max(1) as f32
    }

    /// Which feet stand on the ground.
    pub fn stands(&self, moment: Moment) -> [bool; 2] {
        self.stands[self.step(moment)]
    }

    /// The best moment to go on from, or None if the one that goes on is about as good. The pose
    /// is that of the moment `now`.
    pub fn choose(&self, now: Option<Moment>, must: bool, wish: &Wish) -> Option<Moment> {
        let look = |i: usize, value: Vec4| (value - self.middle[i]) * self.weight[i];
        let mut query = now.map_or([Vec4::ZERO; ROWS], |now| self.features[self.step(now)]);
        let ways = row_of(wish.ways, [Vec3::ZERO; 2], [[Vec3::ZERO; 2]; 2]);
        for i in 0..3 {
            query[i] = look(i, ways[i]);
        }
        if let Some(now) = now {
            // The movement of now may be much slower than the character, if it has just begun to
            // run. Then the hips and feet are compared as if it were as fast.
            let own = self.speed(now);
            let real = wish.now.length();
            let faster = if own > 0.4 && real > 0.4 {
                (real / own).clamp(0.5, 4.0)
            } else {
                1.0
            };
            let raw = |i: usize| query[i] / self.weight[i] + self.middle[i];
            let [mut hips, mut both, feet] = [raw(3), raw(5), raw(6) * faster];
            (hips.x, hips.z) = (wish.now.x, wish.now.y);
            both.z *= faster;
            both.w *= faster;
            for (i, value) in [(3, hips), (5, both), (6, feet)] {
                query[i] = look(i, value);
            }
        }
        let stays = now.map(|now| self.step(now));
        // Staying is worth something, or it would go to and fro between two that are alike.
        let mut best = match stays {
            Some(step) if !must => far(&self.features[step], &query, f32::MAX) * 0.8 - 0.15,
            _ => f32::MAX,
        };
        let mut found = None;
        for (l, large) in self.large.iter().enumerate() {
            if far_from_box(large, &query) >= best {
                continue;
            }
            let first = l * LARGE / SMALL;
            let last = (first + LARGE / SMALL).min(self.small.len());
            for s in first..last {
                if far_from_box(&self.small[s], &query) >= best {
                    continue;
                }
                let from = s * SMALL;
                let to = (from + SMALL).min(self.features.len());
                for i in from..to {
                    let far = far(&self.features[i], &query, best);
                    if far < best && !self.is_end[i] {
                        (best, found) = (far, Some(i));
                    }
                }
            }
        }
        let found = found?;
        // What is just next to it is the same movement.
        if !must && stays.is_some_and(|s| s.abs_diff(found) < 6) {
            return None;
        }
        let piece = self.pieces.partition_point(|p| p.first <= found) - 1;
        let at = (found - self.pieces[piece].first) as f32;
        Some(Moment { piece, at })
    }
}

/// The way that somebody will go who wants another speed, seen from itself. `turns` is in
/// radians per second.
pub(crate) fn foresee(now: Vec2, wish: Vec2, turns: f32) -> Wish {
    // Seconds until it goes as it wants to, for the most part.
    const LATE: f32 = 0.2;
    let ways = AHEAD.map(|t| {
        let left = 1.0 - (-t / LATE).exp();
        Ground {
            place: wish * t + (now - wish) * LATE * left,
            // Who turns goes on with it for a moment.
            turn: turns * LATE * left,
        }
    });
    Wish { ways, now }
}
