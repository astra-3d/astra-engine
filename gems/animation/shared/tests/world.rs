//! Feet, eyes and hands find what is around them, on a server too.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use ae_gem_animation::{
    ANIMATION, AnimationGem, Animator, Falls, Figure, Goal, HELD, Held, Motions, Spot, seconds,
};
use ae_gem_physics::{Character, Collider, Physics, PhysicsGem, Shape, Velocity};
use astra_engine::prelude::*;
use astra_engine::scene::{Part, Place, SHAPE, SceneFile, SceneFileGem, Value, show};

fn folder() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../crates/ae-editor/examples/project")
}

fn motions() -> Arc<Motions> {
    static FILE: OnceLock<Arc<Motions>> = OnceLock::new();
    let read = || Arc::new(Motions::read(folder().join("models/mannequin.glb")).unwrap());
    Arc::clone(FILE.get_or_init(read))
}

struct Stage {
    app: App,
    who: Entity,
}

impl Stage {
    /// Somebody who stands, and the ground.
    fn new(ground: &[(Vec3, Vec3, Quat)], turn: Quat) -> Self {
        let mut app = App::new();
        app.add_gem(PhysicsGem)
            .add_gem(AnimationGem)
            .set_tick_rate(TickRate::new(60).unwrap());
        app.run_ticks(0).unwrap();
        for &(middle, size, turn) in ground {
            let mut place = Transform::at(middle);
            place.rotation = turn;
            app.world_mut()
                .spawn((Collider::new(Shape::Box(size)), place));
        }
        let mut place = Transform::at(Vec3::ZERO);
        place.rotation = turn;
        let mut animator = Animator::new(motions(), 0.0);
        animator.repeat(motions().find("Idle").unwrap(), 0.0, 1.0, 0.0);
        let figure = Figure::over(motions());
        let who = app.world_mut().spawn((animator, figure, place)).id();
        Self { app, who }
    }

    fn figure(&mut self) -> Mut<'_, Figure> {
        self.app.world_mut().get_mut::<Figure>(self.who).unwrap()
    }

    fn play(&mut self, seconds: f32) {
        let ticks = (seconds * 60.0).round() as u64;
        self.app.run_ticks(ticks).unwrap();
    }

    fn place(&self) -> Vec3 {
        self.app
            .world()
            .get::<Transform>(self.who)
            .unwrap()
            .translation
    }

    /// All joints as seen from the model.
    fn pose(&mut self) -> Vec<Spot> {
        let mut spots = Vec::new();
        self.figure().pose(&mut spots);
        spots
    }

    /// Where a joint is without the world.
    fn plain(&self, name: &str) -> Vec3 {
        let now = seconds(self.app.world().resource::<TickTime>());
        let mut spots = Vec::new();
        let animator = self.app.world().get::<Animator>(self.who).unwrap();
        animator.pose(now, &mut spots);
        spots[motions().joint(name).unwrap()].translation
    }

    fn joint(&mut self, name: &str) -> Spot {
        let joint = motions().joint(name).unwrap_or_else(|| panic!("no {name}"));
        self.pose()[joint]
    }
}

const FLAT: (Vec3, Vec3, Quat) = (
    Vec3::new(0.0, -0.5, 0.0),
    Vec3::new(20.0, 1.0, 20.0),
    Quat::IDENTITY,
);

#[test]
fn the_mannequin_is_known_as_a_person() {
    let motions = motions();
    assert!(motions.build.is_person(), "{:?}", motions.build);
    for (name, is) in [
        ("left hand", "DEF-hand.L"),
        ("Right Arm", "DEF-upper_arm.R"),
        ("upper body", "DEF-spine.001"),
        ("chest", "DEF-spine.003"),
        ("right foot", "DEF-foot.R"),
        ("head", "DEF-head"),
        ("DEF-shin.L", "DEF-shin.L"),
    ] {
        assert_eq!(motions.joints[motions.joint(name).unwrap()].name, is);
    }
    assert_eq!(motions.joint("left ear"), None);
}

