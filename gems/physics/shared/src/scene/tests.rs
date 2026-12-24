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
        .add_gem(PhysicsGem)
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

#[test]
fn joints_of_a_scene_hold_and_copies_hold_to_each_other() {
    script! {
        /// Opens the gate that was chosen, and says whether it was there.
        struct Opener { gate: Target = Target::NONE }
    }
    impl Script for Opener {
        fn fixed_update(&mut self, me: &mut Me<'_>) {
            let gate = me.target(self.gate).unwrap();
            assert!(me.other(gate).is_held());
            me.other(gate).run_motor(90.0);
        }
    }
    let mut app = app();
    app.add_script::<Opener>();
    let to = |object| Value::Object { object };
    let kind = |link: &str| part(JOINT).with("link", Value::Text(link.into()));
    let mut scene = SceneFile::default();
    let s = &mut scene;
    let solid = || vec![shape("Box"), part(BODY), part(COLLIDER)];
    // A post that floats, and a crate that hangs on it through an object inside of the crate.
    let lamp = add(s, "Lamp", None, [[0.0; 3], ONE], vec![]);
    let post = vec![part(BODY).with("moves", Value::Text("By scripts".into()))];
    let post = add(s, "Post", Some(lamp), [[0.0, 5.0, 0.0], ONE], post);
    let hung = add(s, "Crate", Some(lamp), [[2.0, 5.0, 0.0], ONE], solid());
    let hook = kind("Rope").with("to", to(post));
    let hook = add(s, "Hook", Some(hung), [[0.0, 0.5, 0.0], ONE], vec![hook]);
    // A gate with a motor that stands still at first.
    let motor = kind("Hinge").with("force", Value::Number(500.0));
    let gate = [solid(), vec![motor]].concat();
    let gate = add(s, "Gate", None, [[20.0, 5.0, 0.0], ONE], gate);
    let opener = part("Opener").with("gate", to(gate));
    add(s, "Opener", None, [[0.0; 3], ONE], vec![opener]);
    // Nothing is simulated yet, and the outline goes to the post.
    show(app.world_mut(), &scene, Path::new(""));
    let kinds = app.world().resource::<PartKinds>().clone();
    let lines = kinds.get(JOINT).unwrap();
    let lines = lines.outline(app.world(), entity(&app, hook));
    let way = lines.last().unwrap();
    assert!(
        way[1].distance(Vec3::new(-2.0, -0.5, 0.0)) < 1e-4,
        "{way:?}"
    );

    let far = (Sector::new(4, 0), Transform::at(Vec3::ZERO));
    let copy = astra_engine_client::scene::spawn(app.world_mut(), lamp, Some(far)).unwrap();
    app.run_ticks(20).unwrap();
    let spin = app.world().get::<Velocity>(entity(&app, gate)).unwrap();
    assert!((spin.angular.y - 90_f32.to_radians()).abs() < 0.05);
    app.run_ticks(600).unwrap();
    // As long as the rope and half of the crate, however it swings.
    let is_held = |at: &Vec3| (2.3..2.7).contains(&at.distance(Vec3::Y * 5.0));
    // The other post is not the one of the scene, which is 4 km away.
    let world = app.world_mut();
    let mut all = world.query::<(&Name, &Sector, &Transform)>();
    let crates = all.iter(world).filter(|(n, ..)| n.as_str() == "Crate");
    let crates: Vec<_> = crates.map(|(_, s, t)| (s.x, t.translation)).collect();
    assert!(
        crates.len() == 2 && crates.iter().all(|(_, at)| is_held(at)),
        "{crates:?}"
    );
    assert!(world.get_entity(copy).is_ok());
}

#[derive(Resource, Default)]
struct Answers(Vec<Vec<String>>);

