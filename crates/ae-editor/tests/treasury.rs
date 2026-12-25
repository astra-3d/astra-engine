//! Plays the scene `treasury.ascene` of the example project as a server does. Nobody in it has a
//! script: a thief, guards, gates, villagers and the round itself follow behaviours from files.

use std::path::Path;

use ae_gem_ai::AiGem;
use ae_gem_ai::mind::{Brain, Shared, Thing};
use ae_gem_navigation::NavigationGem;
use ae_gem_physics::PhysicsGem;
use astra_engine::prelude::*;
use astra_engine::scene::{SceneFile, SceneFileGem, Shown, show};
use astra_engine::script::Me;

fn game(seed: u64) -> App {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/project");
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_gem(AiGem)
        .set_tick_rate(TickRate::new(60).unwrap());
    app.run_ticks(0).unwrap();
    let file = SceneFile::read(folder.join("scenes/treasury.ascene")).unwrap();
    show(app.world_mut(), &file, &folder);
    // Otherwise chance goes another way every time.
    let thief = entity(&app, "Thief");
    Me::of(app.world_mut(), thief).set_seed(seed);
    app
}

fn entity(app: &App, name: &str) -> Entity {
    let shown = app.world().resource::<Shown>();
    let object = shown.file().objects().iter().find(|o| o.name == name);
    shown.entity(object.unwrap().id).unwrap()
}

/// In which states somebody was, one after the other.
#[derive(Default)]
struct Diary(Vec<String>);

impl Diary {
    fn write(&mut self, app: &App, name: &str) {
        let brain = app.world().get::<Brain>(entity(app, name)).unwrap();
        let state = brain.state().unwrap_or_default();
        if self.0.last().is_none_or(|last| last != state) {
            self.0.push(state.to_owned());
        }
    }

    fn count(&self, state: &str) -> usize {
        self.0.iter().filter(|s| *s == state).count()
    }
}

#[test]
fn a_heist_goes_on_without_a_script() {
    let mut app = game(1);
    let names = ["Thief", "Gate", "Inner guard", "Round", "Baker"];
    let mut diaries = names.map(|_| Diary::default());
    for _ in 0..60 * 240 {
        app.run_ticks(1).unwrap();
        for (diary, name) in diaries.iter_mut().zip(names) {
            diary.write(&app, name);
        }
    }
    let [thief, gate, guard, round, baker] = &diaries;
    let shared = app.world().resource::<Shared>();
    let points = (shared.world("stolen"), shared.world("caught"));
    println!(
        "{points:?}\nthief {:?}\nguard {:?}\nround {:?}",
        thief.0, guard.0, round.0
    );
    assert!(thief.count("Sneaks") > 2 && thief.count("Hides") > 0);
    assert!(thief.count("Is caught") + thief.count("Is away") > 2);
    assert!(gate.count("Open") > 1, "{:?}", gate.0);
    assert!(guard.count("Rounds") > 1 && guard.count("Hunts") > 0);
    // Somebody wins, and then it begins again.
    assert!(round.count("Goes on") > 1, "{:?}", round.0);
    assert!(baker.count("Eats") > 1 && baker.count("Sleeps") > 0);
    assert!(matches!(points.0, Thing::Number(stolen) if stolen < 3.0));
}

/// Hash tables have another order in each of the two games, and threads another one in each tick.
#[test]
fn the_same_game_goes_the_same_way_twice() {
    let mut games = [game(7), game(7)];
    let names = [
        "Thief",
        "Outer guard",
        "Inner guard",
        "Yard guard",
        "Drone",
        "Baker",
        "Smith",
        "Weaver",
    ];
    for tick in 0..60 * 120 {
        for app in &mut games {
            app.run_ticks(1).unwrap();
        }
        for name in names {
            let [a, b] = [0, 1].map(|i| {
                let app = &games[i];
                let who = entity(app, name);
                let place = app.world().get::<Transform>(who).copied();
                let brain = app.world().get::<Brain>(who).unwrap();
                (place, brain.state().map(str::to_owned))
            });
            assert_eq!(a, b, "{name} in tick {tick}");
        }
    }
}
