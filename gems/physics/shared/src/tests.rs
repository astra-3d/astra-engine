//! Small worlds in which things fall.

use std::sync::Arc;

use astra_engine::prelude::*;

use crate::{
    Body, Collider, Layers, Locks, Look, PartOf, Physics, PhysicsGem, Pushes, Shape, Triangles,
    Velocity,
};

const FAR: Sector = Sector::new(976_563, -976_563);

fn app() -> App {
    let mut app = App::new();
    app.add_gem(PhysicsGem);
    app
}
fn cube(side: f32) -> Collider {
    Collider::new(Shape::Box(Vec3::splat(side)))
}
fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::at(Vec3::new(x, y, z))
}
/// Its top is at height 0.
fn floor(app: &mut App) -> Entity {
    let shape = Shape::Box(Vec3::new(40.0, 1.0, 40.0));
    let floor = (Collider::new(shape), at(0.0, -0.5, 0.0));
    app.world_mut().spawn(floor).id()
}
fn place(app: &App, entity: Entity) -> Vec3 {
    app.world().get::<Transform>(entity).unwrap().translation
}
fn physics(app: &App) -> &Physics {
    app.world().resource()
}
fn origin(local: Vec3) -> Position {
    Position::new(Sector::ORIGIN, local)
}

#[test]
fn things_fall_as_on_earth_and_come_to_rest() {
    let mut app = app();
    floor(&mut app);
    let body = (Body::default(), cube(1.0), at(0.0, 10.0, 0.0));
    let body = app.world_mut().spawn(body).id();
    app.run_ticks(20).unwrap();
    let fallen = 10.0 - place(&app, body).y;
    assert!((fallen - 4.905).abs() < 0.15, "{fallen} m in a second");
    let speed = app.world().get::<Velocity>(body).unwrap().linear.y;
    assert!((speed + 9.81).abs() < 0.1, "{speed}");
    app.run_ticks(100).unwrap();
    assert!((place(&app, body).y - 0.5).abs() < 0.01);
    // It sleeps, and nothing is written any more.
    assert_eq!(physics(&app).awake(), 0);
    assert_eq!(
        *app.world().get::<Velocity>(body).unwrap(),
        Velocity::default()
    );
    let rest = place(&app, body);
    app.run_ticks(50).unwrap();
    assert_eq!(place(&app, body), rest);
}

#[test]
fn a_tower_stands() {
    let mut app = app();
    floor(&mut app);
    let boxes: Vec<Entity> = (0..10_u8)
        .map(|i| {
            let place = at(0.0, f32::from(i) + 0.5, 0.0);
            app.world_mut()
                .spawn((Body::default(), cube(1.0), place))
                .id()
        })
        .collect();
    app.run_ticks(400).unwrap();
    for (i, entity) in (0_u8..).zip(boxes) {
        let off = place(&app, entity) - Vec3::new(0.0, f32::from(i) + 0.5, 0.0);
        assert!(off.length() < 0.05, "{i}: {off}");
    }
}

/// A box that is thrown over a floor, and where it ends.
fn thrown(sector: Sector) -> Vec3 {
    let mut app = app();
    let world = app.world_mut();
    let shape = Shape::Box(Vec3::new(9000.0, 1.0, 10.0));
    let mut ice = Collider::new(shape);
    ice.friction = 0.0;
    world.spawn((ice, at(0.0, -0.5, 0.0), sector));
    let mut slides = cube(1.0);
    slides.friction = 0.0;
    let speed = Velocity {
        linear: Vec3::X * 60.0,
        ..Velocity::default()
    };
    // Over the edge of four sectors, so that the origin has to follow.
    let body = world.spawn((Body::default(), slides, at(0.0, 0.5, 0.0), sector, speed));
    let body = body.id();
    app.run_ticks(20 * 60).unwrap();
    let place = Position::new(*app.world().get::<Sector>(body).unwrap(), place(&app, body));
    assert_ne!(physics(&app).origin, sector);
    place - Position::new(sector, Vec3::ZERO)
}

#[test]
fn a_million_kilometres_away_everything_is_the_same() {
    let near = thrown(Sector::ORIGIN);
    assert!(near.x > 3500.0 && (near.y - 0.5).abs() < 0.01, "{near}");
    assert_eq!(near, thrown(FAR));
}

