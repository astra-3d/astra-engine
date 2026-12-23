//! Scenes in which things fall, and scripts that notice it.

use std::path::Path;

use astra_engine_client::prelude::*;
use astra_engine_client::render::SceneGem;
use astra_engine_client::scene::{ObjectId, Part, PartKinds, SHAPE, SceneFile, Shown, Value, show};
use astra_engine_client::scene::{Place, SceneFileGem};

use crate::*;

/// What scripts were told.
#[derive(Resource, Default)]
struct Told(Vec<String>);

script! {
    /// Writes down what it is told.
    struct Witness {}
}
impl Witness {
    fn tell(me: &mut Me<'_>, what: &str, other: Entity) {
        let other = me.other(other).name().to_owned();
        let line = format!("{} {what} {other}", me.name());
        me.world().resource_mut::<Told>().0.push(line);
    }
}
impl Script for Witness {
    fn on_collision_enter(&mut self, me: &mut Me<'_>, hit: &Collision) {
        assert!(hit.normal.y.abs() > 0.9 && hit.speed > 1.0, "{hit:?}");
        Self::tell(me, "hits", hit.other);
        if me.name() == "Crate" {
            // For the next test: once down, it jumps.
            assert!(me.is_on_ground() && me.touching() == [hit.part]);
            let below = me.ray(Vec3::NEG_Y, 5.0).unwrap();
            assert_eq!(below.entity, hit.part);
        }
    }
    fn on_collision_exit(&mut self, me: &mut Me<'_>, other: Entity) {
        Self::tell(me, "leaves", other);
    }
    fn on_trigger_enter(&mut self, me: &mut Me<'_>, other: Entity) {
        Self::tell(me, "meets", other);
    }
    fn on_trigger_exit(&mut self, me: &mut Me<'_>, other: Entity) {
        Self::tell(me, "loses", other);
    }
}

fn app() -> App {
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(SceneGem)
        .add_gem(PhysicsClientGem)
        .add_script::<Witness>()
        .init_resource::<Told>()
        .init_resource::<Input>();
    app.build().unwrap();
    app
}
fn shape(form: &str) -> Part {
    Part::new(SHAPE).with("form", Value::Text(form.into()))
}
fn part(kind: &str) -> Part {
    Part::new(kind)
}
fn add(
    scene: &mut SceneFile,
    name: &str,
    parent: Option<ObjectId>,
    [position, scale]: [[f32; 3]; 2],
    parts: Vec<Part>,
) -> ObjectId {
    let id = scene.add(name, parent, parts);
    let object = scene.get_mut(id).unwrap();
    object.place = Place::at(position);
    object.place.scale = scale;
    id
}
fn entity(app: &App, id: ObjectId) -> Entity {
    app.world().resource::<Shown>().entity(id).unwrap()
}
fn height(app: &App, id: ObjectId) -> f32 {
    let entity = entity(app, id);
    app.world().get::<Transform>(entity).unwrap().translation.y
}
fn told(app: &App) -> &[String] {
    &app.world().resource::<Told>().0
}

const ONE: [f32; 3] = [1.0; 3];

#[test]
fn a_scene_falls_and_its_scripts_are_told() {
    let mut app = app();
    let mut scene = SceneFile::default();
    let s = &mut scene;
    let floor = vec![shape("Plane"), part(COLLIDER)];
    add(s, "Floor", None, [[0.0; 3], [20.0, 1.0, 20.0]], floor);
    let zone = part(COLLIDER).with("trigger", Value::Switch(true));
    let zone = vec![zone, part("Witness")];
    add(s, "Zone", None, [[0.0, 3.0, 0.0], ONE], zone);
    let body = vec![part(BODY), shape("Box"), part(COLLIDER), part("Witness")];
    let falls = add(s, "Crate", None, [[0.0, 6.0, 0.0], ONE], body);
    show(app.world_mut(), &scene, Path::new(""));
    app.run_ticks(60).unwrap();
    assert!((height(&app, falls) - 0.5).abs() < 0.02);
    let expected = [
        "Crate meets Zone",
        "Zone meets Crate",
        "Crate loses Zone",
        "Zone loses Crate",
        "Crate hits Floor",
    ];
    let mut told = told(&app).to_vec();
    told[..2].sort();
    told[2..4].sort();
    assert_eq!(told, expected);
    let entity = entity(&app, falls);
    assert!(app.world().get::<Smooth>(entity).is_some());
}

#[test]
fn colliders_of_children_belong_to_the_body_above_them() {
    let mut app = app();
    let mut scene = SceneFile::default();
    let s = &mut scene;
    let floor = vec![shape("Plane"), part(COLLIDER)];
    add(s, "Floor", None, [[0.0; 3], [20.0, 1.0, 20.0]], floor);
    // A table of half the size: its body has no form, a group is between, and it has two legs.
    let half = [0.5; 3];
    let body = vec![part(BODY), part("Witness")];
    let table = add(s, "Table", None, [[0.0, 3.0, 0.0], half], body);
    let group = add(s, "Legs", Some(table), [[0.0; 3], ONE], vec![]);
    let leg = || vec![shape("Box"), part(COLLIDER)];
    let long = [0.4, 2.0, 2.0];
    let left = add(s, "Left", Some(group), [[-1.0, 0.0, 0.0], long], leg());
    add(s, "Right", Some(group), [[1.0, 0.0, 0.0], long], leg());
    // A free body does not follow what is above it.
    let crate_ = vec![part(BODY), shape("Ball"), part(COLLIDER)];
    let load = add(s, "Load", Some(table), [[8.0, 0.0, 0.0], ONE], crate_);
    show(app.world_mut(), &scene, Path::new(""));
    app.run_ticks(60).unwrap();
    assert!(
        (height(&app, table) - 0.5).abs() < 0.02,
        "{}",
        height(&app, table)
    );
    assert!((height(&app, left) - 0.5).abs() < 0.02);
    assert!((height(&app, load) - 0.25).abs() < 0.02);
    // One for each leg.
    assert_eq!(told(&app), ["Table hits Floor", "Table hits Floor"]);
    let part_of = app.world().get::<PartOf>(entity(&app, left)).unwrap();
    assert_eq!(part_of.body, entity(&app, table));
    assert!((part_of.place - Vec3::NEG_X * 0.5).length() < 1e-4);
}