#[test]
fn feet_stand_on_a_slope_and_on_a_step() {
    let flat = {
        let mut stage = Stage::new(&[FLAT], Quat::IDENTITY);
        assert!(stage.figure().set_feet(true));
        stage.play(0.5);
        // Flat ground changes nothing.
        ["left foot", "right foot"].map(|name| {
            let (foot, should) = (stage.joint(name).translation, stage.plain(name));
            assert!(foot.distance(should) < 2e-3, "{foot} {should}");
            foot
        })
    };
    // The ground rises to its right by 20 degrees.
    let tilt = Quat::from_rotation_z(20_f32.to_radians());
    let slope = (tilt * Vec3::NEG_Y * 0.5, Vec3::new(20.0, 1.0, 20.0), tilt);
    for ground in [
        vec![slope],
        vec![
            FLAT,
            (Vec3::X * 5.0, Vec3::new(10.0, 0.4, 20.0), Quat::IDENTITY),
        ],
    ] {
        let is_step = ground.len() == 2;
        let mut stage = Stage::new(&ground, Quat::IDENTITY);
        stage.figure().set_feet(true);
        stage.play(0.5);
        for (name, flat) in ["left foot", "right foot"].into_iter().zip(flat) {
            let foot = stage.joint(name).translation;
            let under = |x: f32| {
                if is_step {
                    if x > 0.0 { 0.2 } else { 0.0 }
                } else {
                    x * 20_f32.to_radians().tan()
                }
            };
            let high = foot.y - under(foot.x);
            assert!((high - flat.y).abs() < 0.02, "{name}: {high} {}", flat.y);
        }
    }
}

#[test]
fn feet_in_the_air_do_not_look_for_the_ground() {
    let far = (Vec3::Y * -1.2, Vec3::new(20.0, 1.0, 20.0), Quat::IDENTITY);
    let mut stage = Stage::new(&[far], Quat::IDENTITY);
    stage.figure().set_feet(true);
    stage.play(0.5);
    let (foot, should) = (
        stage.joint("left foot").translation,
        stage.plain("left foot"),
    );
    assert!(foot.distance(should) < 2e-3, "{foot} {should}");
}

/// Where the face points.
fn face(stage: &mut Stage) -> Vec3 {
    let mut rest: Vec<Spot> = motions().joints.iter().map(|j| j.rest).collect();
    motions().stand(&mut rest);
    let back = rest[motions().joint("head").unwrap()].rotation.inverse();
    stage.joint("head").rotation * back * Vec3::NEG_Z
}

#[test]
fn a_head_turns_to_what_it_looks_at() {
    let mut stage = Stage::new(&[FLAT], Quat::from_rotation_y(0.5));
    let thing = Transform::at(Quat::from_rotation_y(0.5) * Vec3::new(3.0, 1.5, -4.0));
    let thing = stage.app.world_mut().spawn(thing).id();
    assert!(stage.figure().look_at(Some(thing.into())));
    stage.play(1.5);
    let head = stage.joint("head").translation;
    let to = (Vec3::new(3.0, 1.5, -4.0) - head).normalize();
    assert!(
        face(&mut stage).dot(to) > 0.995,
        "{} {to}",
        face(&mut stage)
    );
    // Nobody looks behind, and nobody turns the head all the way round.
    let behind = Position::new(Sector::ORIGIN, Quat::from_rotation_y(0.5) * Vec3::Z * 5.0);
    stage.figure().look_at(Some(behind.into()));
    stage.play(2.0);
    assert!(face(&mut stage).z < -0.9);
    stage.figure().look_at(None);
    stage.play(2.0);
    assert!(stage.app.world().get::<Figure>(stage.who).is_none());
}

