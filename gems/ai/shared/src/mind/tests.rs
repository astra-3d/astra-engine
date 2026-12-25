//! Behaviours in small worlds.

use std::sync::Arc;

use ae_gem_navigation::NavigationGem;
use ae_gem_physics::{Character, Collider, PhysicsGem, Shape};
use astra_engine::prelude::*;
use astra_engine::scene::{Part, SceneFile, SceneFileGem, Shown, Value, show};

use super::*;
use crate::{AiGem, Does, Senses, Side};

fn world() -> App {
    let mut app = App::new();
    app.add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_gem(AiGem)
        .add_gem(SceneFileGem::default())
        .set_tick_rate(TickRate::new(50).unwrap());
    app
}

fn ready(app: &App, text: &str) -> Arc<Ready> {
    let behaviour = Behaviour::from_text(text).unwrap();
    Arc::new(Ready::new(&behaviour, app.world().resource::<Abilities>()).unwrap())
}

/// Somebody who does what a text says.
fn with(text: &str) -> (App, Entity) {
    let mut app = world();
    app.run_ticks(0).unwrap();
    let brain = Brain::new("test", ready(&app, text));
    let who = app.world_mut().spawn(brain).id();
    (app, who)
}

fn brain(app: &App, who: Entity) -> &Brain {
    app.world().get::<Brain>(who).unwrap()
}

fn change(app: &mut App, who: Entity) -> Mut<'_, Brain> {
    app.world_mut().get_mut::<Brain>(who).unwrap()
}

fn run(app: &mut App, ticks: u64) {
    app.run_ticks(ticks).unwrap();
}

const LAMP: &str = r#"{
    "values": [{ "name": "warm", "drifts": 1, "high": 3 }],
    "states": [
        { "name": "Off" },
        { "name": "On" },
        { "name": "Steady", "inside": "On", "does": [{ "do": "wait", "seconds": 1 }] },
        { "name": "Blinks", "inside": "On" }
    ],
    "ways": [
        { "from": ["Off"], "to": "On", "when": [{ "fired": "press" }] },
        { "from": ["On"], "to": "Off", "when": [{ "above": ["seconds", 2] }] },
        { "from": ["Steady"], "to": "Blinks" }
    ]
}"#;

#[test]
fn states_are_inside_of_states() {
    let (mut app, lamp) = with(LAMP);
    run(&mut app, 5);
    assert_eq!(brain(&app, lamp).path(), ["Off"]);
    assert!(!change(&mut app, lamp).fire("nobody waits for this"));
    assert!(change(&mut app, lamp).fire("press"));
    run(&mut app, 1);
    assert_eq!(brain(&app, lamp).path(), ["On", "Steady"]);
    assert_eq!(brain(&app, lamp).tasks(), ["wait"]);
    // Without a condition, it goes on when its tasks are over.
    run(&mut app, 60);
    assert_eq!(brain(&app, lamp).path(), ["On", "Blinks"]);
    assert!(brain(&app, lamp).is_in("On") && !brain(&app, lamp).is_in("Off"));
    let seconds = brain(&app, lamp).seconds_in("On");
    assert!((seconds - 1.2).abs() < 0.03, "{seconds}");
    // The way of the outer state counts for all inside of it.
    run(&mut app, 45);
    assert_eq!(brain(&app, lamp).path(), ["Off"]);
    let trail = brain(&app, lamp).trail();
    let ways: Vec<_> = trail.iter().map(|s| s.way).collect();
    assert_eq!(ways, [None, Some(0), Some(2), Some(1)]);
    // Values go up by themselves, but not too far.
    assert!((brain(&app, lamp).value("warm").number() - 2.22).abs() < 0.05);
    run(&mut app, 100);
    assert_eq!(brain(&app, lamp).value("warm"), Thing::Number(3.0));
}

#[test]
fn an_event_leads_only_once_somewhere() {
    let (mut app, who) = with(
        r#"{ "states": [{ "name": "A" }, { "name": "B" }, { "name": "C" }], "ways": [
            { "from": ["A"], "to": "B", "when": [{ "fired": "next" }] },
            { "from": ["B"], "to": "C", "when": [{ "fired": "next" }] },
            { "from": ["C"], "back": true, "when": [{ "fired": "back" }] }
        ] }"#,
    );
    run(&mut app, 1);
    for wanted in ["B", "C"] {
        change(&mut app, who).fire("next");
        run(&mut app, 3);
        assert_eq!(brain(&app, who).state(), Some(wanted));
    }
    change(&mut app, who).fire("back");
    run(&mut app, 1);
    assert_eq!(brain(&app, who).state(), Some("B"));
}

