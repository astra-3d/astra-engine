//! Movements go from one body to another, and stay what they are when they are packed.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ae_gem_animation::{Joint, Motions, MotionsError, Spot};
use astra_engine::prelude::*;

fn file(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    folder
        .join("../../../crates/ae-editor/examples/project/models")
        .join(name)
}

fn mannequin() -> &'static Motions {
    static FILE: OnceLock<Motions> = OnceLock::new();
    FILE.get_or_init(|| Motions::read(file("mannequin.glb")).unwrap())
}

/// A short knight with a large head, and joints with other names, who has learned everything.
fn knight() -> &'static Motions {
    static FILE: OnceLock<Motions> = OnceLock::new();
    FILE.get_or_init(|| {
        let mut knight = Motions::read(file("knight.glb")).unwrap();
        knight.borrow_file(&file("mannequin.glb")).unwrap();
        knight
    })
}

fn pose(motions: &Motions, name: &str, part: f32) -> Vec<Spot> {
    let mut pose = Vec::new();
    let motion = motions.find(name).unwrap_or_else(|| panic!("{name}"));
    motions.sample(motion, part, &mut pose);
    motions.stand(&mut pose);
    pose
}

/// How long a leg is.
fn leg(motions: &Motions) -> f32 {
    let mut rest: Vec<_> = motions.joints.iter().map(|j| j.rest).collect();
    motions.stand(&mut rest);
    let leg = motions.build.legs[0].unwrap();
    let [a, b, c] = [leg.upper, leg.lower, leg.end].map(|j| rest[j].translation);
    a.distance(b) + b.distance(c)
}

#[test]
fn names_find_the_own_ones_first() {
    let knight = knight();
    let own = knight.find("Idle").unwrap();
    assert_eq!(knight.all[own].from, "");
    let lent = knight.find("mannequin:Idle").unwrap();
    assert_eq!(knight.all[lent].from, "mannequin");
    assert_eq!(
        knight.find("Sword_Attack"),
        knight.find("mannequin:sword_attack")
    );
    assert_eq!(knight.find("knight:Sword_Attack"), None);
}

#[test]
fn limbs_point_to_where_those_of_the_other_one_point() {
    let (from, to) = (mannequin(), knight());
    for name in ["Walk", "Sprint", "Dance", "Sword_Attack", "Sitting_Idle"] {
        for step in 0..8 {
            let part = step as f32 / 8.0;
            let (a, b) = (
                pose(from, name, part),
                pose(to, &format!("mannequin:{name}"), part),
            );
            let way = |motions: &Motions, pose: &[Spot], arm: bool, side: usize| {
                let build = &motions.build;
                let limb = if arm { build.arms } else { build.legs }[side].unwrap();
                let [top, middle, end] =
                    [limb.upper, limb.lower, limb.end].map(|j| pose[j].translation);
                [(middle - top).normalize(), (end - middle).normalize()]
            };
            for side in 0..2 {
                // Two hands on a sword come together, so arms are free to differ there.
                let arms = name != "Sword_Attack";
                let limbs = [(true, 0.9), (false, 0.7)];
                for (arm, near) in limbs.into_iter().filter(|l| arms || !l.0) {
                    let ways = way(from, &a, arm, side);
                    for (a, b) in std::iter::zip(ways, way(to, &b, arm, side)) {
                        let same = a.dot(b);
                        assert!(same > near, "{name} {part} arm {arm} {side}: {same}");
                    }
                }
            }
            let turned = |motions: &Motions, pose: &[Spot]| {
                let mut rest: Vec<_> = motions.joints.iter().map(|j| j.rest).collect();
                motions.stand(&mut rest);
                let head = motions.build.head.unwrap();
                pose[head].rotation * rest[head].rotation.inverse()
            };
            let gap = turned(from, &a).angle_between(turned(to, &b));
            assert!(gap < 0.02, "the head of {name}: {gap}");
        }
    }
}