#[test]
fn touches_tell_who_where_and_how_fast() {
    let mut app = app();
    let floor = floor(&mut app);
    let ball = Collider::new(Shape::Ball(0.5));
    let ball = (Body::default(), ball, at(3.0, 5.5, 0.0));
    let ball = app.world_mut().spawn(ball).id();
    let mut seen = vec![];
    for _ in 0..60 {
        app.run_ticks(1).unwrap();
        seen.extend_from_slice(physics(&app).touches());
    }
    assert_eq!(seen.len(), 1, "{seen:?}");
    let touch = seen[0];
    assert!(touch.begins && !touch.is_trigger);
    assert_eq!(touch.other(ball), Some(floor));
    let up = if touch.entities[0] == ball { 1.0 } else { -1.0 };
    assert!(touch.normal.y * up > 0.99, "{touch:?}");
    assert!((touch.speed - 9.9).abs() < 0.5, "{}", touch.speed);
    let place = touch.place.unwrap() - origin(Vec3::new(3.0, 0.0, 0.0));
    assert!(place.length() < 0.2, "{place}");
    let on: Vec<_> = physics(&app).touching(ball).collect();
    assert!(on.len() == 1 && on[0].0 == floor && on[0].1.y > 0.99);
    // One that goes away has stopped to touch.
    app.world_mut().despawn(ball);
    app.run_ticks(1).unwrap();
    let ends = physics(&app).touches();
    assert!(ends.len() == 1 && !ends[0].begins && ends[0].other(floor) == Some(ball));
    app.run_ticks(1).unwrap();
    assert!(physics(&app).touches().is_empty() && physics(&app).world.bodies.is_empty());
}

#[test]
fn a_trigger_notices_what_passes_through_it() {
    let mut app = app();
    let zone = Collider::trigger(Shape::Box(Vec3::splat(2.0)));
    let zone = app.world_mut().spawn((zone, at(0.0, 5.0, 0.0))).id();
    let falls = (Body::default(), cube(0.5), at(0.0, 10.0, -0.6));
    let falls = app.world_mut().spawn(falls).id();
    let lift = (Body::by_rules(), cube(0.5), at(8.0, 5.0, 0.6));
    let lift = app.world_mut().spawn(lift).id();
    let mut seen = vec![];
    for i in 0..40_u8 {
        let x = 8.0 - f32::from(i) * 0.4;
        app.world_mut()
            .get_mut::<Transform>(lift)
            .unwrap()
            .translation
            .x = x;
        app.run_ticks(1).unwrap();
        let touches = physics(&app).touches().iter();
        seen.extend(touches.map(|t| (t.other(zone).unwrap(), t.begins, t.is_trigger)));
    }
    for who in [falls, lift] {
        let own: Vec<_> = seen.iter().filter(|s| s.0 == who).collect();
        assert_eq!(own, [&(who, true, true), &(who, false, true)]);
    }
    assert!(place(&app, falls).y < 0.0);
}

#[test]
fn a_lift_takes_along_what_stands_on_it() {
    let mut app = app();
    let shape = Shape::Box(Vec3::new(4.0, 0.2, 4.0));
    let lift = (Body::by_rules(), Collider::new(shape), at(0.0, 0.0, 0.0));
    let lift = app.world_mut().spawn(lift).id();
    let load = (Body::default(), cube(1.0), at(0.0, 0.6, 0.0));
    let load = app.world_mut().spawn(load).id();
    for _ in 0..80 {
        let mut place = app.world_mut().get_mut::<Transform>(lift).unwrap();
        place.translation += Vec3::new(0.05, 0.05, 0.0);
        app.run_ticks(1).unwrap();
    }
    assert_eq!(place(&app, lift).x, (0..80).fold(0.0, |x, _| x + 0.05));
    let way = place(&app, load) - Vec3::new(4.0, 4.6, 0.0);
    assert!(way.length() < 0.15, "{way}");
}

#[test]
fn pushes_and_mass_follow_newton() {
    let mut app = app();
    let mut start = |mass, pushes| {
        let body = Body {
            mass,
            gravity: 0.0,
            ..Body::default()
        };
        app.world_mut().spawn((body, cube(1.0), pushes)).id()
    };
    let far = |i: f32| Layers {
        own: 1 << i as u32,
        meets: 0,
    };
    // In the tick in which it comes into the world.
    let mut kick = Pushes::default();
    kick.kick(Vec3::X * 10.0);
    let kicked = start(5.0, kick);
    let mut push = Pushes::default();
    push.push(Vec3::X * 100.0);
    let pushed = start(5.0, push);
    let mut twist = Pushes::default();
    twist.kick_at(Vec3::Z * 2.0, Vec3::X * 0.5);
    let twisted = start(1.0, twist);
    for (i, entity) in [kicked, pushed, twisted].into_iter().enumerate() {
        let mut collider = app.world_mut().get_mut::<Collider>(entity).unwrap();
        collider.layers = far(i as f32);
    }
    app.run_ticks(3).unwrap();
    let speed = |entity| *app.world().get::<Velocity>(entity).unwrap();
    assert!((speed(kicked).linear.x - 2.0).abs() < 1e-3);
    // 100 N for a single tick of 0.05 s.
    assert!((speed(pushed).linear.x - 1.0).abs() < 1e-3);
    // Around -y: 1 Nms at a box with 1/6 kg m².
    let turned = speed(twisted);
    assert!((turned.linear.z - 2.0).abs() < 1e-3, "{turned:?}");
    assert!((turned.angular.y + 6.0).abs() < 0.1, "{turned:?}");
}