script! {
    /// Asks with rays of all kinds.
    struct Asker {}
}
script! {
    /// Is a friend.
    struct Friend {}
}
impl Script for Friend {}
impl Script for Asker {
    fn fixed_update(&mut self, me: &mut Me<'_>) {
        let x = Vec3::X;
        let high = Vec3::new(0.0, 0.7, 0.0);
        let near = me.find("Friend").unwrap();
        let first = |cast: Cast<'_>| cast.first().into_iter().collect::<Vec<_>>();
        let all = [
            first(me.cast(x, 20.0)),
            me.cast(x, 20.0).all(),
            me.cast(x, 20.0).thick(0.2).all(),
            first(me.cast(x, 20.0).skip::<Friend>()),
            first(me.cast(x, 20.0).through(near).walls()),
            me.cast(x, 20.0).only::<Friend>().all(),
            me.cast(x, 20.0).triggers().all(),
            // Just over them, where only a thick one meets something.
            first(me.cast(x, 20.0).from(high)),
            first(me.cast(x, 20.0).from(high).thick(0.4)),
            first(me.cast_to(x * 2.0).shown()),
            first(me.cast_to(x * 20.0).shown()),
        ];
        let all = all.map(|hits| {
            assert!(hits.is_sorted_by_key(|h| h.distance));
            let name = |h: &Hit| me.peek().get::<Name>(h.entity).unwrap().to_string();
            hits.iter().map(name).collect()
        });
        me.world().resource_mut::<Answers>().0 = all.to_vec();
    }
}

#[test]
fn rays_of_all_kinds_meet_what_they_should() {
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(SceneGem)
        .add_gem(PhysicsGem)
        .add_script::<Asker>()
        .add_script::<Friend>()
        .init_resource::<Answers>()
        .init_resource::<astra_engine_client::script::Sketch>();
    app.build().unwrap();
    let mut scene = SceneFile::default();
    let mut add = |name: &str, x: f32, parts: Vec<Part>| {
        add(&mut scene, name, None, [[x, 0.0, 0.0], [1.0; 3]], parts);
    };
    let solid = || Part::new(COLLIDER);
    let free = || Part::new(BODY).with("gravity", Value::Number(0.0));
    add(
        "Asker",
        0.0,
        vec![shape("Cube"), solid(), Part::new("Asker")],
    );
    add(
        "Friend",
        4.0,
        vec![shape("Cube"), solid(), free(), Part::new("Friend")],
    );
    let trigger = solid().with("trigger", Value::Switch(true));
    add("Trigger", 6.0, vec![shape("Cube"), trigger]);
    add("Crate", 8.0, vec![shape("Cube"), solid(), free()]);
    add("Wall", 12.0, vec![shape("Cube"), solid()]);
    show(app.world_mut(), &scene, Path::new("."));
    app.run_ticks(3).unwrap();
    let is: Vec<String> = app
        .world()
        .resource::<Answers>()
        .0
        .iter()
        .map(|a| a.join(" "))
        .collect();
    let should = [
        "Friend",
        "Friend Crate Wall",
        "Friend Crate Wall",
        "Crate",
        "Wall",
        "Friend",
        "Friend Trigger Crate Wall",
        "",
        "Friend",
        "",
        "Friend",
    ];
    assert_eq!(is, should);
    // Of the last tick only: one is free, and one ends at the friend.
    let lines = app
        .world()
        .resource::<astra_engine_client::script::Sketch>()
        .lines();
    let long: Vec<f32> = lines
        .iter()
        .map(|l| (l.ends[1] - l.ends[0]).length())
        .collect();
    assert_eq!(long, [2.0, 3.5]);
}

script! {
    /// Writes down the rest.
    struct Listener {}
}
impl Script for Listener {
    fn on_collision_stay(&mut self, me: &mut Me<'_>, other: Entity) {
        Witness::tell(me, "stays on", other);
    }
    fn on_collision_exit(&mut self, me: &mut Me<'_>, other: Entity) {
        Witness::tell(me, "leaves", other);
    }
    fn on_joint_break(&mut self, me: &mut Me<'_>) {
        let own = me.entity();
        Witness::tell(me, "breaks", own);
    }
    fn on_mouse_click(&mut self, me: &mut Me<'_>) {
        let own = me.entity();
        Witness::tell(me, "is clicked", own);
    }
}

