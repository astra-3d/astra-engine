//! The mannequin of the example project moves.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ae_gem_animation_client::{
    ANIMATION, Act, Animated, AnimationClientGem, Animator, Figure, Gait, Goes, Graph, Happened,
    Joint, Motions, Play, count, seconds,
};
use astra_engine_client::app::FrameTime;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    Bone, Hidden, Picture, Posed, Scene, SceneBuffers, SceneGem, Screen,
};
use astra_engine_client::scene::{
    CAMERA, Part, Place, SHAPE, SceneFile, SceneFileGem, Value, show,
};

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../crates/ae-editor/examples/project")
}

fn motions() -> Motions {
    Motions::read(folder().join("models/mannequin.glb")).unwrap()
}

fn text(text: &str) -> Value {
    Value::Text(text.into())
}

fn figure() -> Vec<Part> {
    let shape = Part::new(SHAPE)
        .with("form", text("Model"))
        .with("model", text("models/mannequin.glb"));
    vec![shape, Part::new(ANIMATION).with("run", text("Jog_Fwd"))]
}

fn app(add: impl FnOnce(&mut App)) -> App {
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(SceneGem)
        .add_gem(AnimationClientGem)
        .set_tick_rate(TickRate::new(60).unwrap());
    add(&mut app);
    app
}

fn start(app: &mut App, scene: &SceneFile) {
    app.run_ticks(0).unwrap();
    show(app.world_mut(), scene, &folder());
}

fn play(app: &mut App, seconds: f32) {
    for _ in 0..(seconds * 60.0).round() as u32 {
        let frame = Duration::from_secs_f64(1.0 / 60.0);
        if app.world().contains_resource::<Gpu>() {
            app.frame(frame);
        } else {
            app.advance(frame);
            app.world_mut().run_schedule(Update);
        }
    }
}

fn entity(app: &mut App, name: &str) -> Entity {
    let mut all = app.world_mut().query::<(Entity, &Name)>();
    let found = all.iter(app.world()).find(|(_, n)| n.as_str() == name);
    found.unwrap().0
}

fn does(app: &App, entity: Entity) -> String {
    let animator = app.world().get::<Animator>(entity).unwrap();
    animator.motions().all[animator.motion()].name.clone()
}

#[test]
fn a_file_has_a_skeleton_and_movements() {
    let motions = motions();
    assert_eq!(motions.all.len(), 46);
    let name = |name: &str| motions.find(name).map(|i| motions.all[i].name.as_str());
    assert_eq!(name("walk"), Some("Walk_Loop"));
    assert_eq!(name("Sword_Attack"), Some("Sword_Attack"));
    assert_eq!(name("Wal"), None);
    // The feet tell how fast it walks.
    let speed = |name: &str| motions.all[motions.find(name).unwrap()].ground_speed;
    assert_eq!(speed("Idle"), 0.0);
    assert!((speed("Walk") - 1.05).abs() < 0.03, "{}", speed("Walk"));
    assert!((speed("Jog_Fwd") - 5.8).abs() < 0.2, "{}", speed("Jog_Fwd"));
}

script! {
    struct Runner {}
}
#[derive(Component)]
struct Way(f32);

impl Script for Runner {
    fn fixed_update(&mut self, me: &mut Me) {
        let way = me.get::<Way>().map_or(0.0, |w| w.0);
        let step = Vec3::NEG_Z * way * me.delta();
        me.set_position(me.position() + step);
    }
    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::KeyE) {
            assert!(me.animate(Act::once("punch_cross")));
            assert!(me.is_animating("Punch_Cross"));
        }
        if me.key_pressed(KeyCode::KeyX) {
            assert!(!me.animate("Fly"));
        }
        if me.key_pressed(KeyCode::KeyT) {
            assert!(me.animate("Dance"));
        }
        if me.key_pressed(KeyCode::KeyG) {
            me.walk_again();
        }
    }
}