#[test]
fn a_hand_reaches_and_comes_back() {
    let mut stage = Stage::new(&[FLAT], Quat::IDENTITY);
    let place = Vec3::new(0.3, 1.2, -0.25);
    let goal = Goal::from(Position::new(Sector::ORIGIN, place));
    assert!(!stage.figure().reach("head", Some(goal)));
    assert!(stage.figure().reach("right hand", Some(goal)));
    let mut before = stage.joint("right hand").translation;
    let mut most = 0.0_f32;
    for _ in 0..60 {
        stage.play(1.0 / 60.0);
        let now = stage.joint("right hand").translation;
        // The first tick comes from the file.
        if most > 0.0 || now.distance(before) < 0.2 {
            most = most.max(now.distance(before));
        }
        before = now;
    }
    assert!(before.distance(place) < 0.01, "{before}");
    assert!(most < 0.12, "{most}");
    stage.figure().reach("right hand", None);
    stage.play(0.5);
    // It is one of the crowd again.
    assert!(stage.app.world().get::<Figure>(stage.who).is_none());
}

#[test]
fn a_sword_goes_with_the_hand_of_a_scene() {
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(PhysicsGem)
        .add_gem(AnimationGem)
        .set_tick_rate(TickRate::new(60).unwrap());
    app.run_ticks(0).unwrap();
    let text = |text: &str| Value::Text(text.into());
    let mut scene = SceneFile::default();
    let shape = Part::new(SHAPE)
        .with("form", text("Model"))
        .with("model", text("models/mannequin.glb"));
    let motion = Part::new(ANIMATION)
        .with("does", text("One movement"))
        .with("motion", text("Sword_Attack"));
    let one = scene.add("One", None, vec![shape, motion]);
    scene.get_mut(one).unwrap().place = Place::at([5.0, 0.0, 2.0]);
    let sword = scene.add("Sword", Some(one), vec![Part::new(HELD)]);
    // It is put to where the hand is in the file.
    let mut rest: Vec<Spot> = motions().joints.iter().map(|j| j.rest).collect();
    motions().stand(&mut rest);
    let hand = rest[motions().joint("right hand").unwrap()].translation;
    scene.get_mut(sword).unwrap().place = Place::at(hand.into());
    show(app.world_mut(), &scene, &folder());
    let mut far = 0.0_f32;
    for _ in 0..40 {
        app.run_ticks(1).unwrap();
        let world = app.world_mut();
        let mut all = world.query::<(&Transform, &Held)>();
        let Some((place, held)) = all.iter(world).next() else {
            continue;
        };
        let (place, held) = (place.translation, *held);
        let animator = world.get::<Animator>(held.by).unwrap();
        let now = seconds(world.resource::<TickTime>());
        let mut spots = Vec::new();
        animator.pose(now, &mut spots);
        let hand = spots[held.joint].translation + Vec3::new(5.0, 0.0, 2.0);
        assert!(place.distance(hand) < 1e-3, "{place} {hand}");
        far = far.max(place.distance(Vec3::new(5.0, 0.0, 2.0) + Vec3::Y));
    }
    assert!(far > 0.3, "{far}");
}

#[test]
fn who_lies_still_costs_nothing_and_can_be_pushed() {
    let mut stage = Stage::new(&[FLAT], Quat::IDENTITY);
    let falls = Falls::new(Vec3::X * 3.0);
    stage.app.world_mut().entity_mut(stage.who).insert(falls);
    stage.play(1.0);
    rests(&mut stage.app, stage.who);
    stage.play(1.0);
    let awake = |stage: &Stage| stage.app.world().resource::<Physics>().awake();
    assert_eq!(awake(&stage), 0);
    let place = stage.place();
    let world = stage.app.world_mut();
    let chest = world.get::<Falls>(stage.who).unwrap().bodies().nth(1);
    world.get_mut::<Velocity>(chest.unwrap()).unwrap().linear = Vec3::new(6.0, 3.0, 0.0);
    stage.play(0.5);
    assert!(awake(&stage) > 0);
    assert!(stage.place().distance(place) > 0.3);
}

/// Waits until somebody lies still. How long that takes differs between machines, as each rounds
/// in its own way.
fn rests(app: &mut App, who: Entity) {
    let is_at_rest = |app: &App| app.world().get::<Falls>(who).unwrap().is_at_rest();
    for _ in 0..720 {
        if is_at_rest(app) {
            return;
        }
        app.run_ticks(1).unwrap();
    }
    panic!("it still moves");
}

