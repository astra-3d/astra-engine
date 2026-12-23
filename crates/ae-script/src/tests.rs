//! Scripts in a small game.

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use ae_app::App;
use ae_ecs::prelude::*;
use ae_platform::{Input, KeyCode};
use ae_render::{SceneGem, Smooth};
use ae_scene::{Holds, Part, PartKinds, Place, SceneFile, SceneFileGem, Shown, Value, show};
use ae_world::Transform;
use ae_world::glam::Vec3;

use crate::{AddScript, Hue, Me, Script, script};

/// What scripts have said, with a name for each test, as tests run at the same time.
static SAID: Mutex<Vec<(String, &str)>> = Mutex::new(Vec::new());
fn said(who: &str) -> Vec<&'static str> {
    let said = SAID.lock().unwrap();
    said.iter()
        .filter(|(w, _)| w == who)
        .map(|(_, s)| *s)
        .collect()
}

script! {
    /// Says what happens
    /// to it.
    ///
    /// Not for people.
    struct Speaks {
        /// Under which name.
        who: String = "nobody".into(),
        ticks: u32,
        /// When it goes.
        #[range(0..=100)]
        ends_after: u32 = 100,
    }
}
impl Speaks {
    fn say(&self, what: &'static str) {
        SAID.lock().unwrap().push((self.who.clone(), what));
    }
}
impl Script for Speaks {
    fn start(&mut self, _: &mut Me) {
        self.say("start");
    }
    fn update(&mut self, _: &mut Me) {
        self.say("update");
    }
    fn fixed_update(&mut self, me: &mut Me) {
        self.say("tick");
        self.ticks += 1;
        if self.ticks == self.ends_after {
            me.destroy();
            assert!(me.is_there(), "not in the middle of this");
        }
    }
    fn on_destroy(&mut self, me: &mut Me) {
        assert!(me.is_there());
        self.say("end");
    }
}

script! {
    pub struct Walks {
        /// How fast it is.
        #[range(0.0..=50.0)]
        #[unit("m/s")]
        pub speed: f32 = 2.0,
        way: Vec3 = Vec3::X,
        lives: i32 = 3,
        is_fast: bool = false,
        paint: Hue = Hue::hex(0xFF0000),
        target: Option<Entity>,
        jumps: u32,
    }
}
impl Script for Walks {
    fn start(&mut self, me: &mut Me) {
        self.target = me.find("Target");
    }
    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::Space) {
            self.jumps += 1;
            me.spawn("Ball", me.position()).unwrap();
        }
    }
    fn fixed_update(&mut self, me: &mut Me) {
        me.walk(self.way * self.speed * me.delta());
        if let Some(target) = self.target {
            let at = me.position();
            me.other(target).set_position(at + Vec3::Y);
            if let Some(speaks) = me.other(target).script::<Speaks>() {
                speaks.who = "changed".into();
            }
        }
    }
}

fn app() -> App {
    let mut app = App::new();
    app.add_gem(SceneFileGem::default()).add_gem(SceneGem);
    app.add_script::<Speaks>().add_script::<Walks>();
    app.run_ticks(0).unwrap();
    app
}
fn seen(app: &mut App, file: &SceneFile) {
    show(app.world_mut(), file, Path::new(""));
}
fn speaks(who: &str) -> Part {
    Part::new("Speaks").with("who", Value::Text(who.into()))
}
fn frame(app: &mut App) {
    app.world_mut().run_schedule(ae_app::Update);
    app.world_mut().resource_mut::<Input>().end_frame();
}

#[test]
fn the_times_come_in_their_order() {
    let mut app = app();
    let mut file = SceneFile::default();
    let id = file.add("A", None, vec![speaks("order")]);
    file.add(
        "B",
        None,
        vec![speaks("short").with("ends_after", Value::Number(1.0))],
    );
    seen(&mut app, &file);
    assert!(said("order").is_empty());
    app.run_ticks(1).unwrap();
    frame(&mut app);
    // Being turned off is the end, and being turned on another beginning.
    file.get_mut(id).unwrap().parts[0].off = true;
    seen(&mut app, &file);
    frame(&mut app);
    assert_eq!(said("order"), ["start", "tick", "update", "end"]);
    file.get_mut(id).unwrap().parts[0].off = false;
    seen(&mut app, &file);
    frame(&mut app);
    crate::end(app.world_mut());
    assert_eq!(said("order")[4..], ["start", "update", "end"]);
    assert_eq!(said("short"), ["start", "tick", "end"]);
}