#[test]
fn it_walks_by_how_fast_it_goes_and_strikes_in_between() {
    let mut app = app(|app| {
        app.init_resource::<Input>();
        app.add_script::<Runner>();
    });
    let mut scene = SceneFile::default();
    let mut parts = figure();
    parts.push(Part::new("Runner"));
    scene.add("One", None, parts);
    start(&mut app, &scene);
    let one = entity(&mut app, "One");
    let set = |app: &mut App, way: f32| {
        app.world_mut().entity_mut(one).insert(Way(way));
        play(app, 1.0);
    };
    let press = |app: &mut App, key: KeyCode| {
        let mut input = app.world_mut().resource_mut::<Input>();
        input.set_key(key, true);
        play(app, 1.0 / 60.0);
        let mut input = app.world_mut().resource_mut::<Input>();
        input.set_key(key, false);
        input.end_frame();
    };
    play(&mut app, 0.1);
    assert_eq!(does(&app, one), "Idle_Loop");
    set(&mut app, 1.5);
    assert_eq!(does(&app, one), "Walk_Loop");
    let speed = app.world().get::<Goes>(one).unwrap().speed;
    assert!((speed - 1.5).abs() < 0.02, "{speed}");
    set(&mut app, 6.0);
    assert_eq!(does(&app, one), "Jog_Fwd_Loop");
    let rate = app.world().get::<Animator>(one).unwrap().speed();
    assert!((rate - 6.0 / 5.78).abs() < 0.15, "{rate}");
    press(&mut app, KeyCode::KeyE);
    play(&mut app, 0.3);
    assert_eq!(does(&app, one), "Punch_Cross");
    play(&mut app, 1.0);
    assert_eq!(does(&app, one), "Jog_Fwd_Loop");
    press(&mut app, KeyCode::KeyX);
    assert_eq!(does(&app, one), "Jog_Fwd_Loop");
    press(&mut app, KeyCode::KeyT);
    set(&mut app, 0.0);
    assert_eq!(does(&app, one), "Dance_Loop");
    press(&mut app, KeyCode::KeyG);
    set(&mut app, 0.0);
    assert_eq!(does(&app, one), "Idle_Loop");
}

/// The rows of the bones of an entity on the GPU.
fn bones(app: &App, gpu: &Gpu, entity: Entity, count: usize) -> Vec<f32> {
    use astra_engine_client::render::wgpu;
    let Posed(first) = *app.world().get::<Posed>(entity).unwrap();
    let size = count as u64 * 48;
    let copy = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    let poses = app.world().resource::<SceneBuffers>().poses();
    encoder.copy_buffer_to_buffer(poses, u64::from(first) * 16, &copy, 0, Some(size));
    gpu.queue.submit([encoder.finish()]);
    let bytes = gpu.read(&copy);
    let words = bytes.as_chunks::<4>().0.iter();
    words.map(|w| f32::from_le_bytes(*w)).collect()
}

/// A scene with a camera, and figures at places.
fn stage(gpu: &Gpu, figures: &[(&str, [f32; 3])]) -> App {
    let mut app = app(|_| {});
    Picture::set_up(&mut app, gpu);
    let mut scene = SceneFile::default();
    let camera = scene.add("Camera", None, vec![Part::new(CAMERA)]);
    scene.get_mut(camera).unwrap().place = Place::at([0.0, 1.0, 4.0]);
    for (name, place) in figures {
        let id = scene.add(name, None, figure());
        scene.get_mut(id).unwrap().place = Place::at(*place);
    }
    start(&mut app, &scene);
    app.world_mut().insert_resource(Screen::of([320, 240]));
    play(&mut app, 0.1);
    app
}

/// Lets it do a movement, and nothing else by itself.
fn repeat(app: &mut App, entity: Entity, motion: &str, fade: f32) {
    let now = seconds(app.world().resource::<TickTime>());
    let mut entity = app.world_mut().entity_mut(entity);
    entity.remove::<Gait>();
    let mut animator = entity.get_mut::<Animator>().unwrap();
    let motion = animator.motions().find(motion).unwrap();
    animator.repeat(motion, now, 1.0, fade);
}

fn draw(app: &mut App, frames: u32) {
    for _ in 0..frames {
        play(app, 1.0 / 60.0);
        Picture::take(app, [320, 240]);
    }
}

/// Where the joints with a bone are on the GPU, with their numbers. The mannequin stands in its
/// file as it is drawn, so a bone takes the place of its joint at rest to where the joint is.
fn joints(app: &App, gpu: &Gpu, entity: Entity, file: &Motions) -> Vec<(usize, Vec3)> {
    let mut rest: Vec<_> = file.joints.iter().map(|j| j.rest).collect();
    file.stand(&mut rest);
    let mesh = app.world().get::<MeshInstance>(entity).unwrap().0;
    let rig = app.world().resource::<Scene>().rig(mesh).unwrap();
    let rows = bones(app, gpu, entity, rig.bones.len());
    let place = |(bone, rows): (&Bone, &[f32; 12])| {
        let same = |j: &Joint| j.node == bone.node;
        let joint = file.joints.iter().position(same).unwrap();
        let from = rest[joint].translation.extend(1.0).to_array();
        let row = |i: usize| (0..4).map(|k| rows[i * 4 + k] * from[k]).sum::<f32>();
        (joint, Vec3::new(row(0), row(1), row(2)))
    };
    let rows = rows.as_chunks::<12>().0;
    rig.bones.iter().zip(rows).map(place).collect()
}