#[test]
fn tasks_come_one_after_the_other_and_together() {
    const VALUE: &[Setting] = &[Setting::new("value", "Value", "", Takes::Value)];
    let mut app = world();
    let count = |_: &mut One<'_>, job: &mut Job<'_>| {
        job.add("value", 1.0);
        Does::Busy
    };
    let leaves = |_: &mut One<'_>, job: &mut Job<'_>| job.add("value", 100.0);
    app.add_task(TaskKind::new("count", "", VALUE, count).on_leave(leaves));
    app.run_ticks(0).unwrap();
    let text = r#"{ "values": [{ "name": "a" }, { "name": "b" }, { "name": "c" }],
        "states": [{ "name": "Work", "again": true, "does": [
            { "do": "add", "value": "a" },
            { "do": "count", "value": "b", "with_next": true },
            { "do": "wait", "seconds": 0.2 },
            { "do": "add", "value": "c", "more": "a" }
        ] }] }"#;
    let brain = Brain::new("", ready(&app, text));
    let who = app.world_mut().spawn(brain).id();
    run(&mut app, 10);
    let values = |app: &App| {
        let brain = app.world().get::<Brain>(who).unwrap();
        ["a", "b", "c"].map(|name| brain.value(name).number())
    };
    assert_eq!(values(&app), [1.0, 10.0, 0.0]);
    // The one that counts ends with the one that waits, and hears of it.
    run(&mut app, 1);
    assert_eq!(values(&app), [1.0, 111.0, 1.0]);
    // Then all begins again.
    run(&mut app, 11);
    assert_eq!(values(&app), [2.0, 222.0, 3.0]);
}

#[test]
fn a_mistake_is_said_with_its_place() {
    let mut app = world();
    app.run_ticks(0).unwrap();
    let can = app.world().resource::<Abilities>();
    let wrong = |text: &str| {
        let behaviour = Behaviour::from_text(text).unwrap();
        Ready::new(&behaviour, can).unwrap_err().to_string()
    };
    for (text, wanted) in [
        (r#"{}"#, "it has no state"),
        (
            r#"{ "states": [{ "name": "A", "does": [{ "do": "sing" }] }] }"#,
            "A: there is no task \"sing\"",
        ),
        (
            r#"{ "states": [{ "name": "A", "does": [{ "do": "wait", "minutes": 1 }] }] }"#,
            "A: there is no setting \"minutes\"",
        ),
        (
            r#"{ "states": [{ "name": "A" }], "ways": [{ "from": ["A"], "to": "B" }] }"#,
            "B: there is no state \"B\"",
        ),
        (
            r#"{ "states": [{ "name": "A", "inside": "A" }] }"#,
            "A: it is inside of too many others",
        ),
        (
            r#"{ "states": [{ "name": "A" }], "ways": [
                { "from": ["A"], "to": "A", "when": [{ "on": "hunger" }] }] }"#,
            "A: there is no value \"hunger\"",
        ),
    ] {
        assert_eq!(wrong(text), wanted);
    }
}

#[test]
fn a_file_is_read_and_written_as_it_was() {
    let text = r#"{
  "values": [
    {
      "name": "route",
      "holds": "target"
    }
  ],
  "states": [
    {
      "name": "Walk",
      "does": [
        {
          "do": "patrol",
          "route": "route",
          "speed": 1.5
        }
      ],
      "score": [
        {
          "of": "enemy",
          "from": 1.0,
          "to": 0.0
        }
      ]
    }
  ],
  "ways": [
    {
      "to": "Walk",
      "when": [
        {
          "any": [
            {
              "above": [
                "speed",
                2.0
              ]
            },
            {
              "none": [
                {
                  "on": "enemy"
                }
              ]
            }
          ]
        }
      ]
    }
  ]
}"#;
    assert_eq!(Behaviour::from_text(text).unwrap().to_text(), text);
}

#[test]
fn the_best_state_is_chosen() {
    let (mut app, who) = with(
        r#"{ "values": [{ "name": "hunger" }, { "name": "tired", "first": 0.5 }], "begins": "best",
            "states": [
                { "name": "Eat", "score": [{ "of": "hunger" }] },
                { "name": "Sleep", "does": [{ "do": "wait", "seconds": 1 }, { "do": "set", "value": "tired", "to": 0 }],
                    "score": [{ "of": "tired" }] },
                { "name": "Play", "score": [{ "of": 0.2 }] }
            ] }"#,
    );
    run(&mut app, 2);
    assert_eq!(brain(&app, who).state(), Some("Sleep"));
    // A little better is not enough.
    change(&mut app, who).set("hunger", 0.55);
    run(&mut app, 25);
    assert_eq!(brain(&app, who).state(), Some("Sleep"));
    // When it is done, it chooses again, now that it is no longer tired.
    run(&mut app, 60);
    assert_eq!(brain(&app, who).state(), Some("Eat"));
    change(&mut app, who).set("hunger", 0.0);
    run(&mut app, 20);
    assert_eq!(brain(&app, who).state(), Some("Play"));
    change(&mut app, who).set("tired", 1.0);
    run(&mut app, 20);
    assert_eq!(brain(&app, who).state(), Some("Sleep"));
}