#[test]
fn a_script_reaches_the_world() {
    let mut app = app();
    let mut file = SceneFile::default();
    let walker = file.add("Walker", None, vec![Part::new("Walks")]);
    let stays = speaks("before").with("ends_after", Value::Number(0.0));
    let target = file.add("Target", None, vec![stays]);
    let ball = file.add("Ball", None, vec![speaks("ball")]);
    file.get_mut(ball).unwrap().off = true;
    file.get_mut(walker).unwrap().place = Place::at([500.0, 0.0, 0.0]);
    seen(&mut app, &file);
    let period = app.world().resource::<ae_app::TickTime>().delta;
    let ticks = (Duration::from_secs(10).as_secs_f64() / period.as_secs_f64()).round();
    app.run_ticks(ticks as u64).unwrap();
    let entity = |app: &App, id| app.world().resource::<Shown>().entity(id).unwrap();
    let (w, t) = (entity(&app, walker), entity(&app, target));
    let at = |app: &mut App, e| Me::new(app.world_mut(), e, false).position();
    // Over the edge of a sector.
    assert!(at(&mut app, w).distance(Vec3::new(520.0, 0.0, 0.0)) < 1e-2);
    assert!(at(&mut app, t).distance(Vec3::new(520.0, 1.0, 0.0)) < 0.2);
    assert!(app.world().get::<Smooth>(w).is_some());
    assert!(!said("changed").is_empty());

    // Settings change while it runs, and what it knows stays.
    file.get_mut(walker).unwrap().parts[0] = Part::new("Walks").with("speed", Value::Number(1e9));
    app.world_mut()
        .resource_mut::<Input>()
        .set_key(KeyCode::Space, true);
    frame(&mut app);
    seen(&mut app, &file);
    frame(&mut app);
    let mut me = Me::new(app.world_mut(), w, false);
    let walks = me.script::<Walks>().unwrap();
    assert_eq!((walks.speed, walks.jumps), (50.0, 1));
    assert_eq!(said("ball"), ["start", "update"]);
}

#[test]
fn the_editor_sees_the_fields() {
    let app = app();
    let kinds = app.world().resource::<PartKinds>();
    let speaks = kinds.get("Speaks").unwrap();
    assert_eq!(speaks.about, "Says what happens to it.");
    assert!(speaks.source.unwrap().ends_with("tests.rs"));
    let walks = kinds.get("Walks").unwrap();
    let keys: Vec<_> = walks.properties.iter().map(|p| p.key).collect();
    assert_eq!(keys, ["speed", "way", "lives", "is_fast", "paint"]);
    assert_eq!(walks.property("is_fast").unwrap().label, "Is fast");
    let speed = Holds::Number {
        default: 2.0,
        range: (0.0, 50.0),
        unit: "m/s",
    };
    assert_eq!(walks.property("speed").unwrap().holds, speed);
    let paint = walks.property("paint").unwrap().holds;
    assert_eq!(paint, Holds::Color([1.0, 0.0, 0.0]));
}

#[test]
fn places_and_turns_are_as_one_expects() {
    let mut app = app();
    let entity = app.world_mut().spawn(Transform::IDENTITY).id();
    let mut me = Me::new(app.world_mut(), entity, false);
    me.turn(Vec3::Y * 90.0);
    me.walk_ahead(Vec3::NEG_Z * 2.0);
    assert!(me.position().distance(Vec3::new(-2.0, 0.0, 0.0)) < 1e-5);
    me.look_at(Vec3::new(-2.0, 0.0, 5.0));
    assert!(me.forward().distance(Vec3::Z) < 1e-5 && me.right().distance(Vec3::NEG_X) < 1e-5);
    me.set_position(Vec3::splat(f32::NAN));
    me.look_at(me.position());
    assert!(me.position().is_finite() && me.rotation().is_finite());
}
