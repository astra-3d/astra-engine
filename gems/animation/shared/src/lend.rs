//! Movements that were made for another body.
//!
//! Everything is seen from the model, so it does not matter how the joints of a skeleton are
//! turned or how many there are in a back. The body turns as the other one does. Arms and legs
//! point to where those of the other one point, even if one was drawn with its arms down and the
//! other one with its arms out. Then the feet are put to where they belong for legs of this
//! length, so that they do not slide, and hands that were close to each other come together again.

use astra_engine::math::{Mat3, Vec4};
use astra_engine::prelude::*;

use crate::motion::{Motion, stand};
use crate::motions::{SAMPLES, finish};
use crate::touch::bring;
use crate::{Build, Limb, Motions, MotionsError, Spot};

/// Where a joint gets its turns from.
#[derive(Clone, Copy, Debug)]
enum Like {
    /// It stays as it is on the joint above.
    Rest,
    /// It turns on the joint above as the one with the same name.
    Named(usize),
    /// It turns in the model as something between two joints of the other body. `rest` is how it
    /// is turned while the other body stands as in its file.
    Turns {
        joints: [usize; 2],
        part: f32,
        rest: Quat,
    },
}

/// How a movement gets from one body to another.
struct Fit<'a> {
    to: &'a Motions,
    from: &'a Motions,
    all: Vec<Like>,
    /// How all joints stand, seen from the model.
    stands: [Vec<Spot>; 2],
    body: Option<Body>,
}

/// What people have in addition.
struct Body {
    /// From the directions of the other model to those of this one.
    turn: Quat,
    /// How much longer the legs are.
    legs: f32,
    hips: [usize; 2],
    limbs: [[Limb; 2]; 2],
    arms: Option<[[Limb; 2]; 2]>,
    /// The ground under the ankles.
    ankles: [f32; 2],
    ahead: Vec3,
    up: Vec3,
}

fn nearest_axis(way: Vec3) -> Vec3 {
    let most = way.abs().max_element();
    let axis = |i: usize| way[i].abs() >= most;
    let first = (0..3).find(|&i| axis(i)).unwrap_or(1);
    let mut out = Vec3::ZERO;
    out[first] = way[first].signum();
    out
}

/// How a body stands in its model: its right side, its head and its front. Only quarters of a
/// turn count, or a back that is a little bent would tilt the ground.
fn frame(build: &Build, stands: &[Spot]) -> Option<Quat> {
    let place = |joint: usize| stands[joint].translation;
    let [Some(left), Some(right)] = build.legs else {
        return None;
    };
    let middle = (place(left.upper) + place(right.upper)) * 0.5;
    let feet = (place(left.end) + place(right.end)) * 0.5;
    let up = nearest_axis(middle - feet);
    let aside = place(right.upper) - place(left.upper);
    let aside = nearest_axis(aside - up * aside.dot(up));
    if aside.dot(up).abs() > 0.5 {
        return None;
    }
    let axes = Mat3::from_cols(aside, up, aside.cross(up));
    Some(Quat::from_mat3(&axes))
}

/// Where a body looks in its model.
pub(crate) fn ahead(build: &Build, stands: &[Spot]) -> Option<Vec3> {
    Some(frame(build, stands)? * Vec3::NEG_Z)
}

fn length(stands: &[Spot], limb: Limb) -> f32 {
    let [a, b, c] = [limb.upper, limb.lower, limb.end].map(|j| stands[j].translation);
    (a.distance(b) + b.distance(c)).max(1e-4)
}