#[test]
fn other_files_can_be_inside() {
    let inner = Behaviour::from_text(
        r#"{ "values": [{ "name": "shots" }], "states": [
            { "name": "Aim", "does": [{ "do": "add", "value": "shots" }] },
            { "name": "Reload", "does": [{ "do": "wait", "seconds": 9 }] }
        ], "ways": [{ "from": ["Aim"], "to": "Reload" }] }"#,
    )
    .unwrap();
    let outer =
        Behaviour::from_text(r#"{ "states": [{ "name": "Fight", "file": "gun" }], "ways": [] }"#)
            .unwrap();
    let load = |file: &str| {
        assert_eq!(file, "gun");
        Ok(inner.clone())
    };
    let whole = outer.whole(&load).unwrap();
    let mut app = world();
    app.run_ticks(0).unwrap();
    let plan = Ready::new(&whole, app.world().resource::<Abilities>()).unwrap();
    let who = app.world_mut().spawn(Brain::new("", Arc::new(plan))).id();
    run(&mut app, 3);
    assert_eq!(brain(&app, who).path(), ["Fight", "Fight/Reload"]);
    assert_eq!(brain(&app, who).value("shots"), Thing::Number(1.0));
    // One that is inside of itself is not read for ever.
    let round = Behaviour::from_text(r#"{ "states": [{ "name": "A", "file": "a" }] }"#).unwrap();
    let again = round.clone();
    let error = round.whole(&|_| Ok(again.clone())).unwrap_err();
    assert_eq!(error.to_string(), "A: a file is inside of itself");
}

#[test]
fn squads_and_the_world_share_values() {
    let text = r#"{
        "values": [
            { "name": "alarm", "whose": "squad" },
            { "name": "slain", "whose": "world" },
            { "name": "clock", "whose": "world", "drifts": 1 }
        ],
        "states": [{ "name": "Calm" }, { "name": "Dies", "does": [{ "do": "add", "value": "slain" }] }],
        "ways": [{ "from": ["Calm"], "to": "Dies", "when": [{ "on": "alarm" }] }]
    }"#;
    let mut app = world();
    app.run_ticks(0).unwrap();
    let plan = ready(&app, text);
    let all: Vec<Entity> = (0..100)
        .map(|i| {
            let squad = crate::Squad::new(if i % 2 == 0 { "Even" } else { "Odd" });
            let brain = Brain::new("", Arc::clone(&plan));
            app.world_mut().spawn((brain, squad)).id()
        })
        .collect();
    run(&mut app, 50);
    change(&mut app, all[0]).set("alarm", 1.0);
    run(&mut app, 5);
    let count = |state: &str| {
        let is_in = |who: &&Entity| brain(&app, **who).state() == Some(state);
        all.iter().filter(is_in).count()
    };
    assert_eq!((count("Dies"), count("Calm")), (50, 50));
    let shared = app.world().resource::<Shared>();
    // Fifty have added to it in the same tick.
    assert_eq!(shared.world("slain"), Thing::Number(50.0));
    // A hundred know the clock, and it still goes as fast as others.
    assert!((shared.world("clock").number() - 1.1).abs() < 0.03);
}

script! {
    struct Worker {
        asked: u32,
        states: Vec<Vec3>,
        entered: i32,
    }
}

impl Script for Worker {
    fn start(&mut self, me: &mut Me) {
        // One script hears both.
        me.listen(|own: &mut Self, me, asked: &Asked| {
            own.asked += 1;
            if own.asked >= 3 {
                asked.answer(me, Does::Done);
            }
        });
        me.listen(|own: &mut Self, _, entered: &Entered| {
            own.entered += i32::from(entered.is("Rests"));
        });
    }
}

