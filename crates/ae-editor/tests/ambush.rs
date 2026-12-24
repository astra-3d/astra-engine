//! Plays the scene `ambush.ascene` of the example project: a director sends monsters from where
//! nobody looks, and gives a rest after the worst.

use std::path::Path;
use std::time::Duration;

use ae_gem_ai::{AiGem, Director, Phase, Stress};
use ae_gem_animation_client::AnimationClientGem;
use ae_gem_audio_client::AudioClientGem;
use ae_gem_navigation::NavigationGem;
use ae_gem_physics::PhysicsGem;
use ae_gem_ui_client::UiClientGem;
use astra_engine_client::prelude::*;
use astra_engine_client::render::SceneGem;
use astra_engine_client::scene::{SceneFile, SceneFileGem, Shown, show};
use astra_engine_client::script::Saves;

#[path = "../examples/project/scripts/mod.rs"]
mod scripts;

use scripts::monster::Monster;

fn game() -> App {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/project");
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(SceneGem)
        .add_gem(UiClientGem)
        .add_gem(AnimationClientGem)
        .add_gem(AudioClientGem::silent())
        .add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_gem(AiGem)
        .set_tick_rate(TickRate::new(60).unwrap())
        .insert_resource(Saves::nowhere());
    scripts::add(&mut app);
    app.run_ticks(0).unwrap();
    let file = SceneFile::read(folder.join("scenes/ambush.ascene")).unwrap();
    show(app.world_mut(), &file, &folder);
    app
}

fn entity(app: &App, name: &str) -> Entity {
    let shown = app.world().resource::<Shown>();
    let object = shown.file().objects().iter().find(|o| o.name == name);
    shown.entity(object.unwrap().id).unwrap()
}

/// Points at a place, as a hand with a mouse would.
fn point(app: &mut App, place: Vec3) {
    let camera = entity(app, "Camera");
    let world = app.world();
    let at = world.get::<Transform>(camera).unwrap();
    let up = (world.get::<Camera>(camera).unwrap().fov_y / 2.0).tan();
    let seen = at.rotation.inverse() * (place - at.translation);
    let [x, y] = [seen.x, seen.y].map(|v| v / -seen.z / up);
    let mut input = app.world_mut().resource_mut::<Input>();
    input.set_view_size([1600, 900]);
    input.set_pointer(Some([800.0 + x * 450.0, 450.0 - y * 450.0]));
}

/// A frame of somebody who shoots at the nearest monster, or does nothing.
fn frame(app: &mut App, fights: bool) {
    let player = entity(app, "Player");
    let mut me = Me::of(app.world_mut(), player);
    let near = me.nearest::<Monster>(14.0).filter(|_| fights);
    let near = near.map(|m| me.other(m).position());
    if let Some(place) = near {
        point(app, place);
    }
    let mut input = app.world_mut().resource_mut::<Input>();
    input.set_button(MouseButton::Left, near.is_some());
    let elapsed = Duration::from_secs_f64(1.0 / 60.0);
    _ = app.advance(elapsed);
    let world = app.world_mut();
    let mut time = world.resource_mut::<FrameTime>();
    (time.delta, time.real) = (elapsed, elapsed);
    world.run_schedule(Update);
    world.resource_mut::<Input>().end_frame();
}

fn director(app: &App) -> Director {
    let director = entity(app, "Interface");
    app.world().get::<Director>(director).unwrap().clone()
}

fn monsters(app: &mut App) -> usize {
    let player = entity(app, "Player");
    Me::of(app.world_mut(), player).all::<Monster>().len()
}

#[test]
fn whoever_does_nothing_gets_a_rest_after_the_worst() {
    let mut app = game();
    let player = entity(&app, "Player");
    let (mut most, mut highest) = (0, 0.0_f32);
    let mut phases = vec![Phase::Rise];
    for _ in 0..60 * 60 {
        frame(&mut app, false);
        most = most.max(monsters(&mut app));
        // The scene begins again after a fall.
        if let Some(stress) = app.world().get::<Stress>(player) {
            highest = highest.max(stress.level());
        }
        let now = director(&app).phase();
        if phases.last() != Some(&now) {
            phases.push(now);
        }
        if phases.len() >= 3 {
            break;
        }
    }
    assert!(highest >= 0.8, "{highest}");
    assert!((3..=16).contains(&most), "{most} at once");
    assert_eq!(phases[1], Phase::Peak, "{phases:?}");
}

#[test]
fn whoever_fights_gets_more_of_them() {
    let mut app = game();
    let mut most = 0;
    for _ in 0..60 * 40 {
        frame(&mut app, true);
        most = most.max(monsters(&mut app));
    }
    assert!((4..=32).contains(&most), "{most} at once");
    let label = entity(&app, "There");
    let slain = Me::of(app.world_mut(), label);
    let text = slain.get::<ae_gem_ui_client::Text>().unwrap().text.clone();
    let count: u32 = text.split(' ').nth(2).unwrap().parse().unwrap();
    assert!(count >= 15, "{text}");
}
