//! Left becomes right: a blow with one hand is also one with the other.

use astra_engine::prelude::*;

use crate::build::words;
use crate::{Joint, Spot};

/// What a joint needs to do what the one on the other side does.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Side {
    /// The joint on the other side, or itself.
    other: usize,
    /// Turns that lead from the axes of one joint to those of the other one, before and after
    /// the turn of the movement.
    before: Quat,
    after: Quat,
    /// Where both are at rest, seen from the joint above.
    from: Vec3,
    to: Vec3,
}

/// All joints of a skeleton, seen in a mirror that stands between left and right.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Mirror(Vec<Side>);

fn flipped(turn: Quat) -> Quat {
    Quat::from_xyzw(turn.x, -turn.y, -turn.z, turn.w)
}

fn flip(way: Vec3) -> Vec3 {
    Vec3::new(-way.x, way.y, way.z)
}

/// The words of a name with left and right changed, or none if it has no side.
fn other_name(name: &str) -> Option<Vec<String>> {
    let mut words = words(name);
    let mut has_side = false;
    for word in &mut words {
        let other = match word.as_str() {
            "l" => "r",
            "r" => "l",
            "left" => "right",
            "right" => "left",
            _ => continue,
        };
        other.clone_into(word);
        has_side = true;
    }
    has_side.then_some(words)
}

impl Mirror {
    /// `stands` is the model at rest, seen from itself.
    pub fn new(joints: &[Joint], stands: &[Spot]) -> Self {
        let names: Vec<Vec<String>> = joints.iter().map(|j| words(&j.name)).collect();
        let others: Vec<usize> = joints
            .iter()
            .enumerate()
            .map(|(i, joint)| {
                let other = other_name(&joint.name);
                let found = other.and_then(|other| names.iter().position(|n| *n == other));
                found.unwrap_or(i)
            })
            .collect();
        let above = |joint: usize| {
            let above = joints[joint].parent;
            above.map_or(Quat::IDENTITY, |a| stands[a].rotation)
        };
        let sides = others.iter().enumerate().map(|(joint, &other)| {
            // Only if they hang on two joints that are each other's too.
            let fits = |a: Option<usize>, b: Option<usize>| match (a, b) {
                (Some(a), Some(b)) => others[a] == b,
                (a, b) => a == b,
            };
            let other = if fits(joints[joint].parent, joints[other].parent) {
                other
            } else {
                joint
            };
            Side {
                other,
                before: (above(joint).inverse() * flipped(above(other))).normalize(),
                after: (flipped(stands[other].rotation).inverse() * stands[joint].rotation)
                    .normalize(),
                from: joints[other].rest.translation,
                to: joints[joint].rest.translation,
            }
        });
        Self(sides.collect())
    }

    /// The joint on the other side.
    pub fn other(&self, joint: usize) -> usize {
        self.0.get(joint).map_or(joint, |s| s.other)
    }

    /// The spot of a joint in the mirror, from that of the [other](Self::other) one.
    pub fn spot(&self, joint: usize, spot: Spot) -> Spot {
        let Some(side) = self.0.get(joint) else {
            return spot;
        };
        Spot {
            rotation: (side.before * flipped(spot.rotation) * side.after).normalize(),
            translation: side.to + side.before * flip(spot.translation - side.from),
            scale: spot.scale,
        }
    }
}