fn both(limbs: [Option<Limb>; 2]) -> Option<[Limb; 2]> {
    Some([limbs[0]?, limbs[1]?])
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Body {
    fn new(to: &Motions, from: &Motions, stands: &[Vec<Spot>; 2]) -> Option<Self> {
        let builds = [&to.build, &from.build];
        let own = frame(builds[0], &stands[0])?;
        let turn = own * frame(builds[1], &stands[1])?.inverse();
        let limbs = [both(builds[0].legs)?, both(builds[1].legs)?];
        let long = |i: usize| length(&stands[i], limbs[i][0]) + length(&stands[i], limbs[i][1]);
        let ankles = [0, 1].map(|i: usize| {
            let height = |limb: Limb| stands[i][limb.end].translation;
            // Each is seen along its own way up.
            let up = if i == 0 { own } else { turn.inverse() * own } * Vec3::Y;
            (height(limbs[i][0]) + height(limbs[i][1])).dot(up) * 0.5
        });
        Some(Self {
            turn,
            legs: long(0) / long(1),
            hips: [builds[0].hips?, builds[1].hips?],
            limbs,
            arms: both(builds[0].arms)
                .zip(both(builds[1].arms))
                .map(Into::into),
            ankles,
            ahead: own * Vec3::NEG_Z,
            up: own * Vec3::Y,
        })
    }
}

impl<'a> Fit<'a> {
    fn new(to: &'a Motions, from: &'a Motions) -> Option<Self> {
        let stands = [to.upright(), from.upright()];
        let same = |name: &str| {
            let mut all = from.joints.iter();
            all.position(|j| !name.is_empty() && j.name.eq_ignore_ascii_case(name))
        };
        let named = to.joints.iter().map(|j| same(&j.name));
        let all: Vec<Like> = named
            .map(|found| found.map_or(Like::Rest, Like::Named))
            .collect();
        let body = Body::new(to, from, &stands);
        let mut fit = Self {
            to,
            from,
            all,
            stands,
            body,
        };
        if fit.body.is_some() {
            fit.pair();
            return Some(fit);
        }
        // An animal takes over only what comes from its like.
        let found = fit.all.iter().filter(|l| matches!(l, Like::Named(_)));
        let few = to.joints.len().min(from.joints.len());
        (found.count() * 2 > few).then_some(fit)
    }

    /// Finds for each part of the body the one that it follows.
    fn pair(&mut self) {
        let Some(body) = &self.body else { return };
        let (own, other) = (&self.to.build, &self.from.build);
        let turn = body.turn;
        let [stands, others] = &self.stands;
        let all = &mut self.all;
        let mut set = |joint: usize, joints: [usize; 2], part: f32, swing: Quat| {
            all[joint] = Like::Turns {
                joints,
                part,
                rest: swing * stands[joint].rotation,
            };
        };
        let plain = Quat::IDENTITY;
        let hips = body.hips[1];
        set(body.hips[0], [hips; 2], 0.0, plain);
        // A back with three joints bends as one with five, only in fewer places.
        let back = |part: f32| {
            let at = part * other.spine.len() as f32;
            let joint = |i: usize| match i {
                0 => hips,
                i => other.spine[(i - 1).min(other.spine.len().max(1) - 1)],
            };
            if other.spine.is_empty() {
                return ([hips; 2], 0.0);
            }
            let first = at.floor() as usize;
            ([joint(first), joint(first + 1)], at.fract())
        };
        for (i, &joint) in own.spine.iter().enumerate() {
            let (joints, part) = back((i + 1) as f32 / own.spine.len() as f32);
            set(joint, joints, part, plain);
        }
        let chest = back(1.0).0[0];
        let head = other.head.or(other.neck).unwrap_or(chest);
        if let Some(neck) = own.neck {
            match other.neck {
                Some(other) => set(neck, [other; 2], 0.0, plain),
                None => set(neck, [chest, head], 0.5, plain),
            }
        }
        if let Some(joint) = own.head {
            set(joint, [head; 2], 0.0, plain);
        }
        // How far a part has to turn to point to where that of the other body points.
        let swing = |own: [usize; 2], other: [usize; 2]| {
            let way = |stands: &[Spot], [a, b]: [usize; 2]| {
                (stands[b].translation - stands[a].translation).try_normalize()
            };
            let pair = way(stands, own).zip(way(others, other));
            pair.map(|(own, other)| Quat::from_rotation_arc(own, turn * other))
        };
        for side in 0..2 {
            if let Some(shoulder) = own.shoulders[side] {
                let other = other.shoulders[side].unwrap_or(chest);
                set(shoulder, [other; 2], 0.0, plain);
            }
            if let (Some(a), Some(b)) = (own.legs[side], other.legs[side]) {
                for (own, other) in [([a.upper, a.lower], [b.upper, b.lower]), {
                    ([a.lower, a.end], [b.lower, b.end])
                }] {
                    let swing = swing(own, other).unwrap_or(plain);
                    set(own[0], [other[0]; 2], 0.0, swing);
                }
                // Soles are flat on the ground in both files.
                set(a.end, [b.end; 2], 0.0, plain);
                if let Some(toes) = own.toes[side] {
                    let other = other.toes[side].unwrap_or(b.end);
                    set(toes, [other; 2], 0.0, plain);
                }
            }
            let (Some(a), Some(b)) = (own.arms[side], other.arms[side]) else {
                continue;
            };
            let upper = swing([a.upper, a.lower], [b.upper, b.lower]).unwrap_or(plain);
            set(a.upper, [b.upper; 2], 0.0, upper);
            let lower = swing([a.lower, a.end], [b.lower, b.end]).unwrap_or(upper);
            set(a.lower, [b.lower; 2], 0.0, lower);
            let fingers = [&own.fingers[side], &other.fingers[side]];
            let middle = fingers.map(|f| f[2].first().copied());
            let hand = match middle {
                [Some(own), Some(other)] => swing([a.end, own], [b.end, other]),
                _ => None,
            };
            let hand = hand.unwrap_or(lower);
            set(a.end, [b.end; 2], 0.0, hand);
            for (own, other) in std::iter::zip(fingers[0], fingers[1]) {
                let mut before = hand;
                for (i, (&joint, &like)) in std::iter::zip(own, other).enumerate() {
                    let next = own.get(i + 1).zip(other.get(i + 1));
                    let turn = next.and_then(|(&a, &b)| swing([joint, a], [like, b]));
                    before = turn.unwrap_or(before);
                    set(joint, [like; 2], 0.0, before);
                }
            }
        }
    }

    fn movement(&self, motion: &Motion) -> Motion {
        let steps = ((motion.length * SAMPLES).round() as usize).max(1);
        let count = self.to.joints.len();
        let mut spots: Vec<Spot> = Vec::with_capacity((steps + 1) * count);
        let mut own = Vec::with_capacity(self.from.joints.len());
        let mut start = None;
        let mut pose = Vec::with_capacity(count);
        for step in 0..=steps {
            own.clear();
            let part = step as f32 / steps as f32;
            motion.each(part, 0..self.from.joints.len(), |_, spot| own.push(spot));
            let mut seen = own.clone();
            stand(&self.from.joints, &mut seen);
            // What carries the other body away, if it is above the hips.
            let carrier = self.body.as_ref().and_then(|b| {
                let root = motion.root.filter(|r| *r < b.hips[1])?;
                let place = seen[root].translation;
                Some(place - *start.get_or_insert(place))
            });
            self.pose([&own, &seen], carrier, &mut pose);
            if step > 0 {
                let before = &spots[(step - 1) * count..];
                for (spot, before) in pose.iter_mut().zip(before) {
                    if spot.rotation.dot(before.rotation) < 0.0 {
                        spot.rotation = -spot.rotation;
                    }
                }
            }
            spots.extend_from_slice(&pose);
        }
        let mut own = finish(motion.name.clone(), motion.length, &self.to.joints, &spots);
        if let Some(body) = &self.body {
            // The feet go the same ways, only longer or shorter ones.
            own.ground_speed = motion.ground_speed * body.legs;
        }
        own
    }

    /// Works out one pose from another, which is seen from the joints above and from the model.
    fn pose(&self, [own, seen]: [&[Spot]; 2], carried: Option<Vec3>, pose: &mut Vec<Spot>) {
        pose.clear();
        let others = &self.stands[1];
        let turn = self.body.as_ref().map_or(Quat::IDENTITY, |b| b.turn);
        // How much a joint of the other body is turned from how it stands.
        let change = |joint: usize| {
            let change = seen[joint].rotation * others[joint].rotation.inverse();
            turn * change * turn.inverse()
        };
        let mut stood: Vec<Spot> = Vec::with_capacity(self.all.len());
        for (joint, like) in self.all.iter().enumerate() {
            let data = &self.to.joints[joint];
            let above = data.parent.map_or(Spot::IDENTITY, |p| stood[p]);
            let mut spot = data.rest;
            match *like {
                Like::Rest => {}
                Like::Named(other) => {
                    let (rest, now) = (self.from.joints[other].rest, own[other]);
                    let change = rest.rotation.inverse() * now.rotation;
                    spot.rotation = (spot.rotation * change).normalize();
                    let long = [spot.translation, rest.translation].map(Vec3::length);
                    let much = if long[1] > 1e-4 {
                        long[0] / long[1]
                    } else {
                        1.0
                    };
                    spot.translation += (now.translation - rest.translation) * much;
                    spot.scale *= now.scale / rest.scale.max(1e-6);
                }
                Like::Turns { joints, part, rest } => {
                    let [a, b] = joints.map(change);
                    let want = a.slerp(b, part) * rest;
                    spot.rotation = (above.rotation.inverse() * want).normalize();
                }
            }
            if let Some(body) = &self.body {
                let back = |way: Vec3| above.rotation.inverse() * way / above.scale.max(1e-6);
                if Some(joint) == self.to.joints[body.hips[0]].parent {
                    // It stands still, apart from what carries the body.
                    spot = data.rest;
                    let up = body.up;
                    let way = turn * carried.unwrap_or(Vec3::ZERO) * body.legs;
                    spot.translation += back(way - up * way.dot(up));
                } else if joint == body.hips[0] {
                    let place = self.hips(body, seen, above.rotation * spot.rotation);
                    spot.translation = back(place - above.translation);
                }
            }
            stood.push(above.around(spot));
            pose.push(spot);
        }
        if let Some(body) = &self.body {
            self.legs(body, seen, change(body.hips[1]), pose);
            self.hands(body, seen, pose);
        }
    }

    /// Where the hips belong, so that the legs begin where they do for the other body.
    fn hips(&self, body: &Body, seen: &[Spot], rotation: Quat) -> Vec3 {
        let up = body.up;
        let middle = |spots: &[Spot], limbs: [Limb; 2]| {
            (spots[limbs[0].upper].translation + spots[limbs[1].upper].translation) * 0.5
        };
        let [stands, others] = &self.stands;
        let own = middle(stands, body.limbs[0]);
        let from = body.turn * middle(others, body.limbs[1]);
        let now = body.turn * middle(seen, body.limbs[1]);
        let mut place = own + (now - from) * body.legs;
        let height = body.ankles[0] + (now.dot(up) - body.ankles[1]) * body.legs;
        place += up * (height - place.dot(up));
        let hips = stands[body.hips[0]];
        let turned = rotation * hips.rotation.inverse();
        place - turned * (own - hips.translation)
    }

    /// Puts the feet to where they belong, as long as the ways of the other body are for legs of
    /// another length.
    fn legs(&self, body: &Body, seen: &[Spot], turned: Quat, pose: &mut [Spot]) {
        let [stands, others] = &self.stands;
        // One hip goes ahead of the other at each step. Feet must not go with it only because
        // the hips are wider here. Who turns round takes the feet along.
        let (_, angle) = turned.to_axis_angle();
        let angle = angle.min(std::f32::consts::TAU - angle);
        let round = Quat::IDENTITY.slerp(turned, smooth((angle - 0.5) / 0.7));
        let middle = |spots: &[Spot], limbs: [Limb; 2]| {
            (spots[limbs[0].upper].translation + spots[limbs[1].upper].translation) * 0.5
        };
        let own = body.limbs[0];
        let now = |joint: usize| crate::touch::spot(pose, self.to, joint).translation;
        let center = (now(own[0].upper) + now(own[1].upper)) * 0.5;
        let rest = [middle(stands, own), middle(others, body.limbs[1])];
        let from = middle(seen, body.limbs[1]);
        for (side, (leg, other)) in std::iter::zip(own, body.limbs[1]).enumerate() {
            // From the middle of the hips to the ankle. Half the width of the hips is that of
            // this body, and the rest of the way is that of the other one.
            let half = stands[leg.upper].translation - rest[0];
            let wide = body.turn * (others[other.upper].translation - rest[1]) * body.legs;
            let way = body.turn * (seen[other.end].translation - from) * body.legs;
            let rolls = self.roll(body, seen, pose, side);
            let goal = center + way + round * (half - wide) + rolls;
            let bends = turned * body.ahead;
            bring(pose, self.to, leg, goal, bends);
        }
    }

    /// While a heel goes up, the ball of the foot stays on the ground. A foot that is longer lifts
    /// its ankle further then, and this is how much further.
    fn roll(&self, body: &Body, seen: &[Spot], pose: &[Spot], side: usize) -> Vec3 {
        let toes = [self.to.build.toes[side], self.from.build.toes[side]];
        let [Some(own), Some(other)] = toes else {
            return Vec3::ZERO;
        };
        let ankles = body.limbs.map(|l| l[side].end);
        let foot = |spots: &[Spot], ankle: usize, toes: usize| {
            spots[toes].translation - spots[ankle].translation
        };
        // The foot of the pose, which is turned already.
        let now = |joint: usize| crate::touch::spot(pose, self.to, joint).translation;
        let turn = |foot: Vec3| body.turn * foot * body.legs;
        let [stands, others] = &self.stands;
        let feet = [
            [foot(stands, ankles[0], own), now(own) - now(ankles[0])],
            [
                turn(foot(others, ankles[1], other)),
                turn(foot(seen, ankles[1], other)),
            ],
        ];
        let from = |spot: Spot, stands: Spot| spot.rotation * stands.rotation.inverse();
        let ankle = crate::touch::spot(pose, self.to, ankles[0]);
        let turns = [
            from(ankle, stands[ankles[0]]),
            body.turn * from(seen[ankles[1]], others[ankles[1]]) * body.turn.inverse(),
        ];
        // How far the ankle goes from a flat foot to this one around the ball.
        let ways = [0, 1].map(|i| {
            let [flat, now] = feet[i];
            let down = flat.dot(body.up);
            let flat = flat - body.up * down;
            // The axis of the ball stays level while the heel goes up, also when the toes point
            // straight down and the foot itself says nothing about its direction any more.
            let axis = turns[i] * flat.cross(body.up);
            let ahead = body.up.cross(axis).normalize_or_zero();
            let long = flat.length();
            (ahead * long + body.up * down - now, long)
        });
        let [_, [flat, turned]] = feet;
        let lifted = (flat - turned).dot(body.up) / ways[1].1.max(1e-4);
        // In the air nothing holds the ball.
        let high = |spots: &[Spot]| (body.turn * spots[other].translation).dot(body.up);
        let long = length(others, body.limbs[1][side]);
        let high = (high(seen) - high(others)) / long;
        let much = (lifted / 0.1).clamp(0.0, 1.0) * (1.0 - smooth((high - 0.05) / 0.2));
        (ways[0].0 - ways[1].0) * much
    }

    /// Two hands that hold the same thing come together, however wide the shoulders are.
    fn hands(&self, body: &Body, seen: &[Spot], pose: &mut [Spot]) {
        let Some([own, other]) = body.arms else {
            return;
        };
        let [stands, others] = &self.stands;
        let hands = other.map(|a| seen[a.end].translation);
        let long = length(others, other[0]);
        let near = 1.0 - smooth((hands[0].distance(hands[1]) / long - 0.35) / 0.35);
        if near <= 0.0 {
            return;
        }
        let much = length(stands, own[0]) / long;
        let now = own.map(|a| crate::touch::spot(pose, self.to, a.end).translation);
        let (center, from) = ((now[0] + now[1]) * 0.5, (hands[0] + hands[1]) * 0.5);
        for i in 0..2 {
            let goal = center + body.turn * (hands[i] - from) * much;
            let goal = now[i].lerp(goal, near);
            bring(pose, self.to, own[i], goal, -body.up);
        }
    }
}

impl Motions {
    /// Whether another skeleton is the same, so that movements fit as they are.
    fn is_same(&self, other: &Self) -> bool {
        let near = |a: Spot, b: Spot| {
            let turn = (Vec4::from(a.rotation) - Vec4::from(b.rotation)).abs();
            let long = a.translation.length().max(1e-3);
            turn.max_element() < 1e-3
                && a.translation.distance(b.translation) < long * 1e-3
                && (a.scale - b.scale).abs() < 1e-3
        };
        self.joints.len() == other.joints.len()
            && std::iter::zip(&self.joints, &other.joints)
                .all(|(a, b)| a.name == b.name && a.parent == b.parent && near(a.rest, b.rest))
    }

    /// Takes over all movements of another skeleton. That one may be larger, have other
    /// proportions, and joints with other names, as long as both are people. Everybody else
    /// needs a skeleton with the same names.
    ///
    /// They come after the own ones. `from` tells them apart: the name `Walk` finds an own one
    /// first, and `mannequin:Walk` the one that was lent from `mannequin`.
    ///
    /// # Errors
    ///
    /// If the skeletons are not alike.
    pub fn borrow(&mut self, other: &Self, from: &str) -> Result<(), MotionsError> {
        let mut new = if self.is_same(other) {
            other.all.clone()
        } else {
            let Some(fit) = Fit::new(self, other) else {
                return self.borrow_face(other, from);
            };
            // Each movement is for itself, so the cores can share them.
            let next = std::sync::atomic::AtomicUsize::new(0);
            let work = || {
                let mut done = Vec::new();
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(motion) = other.all.get(i) else {
                        return done;
                    };
                    done.push((i, fit.movement(motion)));
                }
            };
            let cores = std::thread::available_parallelism().map_or(1, usize::from);
            let mut all = std::thread::scope(|scope| {
                let count = cores.min(other.all.len());
                let others: Vec<_> = (1..count).map(|_| scope.spawn(work)).collect();
                let mut all = work();
                for other in others {
                    match other.join() {
                        Ok(done) => all.extend(done),
                        Err(panic) => std::panic::resume_unwind(panic),
                    }
                }
                all
            });
            all.sort_unstable_by_key(|(i, _)| *i);
            all.into_iter().map(|(_, motion)| motion).collect()
        };
        for (motion, own) in new.iter_mut().zip(&other.all) {
            from.clone_into(&mut motion.from);
            motion.shapes = self.shapes_of(other, own);
        }
        self.all.extend(new);
        Ok(())
    }

    /// The shapes that a movement of another model moves, as far as this one has them too.
    fn shapes_of(&self, other: &Self, motion: &crate::Motion) -> Vec<(usize, crate::Curve)> {
        let curves = motion.shapes.iter().flat_map(|(shape, curve)| {
            let own = self.shape(&other.shapes[*shape]);
            own.into_iter().map(|own| (own, curve.clone()))
        });
        curves.collect()
    }

    /// Takes over what a face does, from a file with another kind of body or with none.
    fn borrow_face(&mut self, other: &Self, from: &str) -> Result<(), MotionsError> {
        let mut new = Vec::new();
        for motion in &other.all {
            let shapes = self.shapes_of(other, motion);
            if shapes.is_empty() {
                continue;
            }
            let mut own = self.still(motion.name.clone(), motion.length);
            (own.from, own.shapes) = (from.to_owned(), shapes);
            new.push(own);
        }
        if new.is_empty() {
            return Err(MotionsError::Unlike);
        }
        self.all.extend(new);
        Ok(())
    }

    /// A movement in which nothing moves.
    pub(crate) fn still(&self, name: String, length: f32) -> crate::Motion {
        let rest = || self.joints.iter().map(|j| j.rest);
        let spots: Vec<Spot> = rest().chain(rest()).collect();
        crate::motions::finish(name, length, &self.joints, &spots)
    }

    /// Takes over all movements of another file, see [`borrow`](Self::borrow). They are known by
    /// the name of the file without its ending.
    ///
    /// # Errors
    ///
    /// If the file cannot be read, or its skeleton is not alike.
    pub fn borrow_file(&mut self, file: &std::path::Path) -> Result<(), MotionsError> {
        let other = Self::read(file)?;
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        self.borrow(&other, &name)
    }
}