#[test]
fn parts_belong_to_the_body_of_another() {
    let mut app = app();
    floor(&mut app);
    // A hammer: only the long handle would lie flat, but its head holds it up.
    let handle = Shape::Box(Vec3::new(2.0, 0.1, 0.1));
    let hammer = (Body::default(), Collider::new(handle), at(0.0, 2.0, 0.0));
    let hammer = app.world_mut().spawn(hammer).id();
    let part = PartOf {
        body: hammer,
        place: Vec3::X,
        turn: Quat::IDENTITY,
    };
    let head = app.world_mut().spawn((cube(0.6), part, at(1.0, 2.0, 0.0)));
    let head = head.id();
    app.run_ticks(100).unwrap();
    let transform = *app.world().get::<Transform>(hammer).unwrap();
    let head_at = transform.translation + transform.rotation * Vec3::X;
    assert!((head_at.y - 0.3).abs() < 0.02, "{head_at}");
    let touching: Vec<_> = physics(&app).touching(head).collect();
    assert_eq!(touching.len(), 1);
    // Without the body it stays where it is in the world.
    app.world_mut().despawn(hammer);
    app.run_ticks(10).unwrap();
    assert!(physics(&app).world.bodies.is_empty());
    let look = Look::default();
    let down = |x| physics(&app).ray(origin(Vec3::new(x, 9.0, 0.0)), Vec3::NEG_Y, 99.0, &look);
    assert_eq!(down(1.0).map(|h| h.entity), Some(head));
    assert_ne!(down(0.0).map(|h| h.entity), Some(head));
}

#[test]
fn rays_find_the_first_thing() {
    let mut app = app();
    let floor = floor(&mut app);
    let zone = Collider::trigger(Shape::Ball(1.0));
    let zone = app.world_mut().spawn((zone, at(0.0, 6.0, 0.0))).id();
    let mut wall = cube(1.0);
    wall.layers.own = 2;
    let wall = app.world_mut().spawn((wall, at(0.0, 3.0, 0.0))).id();
    app.run_ticks(1).unwrap();
    let from = origin(Vec3::Y * 10.0);
    let down = |look: &Look| physics(&app).ray(from, Vec3::NEG_Y * 7.0, 50.0, look);
    let hit = down(&Look::default()).unwrap();
    assert_eq!((hit.entity, hit.normal), (wall, Vec3::Y));
    assert!((hit.distance - 6.5).abs() < 1e-4);
    assert!((hit.place - origin(Vec3::Y * 3.5)).length() < 1e-4);
    assert_eq!(down(&Look::except(wall)).unwrap().entity, floor);
    let all = Look {
        triggers: true,
        ..Look::default()
    };
    assert_eq!(down(&all).unwrap().entity, zone);
    let first = Look {
        layers: 1,
        ..Look::default()
    };
    assert_eq!(down(&first).unwrap().entity, floor);
    // A ray passes beside the wall, and a ball does not.
    let from = origin(Vec3::new(0.7, 10.0, 0.0));
    let look = Look::default();
    let way = Vec3::NEG_Y;
    assert_eq!(
        physics(&app).ray(from, way, 50.0, &look).unwrap().entity,
        floor
    );
    let ball = physics(&app).ball_ray(from, 0.4, way, 50.0, &look).unwrap();
    assert_eq!(ball.entity, wall);
    assert!(
        (ball.place - origin(Vec3::new(0.5, 3.5, 0.0))).length() < 0.01,
        "{ball:?}"
    );
    assert_eq!(
        physics(&app).around(origin(Vec3::Y * 3.0), 1.0, &look),
        [wall]
    );
    assert!(physics(&app).ray(from, Vec3::ZERO, 50.0, &look).is_none());
}