#[test]
fn everybody_lies_still_in_the_end() {
    // Among 150 falls these had a hand under the body that trembled for good, or a leg that sank
    // slowly until the body jumped.
    for i in [2, 9, 28, 41, 45, 48, 70, 85, 91, 119, 128, 133] {
        let odd = i as f32 * 0.7;
        let kick = Vec3::new(odd.sin(), 0.1 * (i % 5) as f32, odd.cos());
        let mut stage = Stage::new(&[FLAT], Quat::from_rotation_y(1.0));
        stage.figure().set_feet(true);
        stage.play(0.3 + 0.01 * i as f32);
        let falls = Falls::new(kick * (1.0 + (i % 7) as f32));
        stage.app.world_mut().entity_mut(stage.who).insert(falls);
        stage.play(1.0);
        rests(&mut stage.app, stage.who);
        // And then nothing is seen to tremble.
        stage.play(1.0);
        let before = stage.pose();
        for _ in 0..30 {
            stage.play(1.0 / 60.0);
            let now = stage.pose();
            let ways = now.iter().zip(&before);
            let far = ways.map(|(a, b)| a.translation.distance(b.translation));
            let far = far.fold(0.0, f32::max);
            assert!(far < 0.05, "{i} {far}");
        }
    }
}

#[test]
fn somebody_falls_lies_and_gets_up() {
    let mut stage = Stage::new(&[FLAT], Quat::from_rotation_y(1.0));
    stage.figure().set_feet(true);
    stage.play(0.3);
    let who = stage.who;
    stage
        .app
        .world_mut()
        .entity_mut(who)
        .insert(Falls::new(Vec3::X * 2.5));
    let lengths = |spots: &[Spot]| {
        let build = &motions().build;
        [build.legs[0], build.arms[1]].map(|limb| {
            let limb = limb.unwrap();
            let far = |a: usize, b: usize| spots[a].translation.distance(spots[b].translation);
            [far(limb.upper, limb.lower), far(limb.lower, limb.end)]
        })
    };
    let should = lengths(&stage.pose());
    let mut before = stage.pose();
    let mut most = 0.0_f32;
    let mut lowest = f32::MAX;
    for _ in 0..240 {
        let from = stage.place();
        stage.play(1.0 / 60.0);
        let now = stage.pose();
        let moved = Quat::from_rotation_y(-1.0) * (stage.place() - from);
        let ways = now.iter().zip(&before);
        let ways = ways.map(|(a, b)| (a.translation + moved).distance(b.translation));
        most = ways.fold(most, f32::max);
        let is = lengths(&now);
        let bones = std::iter::zip(is.as_flattened(), should.as_flattened());
        for (is, should) in bones.map(|(a, b)| (*a, *b)) {
            assert!((is - should).abs() < 1e-3, "{is} {should}");
        }
        lowest = now.iter().fold(lowest, |low, s| low.min(s.translation.y));
        before = now;
    }
    // Nothing jumps, and nobody falls through the ground.
    assert!(most < 0.25, "{most}");
    assert!(lowest > -0.12, "{lowest}");
    let [hips, head] = ["hips", "head"].map(|j| stage.joint(j).translation);
    assert!(hips.y < 0.4 && head.y < 0.6, "{hips} {head}");
    // The entity has come along.
    assert!(stage.place().x > 0.3, "{}", stage.place());
    assert!(hips.with_y(0.0).length() < 0.05, "{hips}");
    rests(&mut stage.app, who);
    before = stage.pose();
    let falls = stage.app.world().get::<Falls>(who).unwrap();
    assert_eq!(falls.bodies().count(), 11);
    // Up again, without a jump.
    let mut falls = stage.app.world_mut().get_mut::<Falls>(who).unwrap();
    falls.get_up(1.0);
    let mut most = 0.0_f32;
    for _ in 0..90 {
        stage.play(1.0 / 60.0);
        let now = stage.pose();
        let ways = now.iter().zip(&before);
        let ways = ways.map(|(a, b)| a.translation.distance(b.translation));
        most = ways.fold(most, f32::max);
        before = now;
    }
    // A hand has far to go from the ground. A jump would be several times as long.
    assert!(most < 0.13, "{most}");
    assert!(stage.joint("head").translation.y > 1.4);
    let world = stage.app.world_mut();
    assert_eq!(
        world.query::<&ae_gem_physics::Body>().iter(world).count(),
        0
    );
}