#[test]
fn scenes_have_behaviours_and_scripts_do_tasks() {
    let folder = std::env::temp_dir().join(format!("astra-mind-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let text = r#"{ "values": [{ "name": "life", "first": 1 }, { "name": "friend", "holds": "target" }],
        "states": [
            { "name": "Works", "does": [{ "do": "ask a script", "what": "dig" }] },
            { "name": "Rests", "does": [{ "do": "move", "by": [0, 2, 0], "speed": 4 }] }
        ], "ways": [{ "from": ["Works"], "to": "Rests" }] }"#;
    std::fs::write(folder.join("worker.abehaviour"), text).unwrap();
    let mut app = world();
    app.add_script::<Worker>();
    app.run_ticks(0).unwrap();
    let mut scene = SceneFile::default();
    let friend = scene.add("Friend", None, vec![]);
    let value = |pairs: &[(&str, Value)]| {
        let pairs = pairs.iter().map(|(k, v)| ((*k).to_owned(), v.clone()));
        Value::Group {
            group: pairs.collect(),
        }
    };
    let list = vec![
        value(&[("name", "life".into()), ("number", 7.0.into())]),
        value(&[
            ("name", "friend".into()),
            ("is", "An object".into()),
            ("object", Value::Object { object: friend }),
        ]),
    ];
    let part = Part::new(BEHAVIOUR)
        .with("file", "worker.abehaviour".into())
        .with("values", Value::List { list });
    let worker = scene.add("Worker", None, vec![part, Part::new("Worker")]);
    show(app.world_mut(), &scene, &folder);
    run(&mut app, 2);
    let shown = app.world().resource::<Shown>();
    let (worker, friend) = (shown.entity(worker).unwrap(), shown.entity(friend).unwrap());
    assert_eq!(brain(&app, worker).value("life"), Thing::Number(7.0));
    assert_eq!(brain(&app, worker).value("friend"), Thing::Object(friend));
    assert_eq!(brain(&app, worker).state(), Some("Works"));
    run(&mut app, 40);
    assert_eq!(brain(&app, worker).state(), Some("Rests"));
    let mut me = Me::of(app.world_mut(), worker);
    assert!((me.position().y - 2.0).abs() < 1e-3, "{}", me.position());
    let script = me.script::<Worker>().unwrap();
    assert_eq!((script.asked, script.entered), (3, 1));
    // The editor changes it while the game runs.
    let mut other = Behaviour::from_text(text).unwrap();
    other.states[1].does.clear();
    other.states.push(super::State {
        name: "Gone".into(),
        ..super::State::default()
    });
    change_behaviour(app.world_mut(), "worker.abehaviour", &other).unwrap();
    run(&mut app, 1);
    assert_eq!(brain(&app, worker).state(), Some("Rests"));
    assert_eq!(brain(&app, worker).value("life"), Thing::Number(7.0));
    assert!(change(&mut app, worker).go("Gone"));
    run(&mut app, 1);
    let kept = brain(&app, worker).keep();
    assert_eq!((&*kept.state, kept.values["life"]), ("Gone", 7.0));
    std::fs::remove_dir_all(&folder).unwrap();
}

const HUNTER: &str = r#"{
    "states": [
        { "name": "Waits", "does": [{ "do": "wander", "radius": 3 }] },
        { "name": "Hunts", "does": [
            { "do": "face", "always": true, "with_next": true },
            { "do": "go to", "to": "enemy", "speed": 4, "near": 1.5 }
        ] },
        { "name": "Strikes", "does": [{ "do": "wait", "seconds": 0.3 }] }
    ],
    "ways": [
        { "from": ["Waits"], "to": "Hunts", "when": [{ "on": "enemy" }] },
        { "from": ["Hunts"], "to": "Strikes", "when": [{ "below": ["enemy distance", 2] }] },
        { "from": ["Hunts", "Strikes"], "to": "Waits", "when": [{ "off": "enemy" }] },
        { "from": ["Strikes"], "to": "Hunts" }
    ]
}"#;

fn hunt(count: usize) -> (App, Vec<Entity>) {
    let mut app = world();
    app.run_ticks(0).unwrap();
    let floor = Collider::new(Shape::Box(Vec3::new(80.0, 1.0, 80.0)));
    app.world_mut()
        .spawn((floor, Transform::at(Vec3::Y * -0.5)));
    let prey = (
        Character::default(),
        Side::new("Prey"),
        Transform::at(Vec3::new(0.0, 0.95, -9.0)),
    );
    app.world_mut().spawn(prey);
    let plan = ready(&app, HUNTER);
    let all = (0..count).map(|i| {
        let place = Vec3::new(i as f32 * 1.5 - count as f32 * 0.75, 0.95, 5.0);
        let body = (
            Character::default(),
            Side::new("Hunters"),
            Senses::default(),
        );
        let brain = Brain::new("", Arc::clone(&plan));
        app.world_mut()
            .spawn((body, brain, Transform::at(place)))
            .id()
    });
    let all = all.collect();
    Me::of(app.world_mut(), Entity::PLACEHOLDER).set_seed(7);
    (app, all)
}

#[test]
fn a_hunter_finds_and_strikes() {
    let (mut app, all) = hunt(1);
    let mut strikes = 0;
    let mut before = None;
    for _ in 0..50 * 12 {
        run(&mut app, 1);
        let now = brain(&app, all[0]).state().map(str::to_owned);
        strikes += u32::from(now != before && now.as_deref() == Some("Strikes"));
        before = now;
    }
    assert!(strikes > 5, "{strikes}");
}

#[test]
fn the_same_input_gives_the_same_result() {
    let places = || {
        let (mut app, all) = hunt(30);
        run(&mut app, 300);
        let place = |who: &Entity| app.world().get::<Transform>(*who).unwrap().translation;
        all.iter().map(place).collect::<Vec<_>>()
    };
    assert_eq!(places(), places());
}

#[test]
fn the_examples_of_the_manual_can_be_followed() {
    let mut app = world();
    app.run_ticks(0).unwrap();
    // Git may have put the line ends of Windows into it.
    let manual = include_str!("../../../../../docs/manual/behaviour.md").replace('\r', "");
    let mut count = 0;
    for text in manual.split("```json\n").skip(1) {
        ready(&app, text.split("```").next().unwrap());
        count += 1;
    }
    assert!(count >= 2);
}

#[test]
fn somebody_uses_a_thing_and_the_thing_knows() {
    let mut app = world();
    let floor = Collider::new(Shape::Box(Vec3::new(60.0, 1.0, 60.0)));
    app.world_mut()
        .spawn((floor, Transform::at(Vec3::Y * -0.5)));
    app.run_ticks(0).unwrap();
    let well = r#"{
        "values": [{ "name": "uses" }, { "name": "last", "holds": "target" }],
        "states": [
            { "name": "Free" },
            { "name": "Used", "does": [
                { "do": "add", "value": "uses" },
                { "do": "remember", "value": "last", "what": "who" }
            ] }
        ],
        "ways": [
            { "from": ["Free"], "to": "Used", "when": [{ "fired": "used" }] },
            { "from": ["Used"], "to": "Free", "when": [{ "fired": "left" }] }
        ]
    }"#;
    let thirsty = r#"{
        "states": [
            { "name": "Drinks", "does": [{ "do": "use", "what": "drink", "seconds": 1 }] },
            { "name": "Happy", "does": [{ "do": "appear", "at": "home" }] },
            { "name": "Sad" }
        ],
        "ways": [
            { "from": ["Drinks"], "to": "Sad", "when": [{ "on": "failed" }] },
            { "from": ["Drinks"], "to": "Happy" }
        ]
    }"#;
    let well = Brain::new("well", ready(&app, well));
    let usable = crate::Usable::new(["drink"]).with_spot(Vec3::Z * -1.5, 180.0);
    let place = Transform::at(Vec3::new(6.0, 0.9, 0.0));
    let well = app.world_mut().spawn((well, usable, place)).id();
    let thirsty = ready(&app, thirsty);
    let somebody = |x: f32| {
        let place = Transform::at(Vec3::new(x, 0.95, 4.0));
        (
            Brain::new("one", thirsty.clone()),
            Character::default(),
            place,
        )
    };
    let one = app.world_mut().spawn(somebody(5.0)).id();
    let two = app.world_mut().spawn(somebody(-15.0)).id();
    run(&mut app, 205);
    assert_eq!(brain(&app, one).state(), Some("Drinks"));
    assert_eq!(brain(&app, well).state(), Some("Used"));
    assert_eq!(brain(&app, well).value("last"), Thing::Object(one));
    // It stands before the well and looks at it.
    let at = app.world().get::<Transform>(one).unwrap();
    assert!(
        (at.translation - Vec3::new(6.0, 0.9, -1.5)).length() < 0.4,
        "{at:?}"
    );
    assert!(
        (at.rotation * Vec3::NEG_Z - Vec3::Z).length() < 0.1,
        "{at:?}"
    );
    run(&mut app, 100);
    assert_eq!(brain(&app, one).state(), Some("Happy"));
    let at = app.world().get::<Transform>(one).unwrap().translation;
    assert!((at - Vec3::new(5.0, 0.95, 4.0)).length() < 0.2, "{at}");
    // There was only one place, and nobody else has a well.
    assert_eq!(brain(&app, two).state(), Some("Sad"));
    assert_eq!(brain(&app, well).value("uses").number(), 1.0);
    assert_eq!(brain(&app, well).state(), Some("Free"));
}