#[test]
fn what_is_edited_while_it_runs_is_followed() {
    let mut app = app();
    let mut scene = SceneFile::default();
    let s = &mut scene;
    let floor = vec![shape("Plane"), part(COLLIDER)];
    add(s, "Floor", None, [[0.0; 3], [20.0, 1.0, 20.0]], floor);
    let body = vec![part(BODY), shape("Box"), part(COLLIDER)];
    let falls = add(s, "Crate", None, [[0.0, 0.5, 0.0], ONE], body);
    show(app.world_mut(), &scene, Path::new(""));
    app.run_ticks(40).unwrap();
    // Another form of the shape is another collider.
    let object = scene.get_mut(falls).unwrap();
    object.parts[1] = shape("Capsule");
    object.parts[0] = part(BODY).with("upright", Value::Switch(true));
    show(app.world_mut(), &scene, Path::new(""));
    app.run_ticks(60).unwrap();
    assert!(
        (height(&app, falls) - 1.0).abs() < 0.02,
        "{}",
        height(&app, falls)
    );
    // Without its collider it falls through the floor, and without its body it stays there.
    scene.get_mut(falls).unwrap().parts.truncate(2);
    show(app.world_mut(), &scene, Path::new(""));
    app.run_ticks(30).unwrap();
    let there = height(&app, falls);
    assert!(there < -1.0);
    scene.get_mut(falls).unwrap().parts.remove(0);
    show(app.world_mut(), &scene, Path::new(""));
    app.run_ticks(30).unwrap();
    assert!((height(&app, falls) - there).abs() < 0.5);
}

#[test]
fn outlines_have_the_size_of_the_collider() {
    let mut app = app();
    let mut scene = SceneFile::default();
    let forms = ["Box", "Ball", "Capsule", "Cylinder", "Cone", "Plane"];
    let ids = forms.map(|form| {
        let parts = vec![shape(form), part(COLLIDER)];
        add(&mut scene, form, None, [[5.0, 0.0, 0.0], [2.0; 3]], parts)
    });
    // Nothing runs, as in the editor.
    show(app.world_mut(), &scene, Path::new(""));
    let kinds = app.world().resource::<PartKinds>().clone();
    let heights = [1.0, 1.0, 2.0, 1.0, 1.0, 0.0];
    for (id, height) in ids.into_iter().zip(heights) {
        let kind = kinds.get(COLLIDER).unwrap();
        let lines = kind.outline(app.world(), entity(&app, id));
        let all = lines.iter().flatten().copied();
        let high = all.fold(Vec3::NEG_INFINITY, Vec3::max);
        let size = Vec3::new(1.0, height, 1.0);
        assert!((high - size).length() < 0.01, "{id:?}: {high}");
    }
    let keys: Vec<_> = kinds.company(SHAPE).map(|k| k.key).collect();
    assert_eq!(keys, [COLLIDER]);
}

#[test]
fn a_character_of_a_scene_obeys_its_script() {
    script! {
        /// Walks and jumps once.
        struct Hero { jumped: bool }
    }
    impl Script for Hero {
        fn fixed_update(&mut self, me: &mut Me<'_>) {
            me.go(Vec3::X * 2.0);
            if !self.jumped && me.is_on_ground() && me.position().x > 1.0 {
                me.jump(1.0);
                self.jumped = true;
            }
        }
    }
    let mut app = app();
    app.add_script::<Hero>();
    let mut scene = SceneFile::default();
    let s = &mut scene;
    let floor = vec![shape("Plane"), part(COLLIDER)];
    add(s, "Floor", None, [[0.0; 3], [40.0, 1.0, 40.0]], floor);
    // Its body falls freely, which characters do not care about. It is in a group.
    let group = add(s, "People", None, [[0.0; 3], ONE], vec![]);
    let hero = ["Hero", CHARACTER, BODY, COLLIDER].map(part);
    let hero = [vec![shape("Capsule")], hero.to_vec()].concat();
    let hero = add(s, "Hero", Some(group), [[0.0, 1.0, 0.0], ONE], hero);
    show(app.world_mut(), &scene, Path::new(""));
    let mut highest = 0.0_f32;
    for _ in 0..60 {
        app.run_ticks(1).unwrap();
        highest = highest.max(height(&app, hero));
    }
    assert!((highest - 2.0).abs() < 0.1, "{highest}");
    assert!((height(&app, hero) - 1.01).abs() < 0.01);
    let place = app.world().get::<Transform>(entity(&app, hero)).unwrap();
    assert!(
        (place.translation.x - 6.0).abs() < 0.4,
        "{}",
        place.translation
    );
    // Without the part it is a body like any other.
    scene.get_mut(hero).unwrap().parts.remove(2);
    show(app.world_mut(), &scene, Path::new(""));
    app.run_ticks(5).unwrap();
    assert!(app.world().get::<Character>(entity(&app, hero)).is_none());
}
