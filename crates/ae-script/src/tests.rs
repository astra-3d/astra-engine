//! Scripts in a small game.

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use ae_app::App;
use ae_ecs::prelude::*;
use ae_input::{Input, KeyCode};
use ae_look::Smooth;
use ae_scene::{Holds, Part, PartKinds, Place, SceneFile, SceneFileGem, Shown, Value, show};
use ae_world::Transform;
use ae_world::glam::Vec3;

use crate::{
    AddScript, Control, Controls, Hue, Me, One, Press, Saves, Script, Signal, Signals, Target,
    Timer, choices, group, script,
};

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
    app.add_gem(SceneFileGem::default());
    app.insert_resource(Saves::nowhere());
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

/// Something hurts.
struct Damage(i32);
/// Everybody goes home.
struct Over;

choices! {
    enum Mood {
        Asleep,
        /// Walks about.
        OnPatrol,
        Angry,
    }
}

script! {
    struct Guard {
        mood: Mood = Mood::OnPatrol,
        friend: Target = Target::NONE,
        life: i32,
        rings: Vec<u64>,
        parts: Vec<f32>,
        clock: Timer,
        late: Option<Vec3>,
    }
}
impl Guard {
    fn hurt(&mut self, me: &mut Me, damage: &Damage) {
        self.life -= damage.0;
        // An answer goes the other way, and does not end.
        if let Some(friend) = me.target(self.friend) {
            me.send(friend, Damage(1));
        }
    }
    fn ring(&mut self, me: &mut Me) {
        self.rings.push(tick(me));
        if self.rings.len() == 4 {
            me.cancel(self.clock);
        }
    }
}
fn tick(me: &Me) -> u64 {
    me.resource::<ae_app::TickTime>().unwrap().tick
}
impl Script for Guard {
    fn start(&mut self, me: &mut Me) {
        me.listen(Self::hurt);
        me.listen(|guard: &mut Self, _, _: &Over| guard.mood = Mood::Asleep);
    }
    fn late_update(&mut self, me: &mut Me) {
        self.late = me.parent().map(|p| me.other(p).position());
    }
}

/// Two guards, the second inside of the first, that are each other's friends.
fn guards(app: &mut App) -> [Entity; 2] {
    let mut file = SceneFile::default();
    let a = file.add("A", None, vec![]);
    let b = file.add("B", Some(a), vec![]);
    for (own, other) in [(a, b), (b, a)] {
        let part = Part::new("Guard").with("friend", Value::Object { object: other });
        file.get_mut(own).unwrap().parts = vec![part];
    }
    seen(app, &file);
    app.run_ticks(1).unwrap();
    [a, b].map(|id| app.world().resource::<Shown>().entity(id).unwrap())
}
fn guard<R>(app: &mut App, entity: Entity, look: impl FnOnce(&mut Guard) -> R) -> R {
    look(
        Me::new(app.world_mut(), entity, false)
            .script::<Guard>()
            .unwrap(),
    )
}
fn me(app: &mut App, entity: Entity) -> Me<'_> {
    Me::new(app.world_mut(), entity, false)
}

#[test]
fn timers_ring_on_time_and_only_for_those_who_set_them() {
    let mut app = app();
    app.add_script::<Guard>();
    let [a, b] = guards(&mut app);
    let second = (1.0
        / app
            .world()
            .resource::<ae_app::TickTime>()
            .delta
            .as_secs_f64())
    .round();
    let start = tick(&me(&mut app, a));
    let clock = me(&mut app, a).every(0.5, Guard::ring);
    guard(&mut app, a, |g| g.clock = clock);
    me(&mut app, a).after(1.0, |g: &mut Guard, me| g.life = tick(me) as i32);
    let never = me(&mut app, a).after(1.0, |_: &mut Guard, _| panic!("it was cancelled"));
    me(&mut app, a).cancel(never);
    me(&mut app, b).after(1.0, |_: &mut Guard, _| panic!("it is gone"));
    // Without such a script there is nothing to wait for.
    let none = me(&mut app, a).after(1.0, |_: &mut Speaks, _| {});
    assert_eq!(none, Timer::default());
    assert!(me(&mut app, a).is_waiting(clock) && !me(&mut app, a).is_waiting(never));
    me(&mut app, b).turn_off("Guard");
    me(&mut app, b).turn_on("Guard");
    app.run_ticks(5 * second as u64).unwrap();
    let after = |seconds: f64| start + (seconds * second).round() as u64;
    let expected = [0.5, 1.0, 1.5, 2.0].map(after);
    let (rings, life) = guard(&mut app, a, |g| (g.rings.clone(), g.life));
    assert_eq!(rings, expected);
    assert_eq!(life as u64, after(1.0));
    assert!(!me(&mut app, a).is_waiting(clock));
}