fn agrees(app: &App, gpu: &Gpu, entity: Entity, file: &Motions) {
    let world = app.world();
    let ticks = world.resource::<TickTime>();
    let fraction = f64::from(world.resource::<FrameTime>().fraction);
    let now = seconds(ticks) - ticks.delta.as_secs_f64() * (1.0 - fraction);
    let mut spots = Vec::new();
    world.get::<Animator>(entity).unwrap().pose(now, &mut spots);
    let are = joints(app, gpu, entity, file);
    assert!(are.len() > 50, "{}", are.len());
    for (joint, is) in are {
        let (name, should) = (&file.joints[joint].name, spots[joint].translation);
        assert!(is.distance(should) < 2e-3, "{name}: {is} {should}");
    }
}

#[test]
fn the_gpu_agrees_with_the_skeleton() {
    let Some(gpu) = Gpu::for_test() else {
        return;
    };
    let places = [
        ("One", [0.0; 3]),
        ("Two", [1.0, 0.0, 0.0]),
        ("Behind", [0.0, 0.0, 30.0]),
    ];
    let mut app = stage(&gpu, &places);
    let still = Picture::take(&mut app, [320, 240]);
    let file = motions();
    let one = entity(&mut app, "One");
    for (motion, fade) in [("Jog_Fwd", 0.0), ("Punch_Cross", 0.1), ("Dance", 0.3)] {
        repeat(&mut app, one, motion, fade);
        draw(&mut app, 30);
        agrees(&app, &gpu, one, &file);
    }
    assert_eq!(count(app.world()), 3);
    assert_ne!(Picture::take(&mut app, [320, 240]), still);
    // Nobody works for somebody who is not seen.
    let unseen = entity(&mut app, "Behind");
    let rows = bones(&app, &gpu, unseen, file.joints.len());
    assert!(rows.iter().all(|v| *v == 0.0));
    // Who was hidden does what was begun in the meantime.
    app.world_mut().entity_mut(one).insert(Hidden);
    draw(&mut app, 3);
    repeat(&mut app, one, "Walk", 0.2);
    draw(&mut app, 3);
    app.world_mut().entity_mut(one).remove::<Hidden>();
    draw(&mut app, 20);
    agrees(&app, &gpu, one, &file);
    // What goes away makes room.
    app.world_mut().entity_mut(one).despawn();
    play(&mut app, 0.1);
    assert_eq!(count(app.world()), 2);
    let two = entity(&mut app, "Two");
    draw(&mut app, 3);
    agrees(&app, &gpu, two, &file);
}

#[test]
fn a_movement_can_be_interrupted_without_a_jump() {
    let Some(gpu) = Gpu::for_test() else {
        return;
    };
    let mut app = stage(&gpu, &[("One", [0.0; 3])]);
    let file = motions();
    let one = entity(&mut app, "One");
    let mut farthest = |fade: f32| {
        repeat(&mut app, one, "Idle", 0.0);
        draw(&mut app, 5);
        let mut before = joints(&app, &gpu, one, &file);
        let mut most = 0.0_f32;
        // Each one begins while the one before still fades in.
        for motion in ["Dance", "Idle", "Swim_Idle", "Idle", "Dance", "Idle"] {
            repeat(&mut app, one, motion, fade);
            for _ in 0..6 {
                draw(&mut app, 1);
                let now = joints(&app, &gpu, one, &file);
                let ways = now.iter().zip(&before).map(|(a, b)| a.1.distance(b.1));
                most = ways.fold(most, f32::max);
                before = now;
            }
        }
        most
    };
    let (soft, hard) = (farthest(0.3), farthest(0.0));
    // In metres, in one picture.
    assert!(soft < 0.12 && hard > 0.4, "{soft} {hard}");
}

#[test]
fn it_still_moves_after_weeks() {
    let Some(gpu) = Gpu::for_test() else {
        return;
    };
    let mut app = stage(&gpu, &[("One", [0.0; 3])]);
    let file = motions();
    let one = entity(&mut app, "One");
    repeat(&mut app, one, "Dance", 0.3);
    draw(&mut app, 30);
    for days in [7, 14] {
        app.world_mut().resource_mut::<TickTime>().tick += days * 24 * 3600 * 60;
        draw(&mut app, 10);
        agrees(&app, &gpu, one, &file);
    }
}

