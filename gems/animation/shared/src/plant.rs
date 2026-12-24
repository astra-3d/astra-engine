//! Feet that stay where they stand, for movements that choose themselves.
//!
//! A chosen movement never goes exactly as fast as the character does, and a soft change moves
//! the feet as well. So a foot that stands is held at its place in the world. When it is lifted
//! or is too far from where the movement has it, it comes back softly.

use astra_engine::prelude::*;

use crate::touch::{Around, bring, spot};
use crate::{Motions, Spot};

/// How far a foot may be from its place in the movement, as a part of the length of the leg.
const FAR: f32 = 0.2;
/// How fast it comes back, in ways per second.
const BACK: f32 = 11.0;
/// A foot that is still faster than this, in metres per second, has not come to its place yet: the
/// movement may say that it stands, but the pose is still on the way there.
const SLOW: f32 = 0.7;

#[derive(Clone, Copy, Debug, Default)]
struct Plant {
    /// Where it is held.
    held: Option<Position>,
    /// How far it is from its place in the movement, seen from the model.
    gap: Vec3,
    /// It was too far away, and is not held again before it has come back.
    is_off: bool,
    /// Where the movement had it last.
    last: Option<Position>,
}

/// Both feet.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Plants([Plant; 2]);

impl Plants {
    /// Changes a pose. `stands` says which feet stand in the movement, and None lets go of both.
    pub fn apply(
        &mut self,
        motions: &Motions,
        pose: &mut [Spot],
        stands: Option<[bool; 2]>,
        around: &Around<'_>,
    ) {
        let [Some(left), Some(right)] = motions.build.legs else {
            return;
        };
        if around.transform.scale.abs().min_element() < 1e-4 {
            return;
        }
        for (i, (plant, leg)) in self.0.iter_mut().zip([left, right]).enumerate() {
            let is_down = stands.is_some_and(|s| s[i]);
            if !is_down {
                (plant.held, plant.is_off) = (None, false);
                if stands.is_none() {
                    plant.last = None;
                }
                if stands.is_none() && plant.gap.length_squared() < 1e-8 {
                    plant.gap = Vec3::ZERO;
                    continue;
                }
            }
            let [hip, knee, foot] =
                [leg.upper, leg.lower, leg.end].map(|j| spot(pose, motions, j).translation);
            let place = around.outside(foot);
            let way = plant.last.replace(place).map(|last| place - last);
            let speed = way.map_or(f32::MAX, |w| w.with_y(0.0).length() / around.tick);
            let is_slow = speed < SLOW * around.transform.scale.y.abs();
            let most = (hip.distance(knee) + knee.distance(foot)) * FAR;
            if let Some(held) = plant.held {
                let gap = (around.inside(held) - foot).with_y(0.0);
                if gap.length() > most {
                    (plant.held, plant.is_off) = (None, true);
                } else {
                    plant.gap = gap;
                }
            }
            if plant.held.is_none() {
                plant.gap *= 1.0 - around.ease(BACK);
                if plant.gap.length_squared() < 1e-8 {
                    plant.gap = Vec3::ZERO;
                }
                plant.is_off &= plant.gap.length() > most * 0.2;
                if is_down && is_slow && !plant.is_off {
                    plant.held = Some(around.outside(foot + plant.gap));
                }
            }
            if plant.gap != Vec3::ZERO {
                bring(pose, motions, leg, foot + plant.gap, Vec3::NEG_Z);
            }
        }
    }
}