#[test]
fn a_character_comes_along_with_the_model_that_falls_in_it() {
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(PhysicsGem)
        .add_gem(AnimationGem)
        .set_tick_rate(TickRate::new(60).unwrap());
    app.run_ticks(0).unwrap();
    app.world_mut()
        .spawn((Collider::new(Shape::Box(FLAT.1)), Transform::at(FLAT.0)));
    let text = |text: &str| Value::Text(text.into());
    let mut scene = SceneFile::default();
    let parts = vec![
        Part::new("character"),
        Part::new("collider").with("form", text("Capsule")),
    ];
    let player = scene.add("Player", None, parts);
    scene.get_mut(player).unwrap().place = Place::at([0.0, 0.95, 0.0]);
    let shape = Part::new(SHAPE)
        .with("form", text("Model"))
        .with("model", text("models/mannequin.glb"));
    let motion = Part::new(ANIMATION)
        .with("does", text("What a graph says"))
        .with("graph", text("graphs/hero.agraph"));
    let body = scene.add("Body", Some(player), vec![shape, motion]);
    scene.get_mut(body).unwrap().place = Place::at([0.0, -0.9, 0.0]);
    show(app.world_mut(), &scene, &folder());
    app.run_ticks(30).unwrap();
    let world = app.world_mut();
    let body = world.query_filtered::<Entity, With<Figure>>();
    let body = { body }.single(world).unwrap();
    let player = world.query_filtered::<Entity, With<Character>>();
    let player = { player }.single(world).unwrap();
    world.entity_mut(body).insert(Falls::new(Vec3::X * 4.0));
    app.run_ticks(240).unwrap();
    rests(&mut app, body);
    let world = app.world_mut();
    assert!(world.get::<Character>(player).is_none());
    let place = |world: &World, entity| world.get::<Transform>(entity).unwrap().translation;
    let (outer, inner) = (place(world, player), place(world, body));
    assert!(outer.x > 0.5, "{outer}");
    // The model is still where it was in its character, and the hips are in both.
    let within = inner - outer;
    assert!(within.with_y(0.0).length() < 0.01, "{within}");
    let mut spots = Vec::new();
    let figure = world.get::<Figure>(body).unwrap();
    figure.pose(&mut spots);
    let hips = spots[motions().joint("hips").unwrap()].translation;
    assert!(hips.with_y(0.0).length() < 0.05, "{hips}");
    let mut falls = world.get_mut::<Falls>(body).unwrap();
    assert!(falls.is_at_rest());
    falls.get_up(1.0);
    app.run_ticks(90).unwrap();
    let world = app.world_mut();
    // It walks again, on the ground.
    assert!(world.get::<Character>(player).is_some());
    assert!(world.get::<Collider>(player).is_some());
    let now = place(world, player);
    assert!(now.distance(outer) < 0.2, "{now} {outer}");
}

#[test]
fn a_foot_reaches_and_a_hand_is_turned_with_a_thing() {
    let mut stage = Stage::new(&[FLAT], Quat::from_rotation_y(1.0));
    let mut place = Transform::at(Vec3::new(-0.3, 1.2, -0.3));
    place.rotation = Quat::from_rotation_x(0.7);
    let thing = stage.app.world_mut().spawn(place).id();
    let turn = Quat::from_rotation_z(0.4);
    let mut figure = stage.figure();
    assert!(figure.reach_turned("left hand", Some(thing.into()), Some(turn)));
    let pedal = Position::new(Sector::default(), Vec3::new(-0.2, 0.35, -0.35));
    assert!(figure.reach("right foot", Some(pedal.into())));
    stage.play(0.6);
    let own = Quat::from_rotation_y(1.0);
    let hand = stage.joint("left hand");
    let should = place.rotation * turn;
    assert!((own * hand.rotation).angle_between(should) < 0.02);
    let foot = own * stage.joint("right foot").translation;
    assert!(foot.distance(pedal.local) < 0.03, "{foot}");
}