/// How far the foot that holds the body slides over the ground, as a part of the speed. It is the
/// middle over the whole movement.
fn slides(motions: &Motions, name: &str) -> f32 {
    let motion = &motions.all[motions.find(name).unwrap()];
    assert!(motion.ground_speed > 0.2, "{name} {}", motion.ground_speed);
    let build = &motions.build;
    let points = [0, 1].map(|i| [build.legs[i].unwrap().end, build.toes[i].unwrap()]);
    let points = points.as_flattened();
    let steps = 40;
    let poses: Vec<_> = (0..=steps)
        .map(|step| pose(motions, name, step as f32 / steps as f32))
        .collect();
    let each = motion.length / steps as f32;
    let mut all: Vec<f32> = poses
        .windows(2)
        .map(|pair| {
            let speed = |&joint: &usize| {
                let way = pair[1][joint].translation - pair[0][joint].translation;
                let ground = Vec3::Z * motion.ground_speed;
                (way.with_y(0.0) / each - ground).length() / motion.ground_speed
            };
            points.iter().map(speed).fold(f32::INFINITY, f32::min)
        })
        .collect();
    all.sort_by(f32::total_cmp);
    all[all.len() / 2]
}

#[test]
fn feet_that_stand_do_not_slide() {
    let (from, to) = (mannequin(), knight());
    let much = leg(to) / leg(from);
    for name in ["Walk", "Jog_Fwd", "Sprint"] {
        let lent = format!("mannequin:{name}");
        let [a, b] =
            [(from, name), (to, &*lent)].map(|(m, name)| m.all[m.find(name).unwrap()].ground_speed);
        assert!(
            (b / (a * much) - 1.0).abs() < 1e-3,
            "{name}: {a} {b} {much}"
        );
        let [a, b] = [slides(from, name), slides(to, &lent)];
        println!("{name} slides {a} and lent {b}");
        assert!(b < a + 0.08, "{name}: {a} {b}");
    }
    // Who stands has both feet where they are.
    let name = "mannequin:Idle";
    let feet = to.build.legs.map(|l| l.unwrap().end);
    let first = pose(to, name, 0.0);
    for step in 1..20 {
        let now = pose(to, name, step as f32 / 20.0);
        for foot in feet {
            let gap = now[foot].translation.distance(first[foot].translation);
            assert!(gap < 0.006, "{step} {gap}");
        }
    }
}

#[test]
fn a_roll_goes_as_far_as_the_legs_are_long() {
    let (from, to) = (mannequin(), knight());
    let far = |m: &Motions, name: &str| {
        let hips = m.build.hips.unwrap();
        let [a, b] = [0.0, 1.0].map(|part| pose(m, name, part)[hips].translation);
        (b - a).with_y(0.0)
    };
    let (a, b) = (far(from, "Roll_RM"), far(to, "mannequin:Roll_RM"));
    assert!(a.z < -1.0, "{a}");
    assert!((b - a * leg(to) / leg(from)).length() < 0.05, "{a} {b}");
    // The joint above the hips carries the body, as it does in the other file.
    let motion = &to.all[to.find("mannequin:Roll_RM").unwrap()];
    assert_eq!(motion.root, to.joints[to.build.hips.unwrap()].parent);
}

#[test]
fn it_works_in_the_other_direction_too() {
    let mut tall = mannequin().clone();
    let knight = Motions::read(file("knight.glb")).unwrap();
    tall.borrow(&knight, "knight").unwrap();
    let [a, b] = [
        slides(&knight, "Walking_A"),
        slides(&tall, "knight:Walking_A"),
    ];
    println!("Walking_A slides {a} and lent {b}");
    assert!(b < a + 0.08, "{a} {b}");
}

#[test]
fn an_animal_only_takes_from_its_like() {
    let joint = |(node, (name, parent)): (usize, (&str, Option<usize>))| Joint {
        name: name.to_owned(),
        node,
        parent,
        rest: Spot {
            translation: Vec3::Y,
            ..Spot::IDENTITY
        },
    };
    let mut fish = Motions::default();
    let joints = [("Body", None), ("Fin", Some(0)), ("Tail", Some(0))];
    fish.joints = joints.into_iter().enumerate().map(joint).collect();
    let error = fish.clone().borrow(mannequin(), "mannequin");
    assert!(matches!(error, Err(MotionsError::Unlike)));
    let mut large = fish.clone();
    large.joints[1].rest.translation *= 2.0;
    assert!(large.borrow(&fish, "fish").is_ok());
}

#[test]
fn packed_movements_are_small() {
    let motions = mannequin();
    let packed: usize = motions.all.iter().map(|m| m.bytes()).sum();
    let seconds: f32 = motions.all.iter().map(|m| m.length).sum();
    let plain = seconds * 30.0 * (motions.joints.len() * size_of::<Spot>()) as f32;
    println!(
        "{} KB instead of {} KB",
        packed / 1024,
        plain as usize / 1024
    );
    assert!((packed as f32) < plain * 0.2, "{packed} {plain}");
}