/// Where the joints of a hero should be in this frame, between the last two ticks.
fn agrees_with_hero(app: &App, gpu: &Gpu, entity: Entity, file: &Motions) {
    let fraction = app.world().resource::<FrameTime>().fraction;
    let [before, after] = app.world().get::<Figure>(entity).unwrap().poses();
    let mixed = before.iter().zip(after).map(|(a, b)| a.mix(*b, fraction));
    let mut spots: Vec<_> = mixed.collect();
    file.stand(&mut spots);
    let are = joints(app, gpu, entity, file);
    assert!(are.len() > 50);
    for (joint, is) in are {
        let (name, should) = (&file.joints[joint].name, spots[joint].translation);
        assert!(is.distance(should) < 2e-3, "{name}: {is} {should}");
    }
}

fn punch(joint: &str) -> Play<'_> {
    Play {
        motion: motions().find("Punch_Cross").unwrap(),
        joint,
        speed: 1.0,
        fade: 0.1,
        is_once: true,
        travels: false,
        ..Play::default()
    }
}

#[test]
fn heroes_come_out_of_the_crowd_and_go_back() {
    let Some(gpu) = Gpu::for_test() else {
        return;
    };
    let places = [
        ("One", [0.0; 3]),
        ("Two", [1.0, 0.0, 0.0]),
        ("Behind", [0.0, 0.0, 30.0]),
    ];
    let mut app = stage(&gpu, &places);
    let file = motions();
    let one = entity(&mut app, "One");
    let behind = entity(&mut app, "Behind");
    draw(&mut app, 20);
    let mut before = joints(&app, &gpu, one, &file);
    let mut most = 0.0_f32;
    for entity in [one, behind] {
        let animator = app.world().get::<Animator>(entity).unwrap();
        let mut figure = Figure::over(Arc::clone(animator.motions()));
        assert!(figure.play(punch("DEF-upper_arm.R")));
        app.world_mut().entity_mut(entity).insert(figure);
    }
    for i in 0..90 {
        // Frames do not fall on ticks.
        app.frame(Duration::from_secs_f64(1.0 / 75.0));
        Picture::take(&mut app, [320, 240]);
        let now = joints(&app, &gpu, one, &file);
        let ways = now.iter().zip(&before).map(|(a, b)| a.1.distance(b.1));
        most = ways.fold(most, f32::max);
        before = now;
        if i == 30 {
            agrees_with_hero(&app, &gpu, one, &file);
            // Nobody works out who is not in the picture.
            let figure = |e: Entity| app.world().get::<Figure>(e).unwrap();
            assert!(figure(one).is_watched() && !figure(behind).is_watched());
        }
    }
    // Nothing is much faster than the fist is by itself.
    let motion = file.find("Punch_Cross").unwrap();
    let steps = (file.all[motion].length * 75.0) as usize;
    let mut poses = [Vec::new(), Vec::new()];
    let mut usual = 0.0_f32;
    for i in 0..steps {
        for (pose, i) in poses.iter_mut().zip([i, i + 1]) {
            file.sample(motion, i as f32 / steps as f32, pose);
            file.stand(pose);
        }
        let ways = poses[0].iter().zip(&poses[1]);
        let ways = ways.map(|(a, b)| a.translation.distance(b.translation));
        usual = ways.fold(usual, f32::max);
    }
    assert!(most > 0.02 && most < usual * 1.2, "{most} {usual}");
    assert!(app.world().get::<Figure>(one).is_none());
    assert!(app.world().get::<Figure>(behind).is_none());
    draw(&mut app, 20);
    agrees(&app, &gpu, one, &file);
}

#[derive(Resource, Default)]
struct Told(Vec<String>);

script! {
    struct Listener {}
}

impl Script for Listener {
    fn start(&mut self, me: &mut Me) {
        me.listen(|_: &mut Self, me: &mut Me, happened: &Happened| {
            let name = me.other(happened.who).name().to_owned();
            let mut told = me.world().resource_mut::<Told>();
            told.0.push(format!("{name} {}", happened.what));
        });
    }
}

script! {
    struct Leader {}
}

impl Script for Leader {
    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::KeyA) {
            assert!(me.switch_animation("armed", true));
            assert!(!me.set_animation_value("mood", 1.0));
        }
        if me.key_pressed(KeyCode::KeyE) {
            assert!(me.animate(Act::once("Punch_Cross").only("DEF-upper_arm.R")));
            assert!(!me.animate(Act::once("Punch_Cross").only("Tail")));
        }
        if me.key_pressed(KeyCode::KeyT) {
            assert!(me.animate("Dance"));
        }
        if me.key_pressed(KeyCode::KeyG) {
            me.walk_again();
        }
    }
}

