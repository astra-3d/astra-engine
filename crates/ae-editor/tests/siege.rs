//! Plays the scene `siege.ascene` of the example project, with a window's gems and on a server.

use std::path::Path;
use std::time::Duration;

use ae_gem_animation_client::AnimationClientGem;
use ae_gem_audio_client::AudioClientGem;
use ae_gem_navigation::NavigationGem;
use ae_gem_physics::PhysicsGem;
use ae_gem_ui_client::{Text, UiClientGem};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Hidden, SceneGem};
use astra_engine_client::scene::{self, Part, SceneFile, Shown, show};
use astra_engine_client::script::Saves;

#[path = "../examples/project/scripts/mod.rs"]
mod scripts;

use scripts::defender::Fallen;
use scripts::monster::Monster;

/// What [`Spy`] has seen.
#[derive(Resource, Default)]
struct Seen {
    /// The monster that is nearest to the player.
    nearest: Option<Vec3>,
    has_fallen: bool,
}

script! {
    /// Tells the test how it goes.
    struct Spy {}
}

impl Script for Spy {
    fn start(&mut self, me: &mut Me<'_>) {
        me.listen(|_: &mut Self, me, _: &Fallen| {
            me.world().resource_mut::<Seen>().has_fallen = true;
        });
    }

    fn fixed_update(&mut self, me: &mut Me<'_>) {
        let monster = me.nearest::<Monster>(14.0);
        let place = monster.map(|m| me.other(m).position());
        me.world().resource_mut::<Seen>().nearest = place;
    }
}

fn begin(mut app: App) -> App {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/project");
    app.add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .set_tick_rate(TickRate::new(60).unwrap())
        .insert_resource(Saves::nowhere())
        .init_resource::<Seen>()
        .add_script::<Spy>();
    scripts::add(&mut app);
    app.run_ticks(0).unwrap();
    let mut file = SceneFile::read(folder.join("scenes/siege.ascene")).unwrap();
    let player = file.objects().iter().find(|o| o.name == "Player");
    let player = player.unwrap().id;
    file.get_mut(player).unwrap().parts.push(Part::new("Spy"));
    show(app.world_mut(), &file, &folder);
    app
}

fn game() -> App {
    let mut app = App::new();
    app.add_gem(scene::SceneFileGem::default())
        .add_gem(SceneGem)
        .add_gem(UiClientGem)
        .add_gem(AnimationClientGem)
        .add_gem(AudioClientGem::silent());
    begin(app)
}

fn frame(app: &mut App) {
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

fn entity(app: &App, name: &str) -> Entity {
    let shown = app.world().resource::<Shown>();
    let object = shown.file().objects().iter().find(|o| o.name == name);
    shown.entity(object.unwrap().id).unwrap()
}

fn says(app: &App, label: &str) -> String {
    let text = app.world().get::<Text>(entity(app, label));
    text.unwrap().text.clone()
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

#[test]
fn whoever_fights_holds_out_longer() {
    let mut app = game();
    for _ in 0..60 * 25 {
        let target = app.world().resource::<Seen>().nearest;
        if let Some(place) = target {
            point(&mut app, place);
        }
        let mut input = app.world_mut().resource_mut::<Input>();
        input.set_button(MouseButton::Left, target.is_some());
        frame(&mut app);
    }
    let slain = says(&app, "Slain");
    let count: u32 = slain.split(' ').next().unwrap().parse().unwrap();
    assert!(count >= 24, "{slain}, {}", says(&app, "Wave"));
    assert_ne!(says(&app, "Wave"), "Wave 1 of 5");
    assert!(app.world().get::<Hidden>(entity(&app, "End")).is_some());
}

#[test]
fn whoever_does_nothing_is_overrun() {
    let mut app = game();
    let end = entity(&app, "End");
    let mut left = 60 * 60;
    while app.world().get::<Hidden>(end).is_some() {
        left -= 1;
        assert!(left > 0, "nobody came");
        frame(&mut app);
    }
    assert_eq!(says(&app, "Title"), "They were too many");
    assert_eq!(app.world().resource::<GameSpeed>().0, 0.0);
}

/// The same scene and the same scripts, with nothing that draws, sounds or has a window.
#[test]
fn the_rules_run_on_a_server() {
    let mut app = App::new();
    app.add_gem(astra_engine::scene::SceneFileGem::default());
    let mut app = begin(app);
    for _ in 0..60 {
        app.run_ticks(60).unwrap();
        if app.world().resource::<Seen>().has_fallen {
            return;
        }
    }
    panic!("nobody was overrun");
}
