//! A scene with scripts on a server: nothing here has a window or a renderer.

use std::path::Path;

use ae_gem_navigation::{NavigationGem, Travels};
use ae_gem_physics::{BODY, CHARACTER, COLLIDER, PhysicsGem};
use astra_engine::prelude::*;
use astra_engine::scene::{LIGHT, Part, Place, SHAPE, SceneFile, SceneFileGem, Shown, Value, show};

script! {
    /// Hunts the player, and counts how often it has caught them.
    struct Hunter {
        /// How fast it runs.
        speed: f32 = 4.0,
        caught: u32,
    }
}

impl Script for Hunter {
    fn start(&mut self, me: &mut Me<'_>) {
        let player = me.find("Player").unwrap();
        me.go_after(player, self.speed);
    }

    fn fixed_update(&mut self, me: &mut Me<'_>) {
        // Nobody presses anything on a server, and asking does no harm.
        assert!(!me.pressed("Fire") && !me.key(KeyCode::Space));
        if me.has_arrived() && self.caught == 0 {
            self.caught += 1;
            me.set("light", "strength", 9.0);
        }
    }

    fn update(&mut self, _: &mut Me<'_>) {
        panic!("a server has no frames");
    }
}

#[test]
fn a_script_hunts_round_a_wall_without_a_window() {
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_script::<Hunter>();
    app.run_ticks(0).unwrap();
    let mut scene = SceneFile::default();
    let mut block = |name: &str, position, scale| {
        let id = scene.add(name, None, vec![Part::new(SHAPE), Part::new(COLLIDER)]);
        let place = &mut scene.get_mut(id).unwrap().place;
        *place = Place::at(position);
        place.scale = scale;
    };
    block("Floor", [0.0, -0.5, 0.0], [30.0, 1.0, 30.0]);
    block("Wall", [0.0, 1.0, 0.0], [1.0, 2.0, 12.0]);
    let person = |more: Part| {
        let form = Value::Text("Capsule".into());
        let shape = Part::new(SHAPE).with("form", form);
        vec![
            shape,
            Part::new(COLLIDER),
            Part::new(CHARACTER),
            Part::new(BODY).with("moves", Value::Text("By scripts".into())),
            more,
        ]
    };
    let player = scene.add("Player", None, person(Part::new(LIGHT)));
    scene.get_mut(player).unwrap().place = Place::at([5.0, 1.0, 0.0]);
    let mut parts = person(Part::new("Hunter"));
    parts.push(Part::new(LIGHT));
    let hunter = scene.add("Hunter", None, parts);
    scene.get_mut(hunter).unwrap().place = Place::at([-5.0, 1.0, 0.0]);
    show(app.world_mut(), &scene, Path::new(""));
    // The straight way is 10 m, and round the wall it is about 16 m.
    let ticks = app
        .world()
        .resource::<TickTime>()
        .delta
        .as_secs_f32()
        .recip()
        * 8.0;
    app.run_ticks(ticks as u64).unwrap();
    let world = app.world();
    let entity = |id| world.resource::<Shown>().entity(id).unwrap();
    let at = |id| world.get::<Transform>(entity(id)).unwrap().translation;
    let distance = at(player).distance(at(hunter));
    assert!(distance < 1.5, "{} {}", at(player), at(hunter));
    assert_eq!(
        world.get::<PointLight>(entity(hunter)).unwrap().strength,
        9.0
    );
}
