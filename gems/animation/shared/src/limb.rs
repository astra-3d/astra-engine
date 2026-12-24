//! Arms and legs that reach for a place.

use astra_engine::prelude::*;

use crate::Spot;

/// How far a limb may stretch, or the knee would snap straight when it hardly reaches.
const STRAIGHT: f32 = 0.998;

/// How far the middle of a limb has to be from the line between its ends, as a part of its length,
/// for its side to be sure.
const ROUND: f32 = 0.04;

/// Turns an upper and a lower part of a limb so that its end comes to a place. All are seen
/// from the model: where the three joints are, and which way the middle one bends if the limb is
/// straight. Returns how much the two parts turn from how they are now.
///
/// The law of cosines gives the angles, so there is nothing to repeat and nothing that could
/// fail to come to an end.
pub(crate) fn reach([a, b, c]: [Vec3; 3], goal: Vec3, bends: Vec3) -> [Quat; 2] {
    let (upper, lower) = (a.distance(b), b.distance(c));
    let way = goal - a;
    let far = way.length();
    if upper < 1e-5 || lower < 1e-5 || far < 1e-5 {
        return [Quat::IDENTITY; 2];
    }
    let near = (upper - lower).abs() * 1.001 + 1e-4;
    let far = far.clamp(near, ((upper + lower) * STRAIGHT).max(near));
    let ahead = way.normalize();
    // The middle joint stays on the side on which it is.
    let line = (c - a).normalize_or(ahead);
    let side = (b - a) - line * (b - a).dot(line);
    // The side goes along when the whole limb turns. The straighter the limb is, the less it says
    // about the side, and the more counts what is usual, or a knee would jump from one side to the
    // other.
    let straight = 1.0 - side.length() / ((upper + lower) * ROUND);
    let bends = (bends - ahead * bends.dot(ahead)).normalize_or_zero();
    let side = Quat::from_rotation_arc(line, ahead) * side
        + bends * (upper + lower) * ROUND * straight.max(0.0);
    let side = side - ahead * side.dot(ahead);
    let side = side
        .try_normalize()
        .unwrap_or_else(|| ahead.any_orthonormal_vector());
    let along = (upper * upper + far * far - lower * lower) / (2.0 * far);
    let out = (upper * upper - along * along).max(0.0).sqrt();
    let (middle, end) = (a + ahead * along + side * out, a + ahead * far);
    let turn = |from: Vec3, to: Vec3| {
        Quat::from_rotation_arc(from.normalize_or(ahead), to.normalize_or(ahead))
    };
    [turn(b - a, middle - a), turn(c - b, end - middle)]
}

/// The spots of a pose seen from the model, for as many joints as are asked for.
pub(crate) fn seen(pose: &[Spot], parents: impl Fn(usize) -> Option<usize>, joint: usize) -> Spot {
    let mut spot = pose[joint];
    let mut next = parents(joint);
    while let Some(parent) = next {
        spot = pose[parent].around(spot);
        next = parents(parent);
    }
    spot
}

#[cfg(test)]
mod tests {
    use super::*;

    fn end([a, b, c]: [Vec3; 3], [first, second]: [Quat; 2]) -> [Vec3; 2] {
        let middle = a + first * (b - a);
        [middle, middle + second * (c - b)]
    }

    #[test]
    fn a_limb_reaches_its_goal_and_keeps_its_length() {
        let limb = [
            Vec3::new(0.1, 1.0, 0.0),
            Vec3::new(0.1, 0.55, -0.05),
            Vec3::new(0.1, 0.1, 0.0),
        ];
        for goal in [
            Vec3::new(0.1, 0.4, 0.0),
            Vec3::new(0.3, 0.3, -0.4),
            Vec3::new(-0.2, 0.9, 0.3),
        ] {
            let [middle, there] = end(limb, reach(limb, goal, Vec3::NEG_Z));
            assert!(there.distance(goal) < 1e-3, "{there} {goal}");
            assert!((middle.distance(limb[0]) - limb[0].distance(limb[1])).abs() < 1e-4);
        }
        // What is too far away is only pointed at.
        let goal = Vec3::new(0.1, -9.0, 0.0);
        let [_, there] = end(limb, reach(limb, goal, Vec3::NEG_Z));
        assert!((there - limb[0]).normalize().dot(Vec3::NEG_Y) > 0.9999);
    }

    #[test]
    fn a_straight_leg_bends_forwards() {
        let limb = [Vec3::Y, Vec3::Y * 0.5, Vec3::ZERO];
        let [knee, foot] = end(limb, reach(limb, Vec3::Y * 0.3, Vec3::NEG_Z));
        assert!(
            knee.z < -0.2 && foot.distance(Vec3::Y * 0.3) < 1e-3,
            "{knee} {foot}"
        );
        // Nothing breaks if there is nowhere to go.
        for goal in [Vec3::Y, Vec3::Y * 1.0001] {
            assert!(
                end(limb, reach(limb, goal, Vec3::NEG_Z))
                    .iter()
                    .all(|p| p.is_finite())
            );
        }
    }
}