#[test]
fn a_course_ends_at_exactly_one() {
    let mut app = app();
    app.add_script::<Guard>();
    let [a, _] = guards(&mut app);
    me(&mut app, a).over(0.5, |g: &mut Guard, _, part| g.parts.push(part));
    for _ in 0..60 {
        app.run_ticks(1).unwrap();
        frame(&mut app);
    }
    let parts = guard(&mut app, a, |g| g.parts.clone());
    assert!(parts.is_sorted() && parts.len() > 2, "{parts:?}");
    assert_eq!(parts.iter().filter(|p| **p == 1.0).count(), 1);
}

#[test]
fn messages_reach_those_who_listen() {
    let mut app = app();
    app.add_script::<Guard>();
    let [a, b] = guards(&mut app);
    me(&mut app, a).send(b, Damage(10));
    me(&mut app, a).send(b, "nobody listens to texts");
    app.run_ticks(1).unwrap();
    assert_eq!(guard(&mut app, b, |g| g.life), -10);
    app.run_ticks(3).unwrap();
    assert!(guard(&mut app, a, |g| g.life) < 0, "it was answered");
    assert_eq!(guard(&mut app, a, |g| g.mood), Mood::OnPatrol);
    me(&mut app, a).send_all(Over);
    app.run_ticks(1).unwrap();
    for entity in [a, b] {
        assert_eq!(guard(&mut app, entity, |g| g.mood), Mood::Asleep);
    }
    // A script that is off hears nothing, and begins anew when it is on again.
    me(&mut app, b).turn_off("Guard");
    me(&mut app, b).send(b, Damage(1));
    app.run_ticks(1).unwrap();
    assert!(me(&mut app, b).script::<Guard>().is_none());
    me(&mut app, b).turn_on("Guard");
    app.run_ticks(2).unwrap();
    assert_eq!(guard(&mut app, b, |g| g.mood), Mood::OnPatrol);
}

#[test]
fn a_script_finds_its_family_and_others() {
    let mut app = app();
    app.add_script::<Guard>();
    let [a, b] = guards(&mut app);
    me(&mut app, a).set_position(Vec3::new(0.0, 0.0, 3.0));
    frame(&mut app);
    assert_eq!(
        guard(&mut app, b, |g| g.late),
        Some(Vec3::new(0.0, 0.0, 3.0))
    );
    let mut me = me(&mut app, a);
    assert_eq!((me.children(), me.child("B")), (vec![b], Some(b)));
    assert_eq!(me.nearest::<Guard>(10.0), Some(b));
    assert_eq!(me.all::<Guard>().len(), 2);
    assert!(!me.set_parent(Some(b)));
    assert!(me.other(b).set_parent(None) && me.children().is_empty());
    assert!(!me.move_towards(Vec3::ZERO, 1.0));
    assert!((me.distance_to(b) - 1.0).abs() < 1e-5);
    assert!(me.move_towards(Vec3::ZERO, 5.0));
    me.turn_towards(Vec3::X * 9.0, 30.0);
    let turned = me.forward().angle_between(Vec3::NEG_Z).to_degrees();
    assert!((turned - 30.0).abs() < 0.1, "{turned}");
}

#[test]
fn a_script_changes_parts_and_hides_things() {
    let mut app = app();
    let mut file = SceneFile::default();
    let lamp = file.add("Lamp", None, vec![Part::new("light")]);
    let shade = file.add("Shade", Some(lamp), vec![Part::new("shape")]);
    seen(&mut app, &file);
    let [lamp, shade] = [lamp, shade].map(|id| app.world().resource::<Shown>().entity(id).unwrap());
    let mut me = me(&mut app, lamp);
    assert!(me.set("light", "strength", 7.5) && !me.set("light", "taste", 1.0));
    assert_eq!(me.setting::<f32>("light", "strength"), Some(7.5));
    assert_eq!(me.setting::<bool>("light", "strength"), None);
    assert!(me.other(shade).set("shape", "color", Hue::hex(0xFF0000)));
    me.hide();
    assert!(me.is_hidden() && me.other(shade).is_hidden());
    me.show();
    assert!(!me.other(shade).is_hidden());
}

