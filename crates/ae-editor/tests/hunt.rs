//! Plays the scene `hunt.ascene` of the example project to its end.

use std::path::Path;
use std::time::Duration;

use ae_gem_audio_client::AudioClientGem;
use ae_gem_physics_client::PhysicsClientGem;
use ae_gem_ui_client::{Text, UiClientGem};
use astra_engine_client::prelude::*;
use astra_engine_client::render::Hidden;
use astra_engine_client::render::SceneGem;
use astra_engine_client::scene::{SceneFile, SceneFileGem, Shown, show};
use astra_engine_client::script::Saves;

#[path = "../examples/project/scripts/mod.rs"]
mod scripts;

fn game() -> App {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/project");
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(SceneGem)
        .add_gem(PhysicsClientGem)
        .add_gem(UiClientGem)
        .add_gem(AudioClientGem::silent())
        .set_tick_rate(TickRate::new(60).unwrap());
    // Nothing of an earlier game, and nothing is left behind.
    app.insert_resource(Saves::nowhere());
    scripts::add(&mut app);
    app.run_ticks(0).unwrap();
    let file = SceneFile::read(folder.join("scenes/hunt.ascene")).unwrap();
    show(app.world_mut(), &file, &folder);
    app
}

fn play(app: &mut App, seconds: f32) {
    for _ in 0..(seconds * 60.0) as u32 {
        // Like a frame, but without a picture, which would need a GPU.
        let elapsed = Duration::from_secs_f64(1.0 / 60.0);
        _ = app.advance(elapsed);
        let world = app.world_mut();
        let speed = *world.resource::<GameSpeed>();
        let mut time = world.resource_mut::<FrameTime>();
        time.delta = speed.scale(elapsed);
        time.real = elapsed;
        world.run_schedule(Update);
        world.resource_mut::<Input>().end_frame();
    }
}

fn entity(app: &App, name: &str) -> Entity {
    let shown = app.world().resource::<Shown>();
    let object = shown.file().objects().iter().find(|o| o.name == name);
    shown.entity(object.unwrap().id).unwrap()
}

fn place(app: &App, entity: Entity) -> Vec3 {
    app.world().get::<Transform>(entity).unwrap().translation
}

fn set_place(app: &mut App, entity: Entity, place: Vec3) {
    app.world_mut()
        .get_mut::<Transform>(entity)
        .unwrap()
        .translation = place;
}

fn says(app: &App, label: &str) -> String {
    let text = app.world().get::<Text>(entity(app, label));
    text.unwrap().text.clone()
}

fn is_there(app: &App, entity: Entity) -> bool {
    app.world().get_entity(entity).is_ok()
}

#[test]
fn the_gate_opens_once_all_coins_are_found() {
    let mut app = game();
    // Nobody disturbs.
    for guard in ["Guard 1", "Guard 2", "Guard 3"] {
        let guard = entity(&app, guard);
        app.world_mut().despawn(guard);
    }
    play(&mut app, 0.2);
    let [player, camera, door, lamp] =
        ["Player", "Camera", "Door", "Lamp"].map(|name| entity(&app, name));
    let (shut, seen) = (place(&app, door), place(&app, camera));
    app.world_mut()
        .resource_mut::<Input>()
        .set_key(KeyCode::KeyW, true);
    play(&mut app, 0.5);
    assert!(place(&app, player).z < 6.5, "it walks away from the camera");
    assert!(place(&app, camera).z < seen.z - 1.0, "and is followed");
    app.world_mut()
        .resource_mut::<Input>()
        .set_key(KeyCode::KeyW, false);
    for i in 1..=5 {
        assert_eq!(place(&app, door), shut);
        assert_eq!(says(&app, "Counter"), format!("Coins {} / 5", i - 1));
        let coin = entity(&app, &format!("Coin {i}"));
        let there = place(&app, coin);
        set_place(&mut app, player, there);
        play(&mut app, 0.7);
        assert!(!is_there(&app, coin), "coin {i}");
    }
    play(&mut app, 1.6);
    assert!((shut.y - place(&app, door).y - 2.6).abs() < 1e-3);
    let light = app.world().get::<PointLight>(lamp).unwrap().color;
    assert!(light[1] > light[0], "{light:?}");
    // And then one can walk through.
    set_place(&mut app, player, Vec3::new(0.0, 0.81, -9.0));
    app.world_mut()
        .resource_mut::<Input>()
        .set_key(KeyCode::KeyW, true);
    play(&mut app, 0.9);
    assert!(place(&app, player).z < -11.5, "{}", place(&app, player));
    // And that is the end, with a time that is kept.
    assert_eq!(app.world().resource::<GameSpeed>().0, 0.0);
    assert!(says(&app, "Time").ends_with(" seconds"));
    assert_eq!(says(&app, "Record"), "That is the best so far!");
    assert!(says(&app, "Times").ends_with("  You"));
}

#[test]
fn whoever_is_caught_begins_again() {
    let mut app = game();
    play(&mut app, 0.2);
    let [player, guard] = ["Player", "Guard 3"].map(|name| entity(&app, name));
    let start = place(&app, player);
    let there = place(&app, guard) + Vec3::Z * 4.0;
    set_place(&mut app, player, there);
    play(&mut app, 0.6);
    assert!(place(&app, guard).distance(there) < 3.5, "it comes");
    play(&mut app, 1.2);
    assert!(is_there(&app, player));
    play(&mut app, 1.5);
    assert!(!is_there(&app, player));
    let again = place(&app, entity(&app, "Player"));
    assert!(again.distance(start) < 0.1, "{again}");
}

#[test]
fn a_paused_game_stands_still() {
    let mut app = game();
    play(&mut app, 0.5);
    let press = |app: &mut App| {
        let mut input = app.world_mut().resource_mut::<Input>();
        input.set_key(KeyCode::KeyP, true);
        input.set_key(KeyCode::KeyP, false);
        play(app, 0.05);
    };
    let is_open = |app: &App| {
        let menu = entity(app, "Menu");
        !app.world().entity(menu).contains::<Hidden>()
    };
    assert!(!is_open(&app));
    press(&mut app);
    assert!(is_open(&app));
    let guard = entity(&app, "Guard 1");
    let before = place(&app, guard);
    play(&mut app, 2.0);
    assert_eq!(place(&app, guard), before);
    press(&mut app);
    assert!(!is_open(&app));
    play(&mut app, 2.0);
    assert_ne!(place(&app, guard), before);
}