#[test]
fn every_shape_lies_on_the_floor_at_its_scale() {
    let mut app = app();
    floor(&mut app);
    let (radius, height) = (0.5, 1.0);
    let corners: Vec<Vec3> = (0..8_u8)
        .map(|i| Vec3::new(f32::from(i & 1), f32::from(i >> 1 & 1), f32::from(i >> 2)) - 0.5)
        .collect();
    let mesh = Triangles {
        points: corners.clone(),
        corners: vec![[0, 1, 2]],
    };
    let shapes = [
        Shape::Box(Vec3::ONE),
        Shape::Ball(radius),
        Shape::Cylinder { radius, height },
        Shape::Cone { radius, height },
        Shape::Hull(Arc::new(corners)),
        // It falls, so all of its points count.
        Shape::Mesh(Arc::new(mesh)),
    ];
    let mut all = vec![];
    for (i, shape) in (0_u8..).zip(shapes) {
        let mut place = at(f32::from(i) * 4.0 - 10.0, 2.0, 0.0);
        place.scale = Vec3::splat(2.0);
        let body = Body {
            locks: Locks {
                turn: [true; 3],
                ..Locks::default()
            },
            ..Body::default()
        };
        let new = (body, Collider::new(shape), place);
        all.push(app.world_mut().spawn(new).id());
    }
    app.run_ticks(60).unwrap();
    for entity in &all {
        let place = place(&app, *entity);
        assert!((place.y - 1.0).abs() < 0.02, "{place}");
    }
    // Smaller ones fall further.
    for entity in &all {
        app.world_mut().get_mut::<Transform>(*entity).unwrap().scale = Vec3::ONE;
    }
    app.run_ticks(60).unwrap();
    for entity in &all {
        let place = place(&app, *entity);
        assert!((place.y - 0.5).abs() < 0.02, "{place}");
    }
}

#[test]
fn a_mesh_is_a_floor_from_both_sides() {
    let mut app = app();
    let points = [[-9.0, -9.0], [9.0, -9.0], [9.0, 9.0], [-9.0, 9.0]];
    let points = points.map(|[x, z]| Vec3::new(x, 0.0, z)).to_vec();
    for (x, corners) in [
        (0.0, vec![[0, 2, 1], [0, 3, 2]]),
        (50.0, vec![[0, 1, 2], [0, 2, 3]]),
    ] {
        let points = points.clone();
        let mesh = Shape::Mesh(Arc::new(Triangles { points, corners }));
        app.world_mut()
            .spawn((Collider::new(mesh), at(x, 0.0, 0.0)));
        let falls = (Body::default(), cube(1.0), at(x, 3.0, 0.0));
        let falls = app.world_mut().spawn(falls).id();
        app.run_ticks(60).unwrap();
        assert!(
            (place(&app, falls).y - 0.5).abs() < 0.02,
            "{}",
            place(&app, falls)
        );
    }
}

#[test]
fn changes_by_hand_are_followed() {
    let mut app = app();
    let ground = floor(&mut app);
    let body = (Body::default(), cube(1.0), at(0.0, 0.5, 0.0));
    let body = app.world_mut().spawn(body).id();
    app.run_ticks(60).unwrap();
    assert_eq!(physics(&app).awake(), 0);
    // Taken up, it falls again.
    app.world_mut()
        .get_mut::<Transform>(body)
        .unwrap()
        .translation
        .y = 4.0;
    app.run_ticks(1).unwrap();
    assert!(place(&app, body).y < 4.0 && place(&app, body).y > 3.9);
    app.run_ticks(60).unwrap();
    assert!((place(&app, body).y - 0.5).abs() < 0.02);
    // Another speed wakes it.
    app.world_mut().get_mut::<Velocity>(body).unwrap().linear.y = 5.0;
    app.run_ticks(4).unwrap();
    assert!(place(&app, body).y > 1.0);
    app.run_ticks(60).unwrap();
    // Without the floor it falls, also out of its sleep.
    app.world_mut().despawn(ground);
    app.run_ticks(20).unwrap();
    assert!(place(&app, body).y < -3.0);
    // Without its body it stays.
    app.world_mut().entity_mut(body).remove::<Body>();
    app.run_ticks(1).unwrap();
    let there = place(&app, body);
    app.run_ticks(20).unwrap();
    assert_eq!(place(&app, body), there);
    assert_eq!(physics(&app).world.colliders.len(), 1);
}

#[test]
fn numbers_that_are_none_do_no_harm() {
    let mut app = app();
    floor(&mut app);
    let good = (Body::default(), cube(1.0), at(5.0, 0.5, 0.0));
    let good = app.world_mut().spawn(good).id();
    let bad = f32::NAN;
    let world = app.world_mut();
    let wild = Body {
        mass: bad,
        gravity: bad,
        drag: bad,
        ..Body::default()
    };
    let mut push = Pushes::default();
    push.push(Vec3::splat(bad));
    world.spawn((wild, cube(1.0), push, at(0.0, 0.5, 0.0)));
    world.spawn((Body::default(), cube(bad), at(0.0, 3.0, 0.0)));
    world.spawn((Body::default(), cube(1.0), at(bad, 3.0, 0.0)));
    world.spawn((Body::default(), at(0.0, 9.0, 0.0)));
    world.spawn((
        Collider::new(Shape::Hull(Arc::default())),
        at(0.0, 9.0, 0.0),
    ));
    app.run_ticks(60).unwrap();
    assert!((place(&app, good).y - 0.5).abs() < 0.02);
}
