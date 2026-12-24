//! Plays the scene `patrol.ascene` of the example project as a server does: guards who walk their
//! rounds over a roof and through a door, notice an intruder, and fight together.

use std::path::Path;

use ae_gem_ai::{AiGem, How, Memory};
use ae_gem_animation_client::AnimationClientGem;
use ae_gem_audio_client::AudioClientGem;
use ae_gem_navigation::NavigationGem;
use ae_gem_physics::PhysicsGem;
use ae_gem_ui_client::UiClientGem;
use astra_engine_client::prelude::*;
use astra_engine_client::render::SceneGem;
use astra_engine_client::scene::{SceneFile, SceneFileGem, Shown, show};
use astra_engine_client::script::{Notes, Saves};

#[path = "../examples/project/scripts/mod.rs"]
mod scripts;

const GUARDS: [&str; 5] = ["Captain", "Left", "Right", "Climber", "Keeper"];

/// The scene, with or without somebody who sneaks about.
fn game(has_intruder: bool) -> App {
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
        .insert_resource(Saves::nowhere())
        .init_resource::<Notes>();
    scripts::add(&mut app);
    app.run_ticks(0).unwrap();
    let mut file = SceneFile::read(folder.join("scenes/patrol.ascene")).unwrap();
    if !has_intruder {
        let intruder = file.objects().iter().find(|o| o.name == "Intruder");
        let intruder = intruder.unwrap().id;
        file.get_mut(intruder).unwrap().off = true;
    }
    show(app.world_mut(), &file, &folder);
    let all = GUARDS.map(|name| entity(&app, name)).to_vec();
    app.world_mut().resource_mut::<Notes>().watch(all);
    app
}

fn entity(app: &App, name: &str) -> Entity {
    let shown = app.world().resource::<Shown>();
    let object = shown.file().objects().iter().find(|o| o.name == name);
    shown.entity(object.unwrap().id).unwrap()
}

fn place(app: &App, name: &str) -> Vec3 {
    let place = app.world().get::<Transform>(entity(app, name)).unwrap();
    place.translation
}

#[test]
fn the_rounds_lead_over_the_roof_and_through_the_door() {
    let mut app = game(false);
    let (mut climbs, mut drops, mut opens) = (0, 0, 0);
    let (mut was_up, mut was_in) = (true, true);
    let mut furthest = 0.0_f32;
    for tick in 0..60 * 80 {
        app.run_ticks(1).unwrap();
        let climber = place(&app, "Climber").y;
        if was_up && climber < 1.2 {
            (was_up, drops) = (false, drops + 1);
        } else if !was_up && climber > 4.7 {
            (was_up, climbs) = (true, climbs + 1);
        }
        let is_in = place(&app, "Keeper").z < -5.5;
        opens += u32::from(is_in != was_in);
        was_in = is_in;
        if tick > 600 {
            let captain = place(&app, "Captain");
            for name in ["Left", "Right"] {
                furthest = furthest.max(captain.distance(place(&app, name)));
            }
        }
    }
    assert!(climbs >= 1 && drops >= 2, "{climbs} up, {drops} down");
    assert!(opens >= 2, "{opens} times through the door");
    // The two behind the captain stay with them.
    assert!(furthest < 6.0, "{furthest}");
}

#[test]
fn the_guards_fight_together() {
    let mut app = game(true);
    let intruder = entity(&app, "Intruder");
    let start = place(&app, "Intruder");
    let (mut told, mut shots, mut caught) = (false, 0, 0);
    let mut did: Vec<String> = Vec::new();
    let mut before = start;
    // A minute, and longer if nobody is caught by then: that takes 24 to 50 s, by chance.
    for tick in 0..60 * 180 {
        if tick > 60 * 60 && caught > 0 {
            break;
        }
        app.run_ticks(1).unwrap();
        let mut most = 0;
        for name in GUARDS {
            let guard = entity(&app, name);
            let known = app.world().get::<Memory>(guard).unwrap().of(intruder);
            told |= known.is_some_and(|k| k.how == How::Told && k.is_sure());
            for (what, text) in app.world().resource::<Notes>().of(guard) {
                most += u32::from(what == "role" && text.starts_with("attacks"));
                if what == "does" && !did.contains(&text) {
                    did.push(text);
                }
            }
        }
        shots = shots.max(most);
        let now = place(&app, "Intruder");
        caught += u32::from(now.distance(before) > 2.0);
        before = now;
    }
    assert!(told, "nobody told the others");
    assert!((1..=2).contains(&shots), "{shots} attack at once");
    assert!(caught >= 1, "nobody was caught");
    for what in ["shoots", "hides", "searches", "is on duty"] {
        assert!(did.iter().any(|d| d.contains(what)), "{what}: {did:?}");
    }
}