#[test]
fn scripts_hear_what_stays_breaks_and_is_clicked() {
    let mut app = app();
    app.add_script::<Listener>();
    let mut scene = SceneFile::default();
    let listener = || part("Listener");
    let floor = vec![shape("Cube"), part(COLLIDER)];
    add(
        &mut scene,
        "Floor",
        None,
        [[0.0, -0.5, 0.0], [9.0, 1.0, 9.0]],
        floor,
    );
    let at = |x: f32, y: f32| [[x, y, 0.0], [1.0; 3]];
    // The collider is on a child of the body.
    let body = vec![part(BODY), listener()];
    let body = add(&mut scene, "Body", None, at(0.0, 0.5), body);
    let cube = vec![shape("Cube"), part(COLLIDER)];
    let cube = add(&mut scene, "Cube", Some(body), at(0.0, 0.0), cube);
    let lamp = vec![shape("Cube"), part(COLLIDER), part(BODY), listener()];
    let lamp = add(&mut scene, "Lamp", None, at(30.0, 5.0), lamp);
    show(app.world_mut(), &scene, Path::new("."));
    let take = |app: &mut App| std::mem::take(&mut app.world_mut().resource_mut::<Told>().0);

    app.run_ticks(20).unwrap();
    take(&mut app);
    app.run_ticks(3).unwrap();
    assert_eq!(take(&mut app), ["Body stays on Floor"; 3]);

    let eye = Transform::at(Vec3::new(0.0, 0.5, 6.0));
    app.world_mut().spawn((Camera::default(), eye));
    let mut input = app.world_mut().resource_mut::<Input>();
    input.set_view_size([200, 100]);
    input.set_pointer(Some([100.0, 50.0]));
    input.set_button(MouseButton::Left, true);
    input.set_button(MouseButton::Left, false);
    app.world_mut().run_schedule(Update);
    app.world_mut().resource_mut::<Input>().end_frame();
    assert_eq!(take(&mut app), ["Body is clicked Body"]);

    let lamp = entity(&app, lamp);
    let mut thread = Joint::new(None, Link::Fixed);
    thread.strength = 0.01;
    app.world_mut().entity_mut(lamp).insert(thread);
    app.run_ticks(3).unwrap();
    let breaks = take(&mut app);
    let breaks = breaks.iter().filter(|t| *t == "Lamp breaks Lamp");
    assert_eq!(breaks.count(), 1);

    // The body still hears it when only its collider goes.
    let cube = entity(&app, cube);
    app.world_mut().despawn(cube);
    app.run_ticks(3).unwrap();
    let told = take(&mut app);
    let own: Vec<_> = told.iter().filter(|t| t.starts_with("Body")).collect();
    assert_eq!(own, ["Body leaves Floor"]);
}

script! {
    /// Walks to the right and tells what is in its way.
    struct Walker {}
}
impl Script for Walker {
    fn fixed_update(&mut self, me: &mut Me<'_>) {
        me.go(Vec3::X * 3.0);
    }
    fn on_bump(&mut self, me: &mut Me<'_>, hit: &Collision) {
        assert!(hit.normal.x < -0.9 && hit.speed > 1.0, "{hit:?}");
        Witness::tell(me, "bumps into", hit.other);
    }
}

#[test]
fn a_character_hears_what_it_walks_against() {
    let mut app = app();
    app.add_script::<Walker>();
    let mut scene = SceneFile::default();
    let solid = || vec![shape("Cube"), part(COLLIDER)];
    let floor = [[0.0, -0.5, 0.0], [20.0, 1.0, 20.0]];
    add(&mut scene, "Floor", None, floor, solid());
    let wall = [[4.0, 1.0, 0.0], [1.0, 4.0, 9.0]];
    add(&mut scene, "Wall", None, wall, solid());
    let hero = vec![part(CHARACTER), part("Walker")];
    add(&mut scene, "Hero", None, [[0.0; 3], [1.0; 3]], hero);
    show(app.world_mut(), &scene, Path::new("."));
    app.run_ticks(10).unwrap();
    assert!(
        told(&app).is_empty(),
        "the ground is no bump: {:?}",
        told(&app)
    );
    app.run_ticks(40).unwrap();
    let all = told(&app);
    assert!(
        all.len() > 5 && all.iter().all(|t| t == "Hero bumps into Wall"),
        "{all:?}"
    );
}
