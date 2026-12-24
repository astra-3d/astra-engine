//! Plays the scene `toys.ascene` of the example project with the mouse and the keys.

use std::path::Path;
use std::time::Duration;

use ae_gem_animation_client::AnimationClientGem;
use ae_gem_audio_client::AudioClientGem;
use ae_gem_navigation::NavigationGem;
use ae_gem_physics::PhysicsGem;
use ae_gem_ui_client::UiClientGem;
use astra_engine_client::prelude::*;
use astra_engine_client::render::SceneGem;
use astra_engine_client::scene::{SceneFile, SceneFileGem, Shown, show};
use astra_engine_client::script::{Saves, Sketch, sketch_still};

#[path = "../examples/project/scripts/mod.rs"]
mod scripts;

use scripts::spin::Spin;

const SIZE: [u32; 2] = [1600, 900];

fn game() -> App {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/project");
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(SceneGem)
        .add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_gem(UiClientGem)
        .add_gem(AnimationClientGem)
        .add_gem(AudioClientGem::silent())
        .set_tick_rate(TickRate::new(60).unwrap())
        .insert_resource(Saves::nowhere());
    scripts::add(&mut app);
    app.run_ticks(0).unwrap();
    let file = SceneFile::read(folder.join("scenes/toys.ascene")).unwrap();
    show(app.world_mut(), &file, &folder);
    app.world_mut().resource_mut::<Input>().set_view_size(SIZE);
    app
}

fn play(app: &mut App, frames: u32) {
    for _ in 0..frames {
        let elapsed = Duration::from_secs_f64(1.0 / 60.0);
        _ = app.advance(elapsed);
        let world = app.world_mut();
        let mut time = world.resource_mut::<FrameTime>();
        (time.delta, time.real) = (elapsed, elapsed);
        world.run_schedule(Update);
        world.resource_mut::<Input>().end_frame();
    }
}

fn me<'w>(app: &'w mut App, name: &str) -> Me<'w> {
    let shown = app.world().resource::<Shown>();
    let object = shown.file().objects().iter().find(|o| o.name == name);
    let entity = shown.entity(object.unwrap().id).unwrap();
    Me::of(app.world_mut(), entity)
}

fn color(app: &mut App, name: &str) -> Hue {
    me(app, name).setting("shape", "color").unwrap()
}

/// Moves the pointer to where a place is in the picture.
fn point(app: &mut App, place: Vec3) {
    let camera = me(app, "Camera");
    let seen = camera.rotation().inverse() * (place - camera.position());
    let fov = camera.get::<Camera>().unwrap().fov_y;
    let [w, h] = SIZE.map(|v| v as f32);
    let half = h / 2.0 / (fov / 2.0).tan();
    let at = [
        w / 2.0 - seen.x / seen.z * half,
        h / 2.0 + seen.y / seen.z * half,
    ];
    app.world_mut()
        .resource_mut::<Input>()
        .set_pointer(Some(at));
    play(app, 1);
}

fn press(app: &mut App, is_down: bool) {
    let mut input = app.world_mut().resource_mut::<Input>();
    input.set_button(MouseButton::Left, is_down);
    play(app, 1);
}

#[test]
fn a_toy_glows_and_is_held_by_a_click() {
    let mut app = game();
    play(&mut app, 2);
    let before = color(&mut app, "Toy 2");
    let toy = me(&mut app, "Toy 2").position();
    point(&mut app, toy);
    assert_ne!(color(&mut app, "Toy 2"), before);
    for runs in [false, true] {
        press(&mut app, true);
        press(&mut app, false);
        assert_eq!(me(&mut app, "Toy 2").is_running::<Spin>(), runs);
        let turn = me(&mut app, "Toy 2").rotation();
        play(&mut app, 10);
        let turned = me(&mut app, "Toy 2").rotation().angle_between(turn);
        assert_eq!(turned > 0.1, runs, "{turned}");
        assert!(me(&mut app, "Toy 1").is_running::<Spin>());
    }
    let first = me(&mut app, "Toy 2").scale();
    let mut input = app.world_mut().resource_mut::<Input>();
    input.add_scroll([0.0, 2.0]);
    play(&mut app, 1);
    let size = me(&mut app, "Toy 2").scale() / first;
    assert!((size.x - 1.21).abs() < 1e-3, "{size}");
    for is_down in [true, false] {
        let mut input = app.world_mut().resource_mut::<Input>();
        input.set_button(MouseButton::Right, is_down);
        play(&mut app, 1);
    }
    assert_eq!(me(&mut app, "Toy 2").scale(), first);
    point(&mut app, Vec3::new(0.0, 0.0, 8.0));
    assert_eq!(color(&mut app, "Toy 2"), before);
}

#[test]
fn the_crate_is_pulled_only_so_far() {
    let mut app = game();
    play(&mut app, 2);
    let home = me(&mut app, "Crate").position();
    point(&mut app, home);
    press(&mut app, true);
    point(&mut app, home + Vec3::X);
    let way = me(&mut app, "Crate").position() - home;
    assert!(way.distance(Vec3::X) < 0.05, "{way}");
    point(&mut app, home + Vec3::NEG_X * 6.0);
    let way = me(&mut app, "Crate").position() - home;
    assert!((way.length() - 3.0).abs() < 0.01, "{way}");
    press(&mut app, false);
    point(&mut app, home);
    assert_eq!(me(&mut app, "Crate").position() - home, way);
}

#[test]
fn who_walks_is_seen_and_bumps() {
    let mut app = game();
    // The lines are there before the game has started.
    app.init_resource::<Sketch>();
    sketch_still(app.world_mut());
    let lines = app.world().resource::<Sketch>().lines().len();
    assert!(lines > 0);
    play(&mut app, 2);
    let names = ["Player", "Lookout"];
    let before = names.map(|name| color(&mut app, name));
    let there = me(&mut app, "Lookout").position() + Vec3::Z * 2.0;
    me(&mut app, "Player").set_position(there.with_y(0.81));
    let key = |app: &mut App, is_down| {
        let mut input = app.world_mut().resource_mut::<Input>();
        input.set_key(KeyCode::ArrowUp, is_down);
    };
    key(&mut app, true);
    play(&mut app, 40);
    for (name, before) in names.iter().zip(before) {
        assert_ne!(color(&mut app, name), before, "{name}");
    }
    key(&mut app, false);
    me(&mut app, "Player").set_position(Vec3::new(0.0, 0.81, 5.0));
    play(&mut app, 30);
    assert_eq!(names.map(|name| color(&mut app, name)), before);
}
