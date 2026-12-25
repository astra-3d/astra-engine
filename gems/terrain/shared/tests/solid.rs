//! Things on land.
#![cfg(feature = "physics")]

use std::io::Result;

use ae_gem_physics::{
    Body, Character, Collider, Footing, Physics, PhysicsGem, Shape, Velocity, Walk,
};
use ae_gem_terrain::*;
use astra_engine::prelude::*;

struct Hills;

impl Ground for Hills {
    fn height(&self, x: f64, z: f64) -> f32 {
        ((x / 60.0).sin() * 8.0 + (z / 45.0).cos() * 6.0) as f32
    }
    fn layers(&self, _: f64, _: f64) -> [f32; 8] {
        [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    }
}
impl Source for Hills {
    type Ground<'a> = Self;
    fn ground(&self, _: [f64; 2], _: f64) -> Result<Self> {
        Ok(Self)
    }
}

/// Far away from the middle of the world.
const FIRST: Sector = Sector::new(500_000, -3);

fn app(folder: &std::path::Path) -> (App, Relief) {
    let area = Area {
        first: FIRST,
        size: [2, 1],
    };
    let land = cook(&Hills, area, Scale::for_range(-20.0, 20.0), folder).unwrap();
    let mut relief = Relief::new(land.scale());
    for x in 0..8 {
        for z in 0..4 {
            let id = PageId {
                level: 0,
                x: i64::from(FIRST.x) * 4 + x,
                z: i64::from(FIRST.z) * 4 + z,
            };
            relief.insert(id, &land.read(id).unwrap());
        }
    }
    let mut app = App::new();
    app.add_gem(PhysicsGem)
        .add_gem(SolidLandGem::new(land))
        .set_tick_rate(TickRate::new(60).unwrap());
    (app, relief)
}
fn place(app: &App, entity: Entity) -> Position {
    Position {
        sector: *app.world().get::<Sector>(entity).unwrap(),
        local: app.world().get::<Transform>(entity).unwrap().translation,
    }
}
fn pages(app: &mut App) -> usize {
    let world = app.world_mut();
    world.query::<&SolidPage>().iter(world).count()
}

#[test]
fn a_person_walks_over_hills_and_page_edges() {
    let folder = tempfile::tempdir().unwrap();
    let (mut app, relief) = app(folder.path());
    let form = Collider::new(Shape::Capsule {
        radius: 0.4,
        height: 1.8,
    });
    // It starts on the edge between two pages and walks along it, and over the next one.
    let start = Position::new(FIRST, Vec3::new(-300.0, 0.0, 0.0));
    let start = start + Vec3::Y * (relief.height(start).unwrap() + 1.0);
    let person = (Character::default(), form, start.sector);
    let person = (person, Transform::at(start.local));
    let person = app.world_mut().spawn(person).id();
    app.run_ticks(30).unwrap();
    app.world_mut().get_mut::<Walk>(person).unwrap().velocity = Vec3::new(8.0, 0.0, 0.3);
    let mut in_the_air = 0;
    for _ in 0..1200 {
        app.run_ticks(1).unwrap();
        let at = place(&app, person);
        let over = at.local.y - 0.9 - relief.height(at).unwrap();
        // On a slope, a round end stands a little higher than the ground below its middle.
        assert!((-0.02..0.15).contains(&over), "{over} at {at:?}");
        let footing = app.world().get::<Footing>(person).unwrap();
        in_the_air += u32::from(footing.ground().is_none());
    }
    assert!(in_the_air < 10, "{in_the_air}");
    let way = place(&app, person) - start;
    assert!(way.x > 140.0, "{way}");
    // What it left behind goes away after a while.
    assert!(pages(&mut app) <= 6);
}

#[test]
fn what_appears_or_flies_quickly_does_not_fall_through() {
    let folder = tempfile::tempdir().unwrap();
    let (mut app, relief) = app(folder.path());
    let ball = |app: &mut App, x: f32, speed: Vec3| {
        let at = Position::new(FIRST, Vec3::new(x, 0.0, 100.0));
        let at = at + Vec3::Y * (relief.height(at).unwrap() + 1.0);
        let ball = (Body::default(), Collider::new(Shape::Ball(0.5)));
        let velocity = Velocity {
            linear: speed,
            ..Velocity::default()
        };
        let all = (ball, velocity, at.sector, Transform::at(at.local));
        app.world_mut().spawn(all).id()
    };
    let slow = ball(&mut app, -400.0, Vec3::ZERO);
    let fast = ball(&mut app, -300.0, Vec3::new(200.0, 0.0, 0.0));
    for _ in 0..240 {
        app.run_ticks(1).unwrap();
        for entity in [slow, fast] {
            let at = place(&app, entity);
            let over = at.local.y - relief.height(at).unwrap();
            assert!(over > 0.3, "{over} at {at:?}");
        }
    }
    // Long after everything lies still, the land below it is still there.
    let world = app.world_mut();
    world.despawn(fast);
    world.get_mut::<Body>(slow).unwrap().drag = 5.0;
    world.get_mut::<Body>(slow).unwrap().spin_drag = 20.0;
    app.run_ticks(1500).unwrap();
    let at = place(&app, slow);
    let over = at.local.y - relief.height(at).unwrap();
    assert!((0.4..0.7).contains(&over), "{over}");
    assert!(pages(&mut app) <= 2);
    assert!(app.world().resource::<Physics>().awake() <= 1);
}

#[test]
fn things_fall_through_holes_until_they_are_closed() {
    let folder = tempfile::tempdir().unwrap();
    let area = Area {
        first: FIRST,
        size: [1, 1],
    };
    let land = Land::create(folder.path(), Scale::for_range(-20.0, 20.0), area).unwrap();
    let mut app = App::new();
    app.add_gem(PhysicsGem)
        .add_gem(SolidLandGem::new(land.clone()))
        .set_tick_rate(TickRate::new(60).unwrap());
    let middle = Position::new(FIRST, Vec3::new(5.0, 0.0, 5.0));
    let brush = LandBrush {
        radius: 5.0,
        ..LandBrush::default()
    };
    let mut sculptor = Sculptor::new(land);
    // How deep a ball is after falling for a second.
    let mut fall = |x: f32| {
        let ball = (Body::default(), Collider::new(Shape::Ball(0.5)));
        let ball = (ball, FIRST, Transform::at(Vec3::new(5.0 + x, 2.0, 5.0)));
        let ball = app.world_mut().spawn(ball).id();
        app.run_ticks(60).unwrap();
        let y = place(&app, ball).local.y;
        app.world_mut().despawn(ball);
        y
    };
    assert!(fall(0.0) > 0.0);
    sculptor.touch(middle, &brush, Tool::Dig).unwrap();
    assert!(fall(0.0) < -1.0);
    assert!(fall(8.0) > 0.0);
    sculptor.touch(middle, &brush, Tool::Fill).unwrap();
    assert!(fall(0.0) > 0.0);
}
