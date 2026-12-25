//! What it costs in a tick when thousands follow a behaviour from a file. The creature is that of
//! the bench "plans", so that both can be compared.

use std::sync::Arc;
use std::time::Instant;

use ae_gem_ai::mind::{Abilities, AddMind, Behaviour, Brain, Ready, Setting, Takes, TaskKind};
use ae_gem_ai::{AiGem, Does, Usable};
use ae_gem_navigation::NavigationGem;
use ae_gem_physics::{Character, Collider, PhysicsGem, Shape};
use astra_engine::prelude::*;

const CREATURE: &str = r#"{
    "values": [{ "name": "hunger", "high": 1 }, { "name": "fear", "high": 1 }, { "name": "meals" }],
    "states": [
        { "name": "Lives", "begins": "best",
            "does": [{ "do": "feel", "hunger": "hunger", "fear": "fear" }] },
        { "name": "Eats", "inside": "Lives", "score": [{ "of": "hunger", "from": 0.2 }], "does": [
            { "do": "wait", "seconds": 0.5 },
            { "do": "set", "value": "hunger", "to": 0 },
            { "do": "add", "value": "meals" }
        ] },
        { "name": "Walks", "inside": "Lives", "score": [{ "of": 0.3 }],
            "does": [{ "do": "step", "far": 0.01 }] },
        { "name": "Flees", "does": [{ "do": "step", "far": 0.05 }] }
    ],
    "ways": [
        { "from": ["Lives"], "to": "Flees", "when": [{ "above": ["fear", 0.95] }] },
        { "from": ["Flees"], "to": "Lives", "when": [{ "above": ["seconds", 0.4] }] }
    ]
}"#;

/// Waits for things that never happen, as a door does.
const DOOR: &str = r#"{
    "states": [{ "name": "Shut" }, { "name": "Open" }],
    "ways": [
        { "from": ["Shut"], "to": "Open", "when": [{ "fired": "touched" }] },
        { "from": ["Open"], "to": "Shut", "when": [{ "above": ["seconds", 3] }] }
    ]
}"#;

/// Always goes on to the next free bench. There is one for every two.
const GUEST: &str = r#"{
    "states": [{ "name": "Sits", "does": [{ "do": "use", "what": "sit", "seconds": 3, "reach": 60 }] }],
    "ways": [{ "from": ["Sits"], "to": "Sits" }]
}"#;

const FEELS: &[Setting] = &[
    Setting::new("hunger", "Hunger", "", Takes::Value),
    Setting::new("fear", "Fear", "", Takes::Value),
];

fn run(name: &str, text: &str, count: u32) {
    let mut app = App::new();
    app.add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_gem(AiGem)
        .add_task(
            TaskKind::new("feel", "Gets hungry and afraid.", FEELS, |me, job| {
                let (hunger, fear) = (me.random() * 0.01, me.random() * 0.005);
                job.add("hunger", hunger);
                job.add("fear", fear);
                Does::Busy
            })
            .endless(),
        )
        .add_task(TaskKind::new(
            "step",
            "Walks.",
            const { &[Setting::number("far", "Far", "", 0.01, (0.0, 1.0), "m")] },
            |me, job| {
                me.walk(Vec3::Z * job.number("far"));
                Does::Busy
            },
        ));
    app.run_ticks(0).unwrap();
    let behaviour = Behaviour::from_text(text).unwrap();
    let can = app.world().resource::<Abilities>();
    let plan = Arc::new(Ready::new(&behaviour, can).unwrap());
    if name == "guests" {
        let floor = Collider::new(Shape::Box(Vec3::new(2000.0, 1.0, 2000.0)));
        app.world_mut()
            .spawn((floor, Transform::at(Vec3::Y * -0.5)));
    }
    // About as many in a square metre, however many there are.
    let side = f64::from(count).sqrt().ceil() as u32;
    for i in 0..count {
        let place = Vec3::new((i % side) as f32 * 3.0, 0.95, (i / side) as f32 * 3.0);
        let brain = (Brain::new("", Arc::clone(&plan)), Transform::at(place));
        let mut one = app.world_mut().spawn(brain);
        if name == "guests" {
            one.insert(Character::default());
        }
        if name == "guests" && i % 2 == 0 {
            let bench = Usable::new(["sit"]);
            app.world_mut()
                .spawn((bench, Transform::at(place + Vec3::X)));
        }
    }
    app.run_ticks(60).unwrap();
    let mut times: Vec<f64> = (0..300)
        .map(|_| {
            let start = Instant::now();
            app.run_ticks(1).unwrap();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!(
        "{count} {name}: whole tick {:.2} ms, 99 % below {:.2}",
        times[150], times[297]
    );
}

fn main() {
    for count in [1_000, 10_000, 50_000] {
        run("creatures", CREATURE, count);
        run("doors", DOOR, count);
        if count < 50_000 {
            run("guests", GUEST, count);
        }
    }
}