#[test]
fn a_graph_in_a_file_drives_a_model() {
    let folder = folder();
    let text_of = std::fs::read_to_string(folder.join("graphs/hero.agraph")).unwrap();
    let graph = Graph::from_text(&text_of).unwrap();
    graph.plan(Arc::new(motions())).unwrap();
    let mut app = app(|app| {
        app.init_resource::<Input>()
            .init_resource::<Told>()
            .add_script::<Runner>()
            .add_script::<Leader>()
            .add_script::<Listener>();
    });
    let mut scene = SceneFile::default();
    let above = scene.add("Above", None, vec![Part::new("Listener")]);
    let mut parts = figure();
    parts[1] = Part::new(ANIMATION)
        .with("does", text("What a graph says"))
        .with("graph", text("graphs/hero.agraph"));
    parts.extend([Part::new("Runner"), Part::new("Leader")]);
    scene.add("One", Some(above), parts);
    start(&mut app, &scene);
    let one = entity(&mut app, "One");
    let press = |app: &mut App, key: KeyCode| {
        let mut input = app.world_mut().resource_mut::<Input>();
        input.set_key(key, true);
        play(app, 1.0 / 60.0);
        let mut input = app.world_mut().resource_mut::<Input>();
        input.set_key(key, false);
        input.end_frame();
    };
    let state = |app: &App, layer: usize| {
        let figure = app.world().get::<Figure>(one).unwrap();
        figure.state(layer).unwrap().to_owned()
    };
    let does = |app: &App, name: &str| {
        let figure = app.world().get::<Figure>(one).unwrap();
        figure.does(motions().find(name).unwrap())
    };
    play(&mut app, 0.2);
    assert_eq!([state(&app, 0), state(&app, 1)], ["Go", "Free"]);
    app.world_mut().entity_mut(one).insert(Way(1.05));
    play(&mut app, 3.0);
    assert!(does(&app, "Walk"));
    let told = std::mem::take(&mut app.world_mut().resource_mut::<Told>().0);
    assert!((3..=6).contains(&told.len()), "{told:?}");
    assert!(told.iter().all(|t| t == "One step"), "{told:?}");
    press(&mut app, KeyCode::KeyA);
    play(&mut app, 0.1);
    assert_eq!(state(&app, 1), "Guard");
    press(&mut app, KeyCode::KeyE);
    assert!(does(&app, "Punch_Cross") && does(&app, "Walk"));
    press(&mut app, KeyCode::KeyT);
    play(&mut app, 5.0);
    assert!(does(&app, "Dance") && !does(&app, "Punch_Cross"));
    press(&mut app, KeyCode::KeyG);
    play(&mut app, 1.0);
    assert!(does(&app, "Walk") && !does(&app, "Dance"));
}

#[test]
fn who_is_far_away_moves_with_fewer_joints_and_less_often() {
    let Some(gpu) = Gpu::for_test() else {
        return;
    };
    // The nearest ones have all joints, and the last one is a few pixels large.
    let places = [("Far", [0.0, 0.0, -30.0]), ("Dot", [0.0, 0.0, -150.0])];
    let mut app = stage(&gpu, &places);
    let file = motions();
    for (name, near) in [("Far", 0.16), ("Dot", 0.3)] {
        let who = entity(&mut app, name);
        repeat(&mut app, who, "Dance", 0.0);
        draw(&mut app, 40);
        let mut pictures = 0;
        let mut before = bones(&app, &gpu, who, file.joints.len());
        for _ in 0..8 {
            draw(&mut app, 1);
            let now = bones(&app, &gpu, who, file.joints.len());
            pictures += u32::from(now != before);
            before = now;
        }
        assert!((1..=4).contains(&pictures), "{name} {pictures}");
        // The body is where it should be, a few frames ago at most, and nothing flies away.
        let animator = app.world().get::<Animator>(who).unwrap();
        let mut spots = Vec::new();
        let now = seconds(app.world().resource::<TickTime>()) - 1.0 / 60.0;
        animator.pose(now, &mut spots);
        for (joint, is) in joints(&app, &gpu, who, &file) {
            let should = spots[joint].translation;
            let name = &file.joints[joint].name;
            assert!(is.distance(should) < near, "{name}: {is} {should}");
        }
    }
}
