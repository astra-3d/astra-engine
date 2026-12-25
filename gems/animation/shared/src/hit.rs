//! Bodies that give way when something hits them, and come back by themselves. It goes over
//! whatever they do, needs no movement in the file, and costs hardly anything.
//!
//! A blow gives the joint that it hits a spin, and those above it a part of that. A spring for
//! each brings it back.

use astra_engine::prelude::*;

use crate::touch::{set_turn, spot};
use crate::{Motions, Spot};

/// How quickly a joint swings back, in 1/s, and how much it is braked.
const BACK: f32 = 13.0;
const BRAKE: f32 = 0.55;
/// The fastest spin and the furthest turn, in radians.
const FASTEST: f32 = 14.0;
const FURTHEST: f32 = 0.7;
/// So many joints above the one that was hit give way.
const ABOVE: usize = 5;

/// A joint that was hit.
#[derive(Clone, Copy, Debug)]
struct Bent {
    joint: usize,
    /// How it is turned out of its movement, as an axis with a length, seen from the model.
    turn: Vec3,
    spin: Vec3,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Hits {
    all: Vec<Bent>,
    /// Blows since the last pose: the joint, the place in the model, and a speed in m/s.
    new: Vec<(Option<usize>, Vec3, Vec3)>,
}

impl Hits {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.new.is_empty()
    }

    /// Without a joint it is the one that is nearest to the place. Without a place it is the
    /// middle of what hangs on the joint.
    pub fn hit(&mut self, joint: Option<usize>, place: Option<Vec3>, kick: Vec3) {
        if kick.is_finite() && self.new.len() < 8 {
            self.new.push((joint, place.unwrap_or(Vec3::NAN), kick));
        }
    }

    fn begin(&mut self, motions: &Motions, pose: &[Spot]) {
        for (joint, place, kick) in std::mem::take(&mut self.new) {
            let end = |joint: usize| {
                let at = spot(pose, motions, joint);
                let end = motions.flesh.get(joint).map_or(Vec3::ZERO, |f| f.end);
                [
                    at.translation,
                    at.translation + at.rotation * (end * at.scale),
                ]
            };
            let is_solid = |j: &usize| motions.flesh.get(*j).is_some_and(|f| f.thick > 0.0);
            let nearest = || {
                let far = |joint: usize| {
                    let [from, to] = end(joint);
                    let way = to - from;
                    let part = (place - from).dot(way) / way.length_squared().max(1e-12);
                    (from + way * part.clamp(0.0, 1.0)).distance(place)
                };
                let all = (0..motions.joints.len()).filter(is_solid);
                all.map(|j| (j, far(j))).min_by(|a, b| a.1.total_cmp(&b.1))
            };
            let Some(joint) = joint.or_else(|| Some(nearest()?.0)) else {
                continue;
            };
            let place = if place.is_finite() {
                place
            } else {
                let [from, to] = end(joint);
                (from + to) * 0.5
            };
            let mut share = 1.0;
            let mut next = Some(joint);
            for _ in 0..=ABOVE {
                let Some(at) = next else { break };
                // What carries the whole body stays, or the feet would swing.
                let carries = match motions.build.hips {
                    Some(hips) => at <= hips,
                    None => motions.under(at).len() * 4 > motions.joints.len() * 3,
                };
                if carries && at != joint {
                    break;
                }
                let way = place - spot(pose, motions, at).translation;
                // As if it were a little longer, so that a blow near the joint is not endless.
                let round = 0.2 * motions.size();
                let spin = way.cross(kick) / (way.length_squared() + round * round) * share;
                let own = self.all.iter().position(|b| b.joint == at);
                let own = own.unwrap_or_else(|| {
                    self.all.push(Bent {
                        joint: at,
                        turn: Vec3::ZERO,
                        spin: Vec3::ZERO,
                    });
                    self.all.len() - 1
                });
                let own = &mut self.all[own];
                own.spin = (own.spin + spin).clamp_length_max(FASTEST);
                share *= 0.7;
                next = motions.joints[at].parent;
            }
        }
        // Those above come first.
        self.all.sort_unstable_by_key(|b| b.joint);
    }

    pub fn apply(&mut self, motions: &Motions, pose: &mut [Spot], tick: f32) {
        if self.is_empty() {
            return;
        }
        if !self.new.is_empty() {
            self.begin(motions, pose);
        }
        let holds = 1.0 + tick * (2.0 * BACK * BRAKE + tick * BACK * BACK);
        for bent in &mut self.all {
            bent.spin = (bent.spin - bent.turn * (tick * BACK * BACK)) / holds;
            bent.turn = (bent.turn + bent.spin * tick).clamp_length_max(FURTHEST);
            let now = spot(pose, motions, bent.joint).rotation;
            let turn = Quat::from_scaled_axis(bent.turn);
            set_turn(pose, motions, bent.joint, turn * now);
        }
        let moves = |b: &Bent| b.turn.length_squared() > 1e-6 || b.spin.length_squared() > 1e-4;
        self.all.retain(moves);
    }
}