script! {
    struct Traveller {}
}
impl Script for Traveller {
    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::KeyR) {
            me.restart_scene();
        }
        if me.key_pressed(KeyCode::KeyN) {
            me.open_scene("next.ascene");
        }
        me.set_game_speed(0.0);
    }
}

#[test]
fn scenes_begin_again_and_lead_to_others() {
    let folder = std::env::temp_dir().join(format!("ae-script-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut next = SceneFile::default();
    next.add("Cave", None, vec![]);
    next.write(folder.join("next.ascene")).unwrap();
    let mut app = app();
    app.add_script::<Traveller>();
    let mut file = SceneFile::default();
    let id = file.add("Hero", None, vec![Part::new("Traveller")]);
    show(app.world_mut(), &file, &folder);
    app.run_ticks(1).unwrap();
    let hero = app.world().resource::<Shown>().entity(id).unwrap();
    let press = |app: &mut App, key| {
        app.world_mut().resource_mut::<Input>().set_key(key, true);
        frame(app);
    };
    press(&mut app, KeyCode::KeyR);
    let again = app.world().resource::<Shown>().entity(id).unwrap();
    assert!(app.world().get_entity(hero).is_err() && again != hero);
    assert_eq!(me(&mut app, again).game_speed(), 1.0);
    frame(&mut app);
    // Without ticks a new script has to start all the same.
    assert_eq!(me(&mut app, again).game_speed(), 0.0);
    press(&mut app, KeyCode::KeyN);
    assert!(me(&mut app, again).find("Cave").is_some());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn chance_is_fair_and_can_be_repeated() {
    let mut app = app();
    let entity = app.world_mut().spawn(Transform::IDENTITY).id();
    let mut me = me(&mut app, entity);
    let rolls = |me: &mut Me| -> Vec<i32> {
        me.set_seed(7);
        (0..6000).map(|_| me.random_whole(1..=6)).collect()
    };
    let (first, second) = (rolls(&mut me), rolls(&mut me));
    assert_eq!(first, second);
    for side in 1..=6 {
        let count = first.iter().filter(|r| **r == side).count();
        assert!((850..1150).contains(&count), "{side}: {count}");
    }
    assert!((0..1000).all(|_| (2.0..=3.0).contains(&me.random_in(2.0..=3.0))));
    assert!((me.random_way().length() - 1.0).abs() < 1e-5);
    assert_eq!(me.pick::<i32>(&[]), None);
    let extremes = me.random_whole(i32::MIN..=i32::MAX);
    assert!(me.random_whole(extremes..=extremes) == extremes);
}

#[test]
fn choices_become_a_list_with_the_default_first() {
    let mut app = app();
    app.add_script::<Guard>();
    let kinds = app.world().resource::<PartKinds>();
    let guard_kind = kinds.get("Guard").unwrap();
    let mood = guard_kind.property("mood").unwrap().holds;
    assert_eq!(mood, Holds::Choice(&["On Patrol", "Asleep", "Angry"]));
    let mut file = SceneFile::default();
    let part = Part::new("Guard").with("mood", "Angry".into());
    let id = file.add("A", None, vec![part]);
    seen(&mut app, &file);
    let entity = app.world().resource::<Shown>().entity(id).unwrap();
    assert_eq!(guard(&mut app, entity, |g| g.mood), Mood::Angry);
    assert_eq!(Mood::ALL.len(), 3);
}

script! {
    struct Menu {
        heard: Vec<(String, f32)>,
    }
}
impl Script for Menu {
    fn on_click(&mut self, me: &mut Me, button: Entity) {
        self.heard.push((me.other(button).name().into(), 0.0));
    }
    fn on_change(&mut self, me: &mut Me, slider: Entity, value: f32) {
        self.heard.push((me.other(slider).name().into(), value));
    }
}

#[test]
fn a_menu_hears_everything_inside_of_it() {
    let mut app = app();
    app.add_script::<Menu>();
    let mut file = SceneFile::default();
    let menu = file.add("Menu", None, vec![Part::new("Menu")]);
    let row = file.add("Row", Some(menu), vec![]);
    let play = file.add("Play", Some(row), vec![]);
    let other = file.add("Other", None, vec![]);
    seen(&mut app, &file);
    let [menu, play, other] =
        [menu, play, other].map(|id| app.world().resource::<Shown>().entity(id).unwrap());
    let signals = vec![
        (play, Signal::Clicked),
        (other, Signal::Clicked),
        (play, Signal::Changed(0.5)),
    ];
    app.world_mut().resource_mut::<Signals>().0 = signals;
    frame(&mut app);
    let mut me = me(&mut app, menu);
    let heard = &me.script::<Menu>().unwrap().heard;
    assert_eq!(*heard, [("Play".into(), 0.0), ("Play".into(), 0.5)]);
}

#[test]
fn saved_values_are_there_the_next_time() {
    let folder = std::env::temp_dir().join(format!("ae-saves-{}", std::process::id()));
    let path = folder.join("game/save.json");
    let start = || {
        let mut app = app();
        app.insert_resource(Saves::at(&path));
        let entity = app.world_mut().spawn(Transform::IDENTITY).id();
        (app, entity)
    };
    let (mut first, entity) = start();
    let mut one = me(&mut first, entity);
    assert_eq!(one.saved::<u32>("best"), None);
    one.save("best", &12_u32);
    one.save("names", &["Ada", "Çağrı"]);
    one.save("gone", &true);
    one.forget("gone");
    drop(first);
    let (mut second, entity) = start();
    let mut two = me(&mut second, entity);
    assert_eq!(two.saved::<u32>("best"), Some(12));
    assert_eq!(two.saved::<String>("best"), None);
    assert_eq!(two.saved::<Vec<String>>("names").unwrap()[1], "Çağrı");
    assert_eq!(two.saved::<bool>("gone"), None);
    drop(second);
    // A damaged file is put aside, and the game goes on.
    std::fs::write(&path, "{ half").unwrap();
    let (mut third, entity) = start();
    assert_eq!(me(&mut third, entity).saved::<u32>("best"), None);
    let aside = std::fs::read_to_string(path.with_extension("broken.json"));
    assert_eq!(aside.unwrap(), "{ half");
    drop(third);
    std::fs::remove_dir_all(&folder).unwrap();
}

script! {
    /// Makes one of a pattern at its start.
    pub struct Nest {
        /// What it makes.
        what: crate::Pattern = crate::Pattern::NONE,
        made: Option<Entity>,
    }
}

impl Script for Nest {
    fn start(&mut self, me: &mut Me) {
        self.made = me.spawn_pattern(&self.what, Vec3::X * 3.0);
    }
}

#[test]
fn a_script_makes_objects_that_have_a_file() {
    let folder = std::env::temp_dir().join(format!("ae-nest-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut egg = SceneFile::default();
    let first = egg.add("Egg", None, vec![]);
    egg.add("Shell", Some(first), vec![]);
    egg.write(folder.join("egg.aobject")).unwrap();
    let mut app = App::new();
    app.add_gem(SceneFileGem::default()).add_script::<Nest>();
    app.build().unwrap();
    let mut scene = SceneFile::default();
    let what = Value::Text("egg.aobject".into());
    let [full, empty] = [
        scene.add("Full", None, vec![Part::new("Nest").with("what", what)]),
        scene.add("Empty", None, vec![Part::new("Nest")]),
    ];
    show(app.world_mut(), &scene, &folder);
    app.run_ticks(2).unwrap();
    let [full, empty] = [full, empty].map(|id| app.world().resource::<Shown>().entity(id).unwrap());
    let made = |app: &mut App, nest| {
        Me::new(app.world_mut(), nest, true)
            .script::<Nest>()
            .unwrap()
            .made
    };
    assert!(made(&mut app, empty).is_none());
    let egg = made(&mut app, full).unwrap();
    let mut egg = Me::new(app.world_mut(), egg, true);
    assert_eq!((egg.name(), egg.position()), ("Egg", Vec3::X * 3.0));
    assert!(egg.child("Shell").is_some());
    egg.destroy();
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn controls_have_names_and_players_can_change_them() {
    let folder = std::env::temp_dir().join(format!("ae-controls-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    // Everything that can be pressed comes back out of a file.
    let all: Vec<Press> = Press::all().collect();
    let odd = Control {
        name: "Odd".into(),
        by: all.clone(),
    };
    Controls::write(&folder, &[odd]).unwrap();
    assert_eq!(Controls::read(&folder).unwrap()[0].by, all);
    std::fs::remove_file(folder.join(Controls::FILE)).unwrap();

    let start = |folder: &Path| {
        let mut app = app();
        app.insert_resource(Saves::at(folder.join("save.json")));
        app.add_script::<Traveller>();
        show(app.world_mut(), &SceneFile::default(), folder);
        let entity = app.world_mut().spawn(Transform::IDENTITY).id();
        frame(&mut app);
        (app, entity)
    };
    let set = |app: &mut App, key, on| {
        app.world_mut().resource_mut::<Input>().set_key(key, on);
    };
    let (mut app, entity) = start(&folder);
    set(&mut app, KeyCode::Space, true);
    set(&mut app, KeyCode::KeyW, true);
    set(&mut app, KeyCode::KeyD, true);
    let hero = me(&mut app, entity);
    assert!(hero.pressed("Jump") && hero.held("Jump") && !hero.pressed("Nothing"));
    let way = hero.steer();
    assert!(way.x > 0.7 && way.z < -0.7 && way.length() < 1.001);
    assert_eq!(hero.control_text("Jump"), "Space");
    frame(&mut app);
    let hero = me(&mut app, entity);
    assert!(!hero.pressed("Jump") && hero.held("Jump"));
    for key in [KeyCode::Space, KeyCode::KeyW, KeyCode::KeyD] {
        set(&mut app, key, false);
    }
    assert!(me(&mut app, entity).released("Jump"));
    frame(&mut app);

    // The key of another control: they change places.
    me(&mut app, entity).ask_for_control("Jump");
    assert_eq!(me(&mut app, entity).asked_control(), Some("Jump"));
    set(&mut app, KeyCode::KeyE, true);
    frame(&mut app);
    let hero = me(&mut app, entity);
    assert_eq!(hero.asked_control(), None);
    // The key that was chosen does not jump at once.
    assert!(!hero.held("Jump"));
    set(&mut app, KeyCode::KeyE, false);
    frame(&mut app);
    set(&mut app, KeyCode::KeyE, true);
    assert!(me(&mut app, entity).pressed("Jump"));
    drop(app);

    let (mut app, entity) = start(&folder);
    let mut hero = me(&mut app, entity);
    let texts = |me: &Me| ["Jump", "Use"].map(|name| me.control_text(name));
    assert_eq!(texts(&hero), ["E", "Space"]);
    hero.reset_controls();
    assert_eq!(texts(&hero), ["Space", "E"]);
    drop(app);
    std::fs::remove_dir_all(&folder).unwrap();
}

group! {
    /// Something to find.
    struct Loot {
        /// What it is.
        what: crate::Pattern = crate::Pattern::NONE,
        /// How often.
        #[range(0.0..=1.0)]
        chance: f32 = 0.5,
        /// Where it lies.
        places: Vec<Vec3> = vec![Vec3::Y],
    }
}
script! {
    /// Has many things.
    struct Chest {
        /// What is in it.
        loot: Vec<Loot> = vec![Loot::default()],
        /// Whom it knows.
        friends: Vec<Target> = vec![],
        /// How long it waits each time.
        #[range(1.0..=9.0)]
        waits: Vec<f32> = vec![2.0, 3.0],
        /// The best of all.
        best: Loot = Loot { chance: 0.9, ..Loot::default() },
    }
}
impl Script for Chest {}

#[test]
fn settings_can_be_lists_and_groups() {
    let mut app = app();
    app.add_script::<Chest>();
    let mut file = SceneFile::default();
    let gone = file.add("Gone", None, vec![]);
    let friend = file.add("Friend", None, vec![]);
    let list = |list: Vec<Value>| Value::List { list };
    let object = |object| Value::Object { object };
    let loot = Value::Group {
        group: [
            ("chance".to_owned(), Value::Number(7.0)),
            (
                "places".to_owned(),
                list(vec![Value::Vector([1.0, 2.0, 3.0])]),
            ),
        ]
        .into(),
    };
    let set = Part::new("Chest")
        .with("loot", list(vec![loot, Value::Switch(true)]))
        .with("friends", list(vec![object(gone), object(friend)]))
        .with("waits", list(vec![0.0.into(), 4.0.into(), 5.0.into()]));
    let [set, plain] = [set, Part::new("Chest")].map(|part| file.add("Chest", None, vec![part]));
    file.remove(&[gone]);
    // Three numbers in a list are not the same as a place.
    let file = SceneFile::from_text(&file.to_text()).unwrap();
    show(app.world_mut(), &file, Path::new(""));
    app.run_ticks(1).unwrap();
    let entity = |app: &App, id| app.world().resource::<Shown>().entity(id).unwrap();
    let (set, plain, friend) = (entity(&app, set), entity(&app, plain), entity(&app, friend));
    let mut hero = me(&mut app, plain);
    let chest = hero.script::<Chest>().unwrap();
    assert_eq!((chest.loot.len(), chest.loot[0].chance), (1, 0.5));
    assert_eq!(
        (chest.best.chance, &chest.best.places[..]),
        (0.9, &[Vec3::Y][..])
    );
    assert_eq!(chest.waits, [2.0, 3.0]);
    let mut hero = me(&mut app, set);
    let chest = hero.script::<Chest>().unwrap();
    assert_eq!(chest.waits, [1.0, 4.0, 5.0], "within the range");
    // What makes no sense has the defaults.
    let chances: Vec<f32> = chest.loot.iter().map(|l| l.chance).collect();
    assert_eq!(chances, [1.0, 0.5]);
    assert_eq!(chest.loot[0].places, [Vec3::new(1.0, 2.0, 3.0)]);
    assert_eq!(chest.loot[0].what, crate::Pattern::NONE);
    let friends = chest.friends.clone();
    assert_eq!(friends.len(), 1, "one was removed from the scene");
    assert_eq!(hero.target(friends[0]), Some(friend));
}

script! {
    /// Runs from the hero, and tells when it is caught.
    struct Sheep {
        near: i32,
        luck: f32,
    }
}
impl Script for Sheep {
    fn crowd_update(&mut self, me: &mut One<'_>) {
        self.near = 0;
        me.each_near(1.5, |_, _| self.near += 1);
        self.luck = me.random();
        if let Some(wolf) = me.nearest::<Wolf>(100.0)
            && let Some(way) = me.way_to(wolf)
        {
            me.walk(-way.normalize_or_zero() * me.delta());
            me.look_along(-way);
            if way.length() < 1.0 {
                me.put(Name::new("Lost"));
                me.later(|me| me.destroy());
            }
        }
    }
}
script! {
    /// Hunts sheep.
    struct Wolf {}
}
impl Script for Wolf {}

#[test]
fn a_crowd_runs_at_the_same_time() {
    let run = |count: u16| {
        let mut app = app();
        app.add_script::<Sheep>().add_script::<Wolf>();
        let mut file = SceneFile::default();
        let mut put = |kind: &str, x: f32| {
            let id = file.add(kind, None, vec![Part::new(kind)]);
            file.get_mut(id).unwrap().place = ae_scene::Place::at([x, 0.0, 0.0]);
            id
        };
        // The first one stands before the wolf.
        let wolf = put("Wolf", -0.5);
        let sheep: Vec<_> = (0..count).map(|i| put("Sheep", f32::from(i))).collect();
        show(app.world_mut(), &file, Path::new(""));
        app.world_mut().get_resource_or_init::<crate::dice::Dice>();
        let hero = app.world().resource::<Shown>().entity(wolf).unwrap();
        me(&mut app, hero).set_seed(5);
        app.run_ticks(10).unwrap();
        let entity = |app: &App, i: usize| app.world().resource::<Shown>().entity(sheep[i]);
        let caught = entity(&app, 0).unwrap();
        assert!(app.world().get_entity(caught).is_err(), "it is gone");
        let second = entity(&app, 2).unwrap();
        let mut one = me(&mut app, second);
        assert!(one.position().x > 2.1 && one.forward().x > 0.99);
        assert_eq!(one.script::<Sheep>().unwrap().near, 2);
        let last = entity(&app, sheep.len() - 1).unwrap();
        let mut one = me(&mut app, last);
        assert_eq!(one.script::<Sheep>().unwrap().near, 1);
        one.script::<Sheep>().unwrap().luck
    };
    // On one thread and on all.
    run(10);
    assert!(run(300) == run(300), "chance does not depend on threads");
}

script! {
    /// Has settings that are made of others.
    struct Mixer {
        /// How strong.
        strength: crate::Curve = crate::Curve::new(&[(0.0, 1.0), (10.0, 0.0)]),
        sky: crate::Gradient = crate::Gradient::new(&[(0.0, Hue::hex(0xFF0000))]),
        #[range(0.0..=9.0)]
        #[unit("s")]
        pause: std::ops::RangeInclusive<f32> = 1.0..=3.0,
        waves: std::ops::RangeInclusive<u32> = 1..=2,
        size: ae_world::glam::Vec2 = ae_world::glam::Vec2::new(2.0, 1.0),
        way: crate::Ease = crate::Ease::Bounce,
    }
}

impl Script for Mixer {}

#[test]
fn settings_can_be_made_of_others() {
    let mut app = app();
    app.add_script::<Mixer>();
    let pair = |a: &'static str, x: f32, b: &'static str, y: f32| Value::Group {
        group: [(a.into(), x.into()), (b.into(), y.into())].into(),
    };
    let points = vec![pair("at", 4.0, "value", 8.0), pair("at", 2.0, "value", 6.0)];
    let part = Part::new("Mixer")
        .with("strength", Value::List { list: points })
        .with("pause", pair("from", 99.0, "to", 2.0));
    let mut file = SceneFile::default();
    let first = file.add("As it is", None, vec![Part::new("Mixer")]);
    let second = file.add("Set", None, vec![part]);
    seen(&mut app, &file);
    app.run_ticks(1).unwrap();
    let mut look = |id| {
        let entity = app.world().resource::<Shown>().entity(id).unwrap();
        me(&mut app, entity).ask(|m: &mut Mixer, _| {
            let strength = (m.strength.at(0.0), m.strength.at(3.0));
            assert_eq!(
                (m.waves.clone(), m.size.x, m.way),
                (1..=2, 2.0, crate::Ease::Bounce)
            );
            assert_eq!(m.sky.at(0.3), Hue::hex(0xFF0000));
            (strength, m.pause.clone())
        })
    };
    let as_it_is = look(first).unwrap();
    assert_eq!((as_it_is.0.0, as_it_is.1), (1.0, 1.0..=3.0));
    // The range keeps 99 at 9, and it is turned around.
    assert_eq!(look(second).unwrap(), ((6.0, 7.0), 2.0..=9.0));
}

#[test]
fn data_is_read_out_of_files_of_objects() {
    let folder = std::env::temp_dir().join(format!("ae-data-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let write = |pause: f32| {
        let mut file = SceneFile::default();
        let ends = [("from".into(), pause.into()), ("to".into(), 8.0.into())];
        let part = Part::new("Mixer").with("pause", Value::Group { group: ends.into() });
        file.add("Slow mixer", None, vec![part]);
        file.write(folder.join("slow.aobject")).unwrap();
    };
    write(5.0);
    let mut app = App::new();
    app.add_gem(SceneFileGem::default());
    app.add_script::<Mixer>().add_script::<Nest>();
    app.build().unwrap();
    show(app.world_mut(), &SceneFile::default(), &folder);
    let entity = app.world_mut().spawn(Transform::IDENTITY).id();
    let slow = crate::Pattern("slow.aobject".into());
    let first = me(&mut app, entity).data::<Mixer>(&slow).unwrap();
    assert_eq!((first.pause.clone(), first.size.x), (5.0..=8.0, 2.0));
    let again = me(&mut app, entity).data::<Mixer>(&slow).unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &again));
    // It has no such script, there is none, and there is no such file.
    assert!(me(&mut app, entity).data::<Nest>(&slow).is_none());
    let none = [crate::Pattern::NONE, crate::Pattern("no.aobject".into())];
    assert!(
        none.iter()
            .all(|p| me(&mut app, entity).data::<Mixer>(p).is_none())
    );
    // As the editor does when files change.
    write(6.0);
    app.world_mut()
        .resource_mut::<ae_scene::Patterns>()
        .forget();
    let new = me(&mut app, entity).data::<Mixer>(&slow).unwrap();
    assert_eq!(new.pause, 6.0..=8.0);
    std::fs::remove_dir_all(folder).unwrap();
}
