//! Small worlds in which things fall.

use std::sync::Arc;

use astra_engine::prelude::*;

use crate::{
    Body, Character, Collider, Footing, Layers, Locks, Look, PartOf, Physics, PhysicsGem, Pushes,
    Shape, Triangles, Velocity, Walk,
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

/// Its middle is 0.9 m above its feet.
fn person(app: &mut App, place: Transform, velocity: Vec3) -> Entity {
    let walk = Walk::to(velocity);
    app.set_tick_rate(TickRate::new(60).unwrap());
    app.world_mut()
        .spawn((Character::default(), walk, place))
        .id()
}
fn block(app: &mut App, size: Vec3, place: Transform) -> Entity {
    let block = (Collider::new(Shape::Box(size)), place);
    app.world_mut().spawn(block).id()
}
fn footing(app: &App, entity: Entity) -> Footing {
    *app.world().get(entity).unwrap()
}

#[test]
fn a_person_walks_as_fast_as_told_and_stops_at_walls() {
    let mut app = app();
    let ground = floor(&mut app);
    let walks = person(&mut app, at(0.0, 0.95, 0.0), Vec3::X * 4.0);
    app.run_ticks(120).unwrap();
    let place_ = place(&app, walks);
    assert!((place_.x - 8.0).abs() < 0.35, "{place_}");
    assert!(
        (place_.y - 0.91).abs() < 0.005 && place_.z.abs() < 1e-3,
        "{place_}"
    );
    assert_eq!(footing(&app, walks).ground(), Some(ground));
    // It slides along a wall that it does not walk straight into, and stops in a corner.
    block(&mut app, Vec3::new(1.0, 3.0, 20.0), at(11.0, 1.5, 0.0));
    app.world_mut().get_mut::<Walk>(walks).unwrap().velocity = Vec3::new(4.0, 0.0, 2.0);
    app.run_ticks(120).unwrap();
    let there = place(&app, walks);
    assert!(
        (there.x - 10.14).abs() < 0.02 && (there.z - 4.0).abs() < 0.3,
        "{there}"
    );
    block(&mut app, Vec3::new(20.0, 3.0, 1.0), at(5.0, 1.5, 8.0));
    app.run_ticks(180).unwrap();
    let corner = place(&app, walks);
    assert!(
        (corner.x - 10.14).abs() < 0.02 && (corner.z - 7.14).abs() < 0.02,
        "{corner}"
    );
    for _ in 0..60 {
        app.run_ticks(1).unwrap();
        assert!(place(&app, walks).distance(corner) < 1e-3, "it trembles");
    }
}

#[test]
fn a_person_walks_up_and_down_stairs_but_not_up_a_wall() {
    let mut app = app();
    floor(&mut app);
    for i in 0..10_u8 {
        let high = 0.25 * f32::from(i + 1);
        let place = at(2.0 + 0.4 * f32::from(i), high / 2.0, 0.0);
        block(&mut app, Vec3::new(0.4, high, 4.0), place);
    }
    let walks = person(&mut app, at(0.0, 0.91, 0.0), Vec3::X * 3.0);
    let mut highest = 0.0_f32;
    let mut before = 0.9;
    for _ in 0..112 {
        app.run_ticks(1).unwrap();
        let y = place(&app, walks).y;
        assert!(y > before - 0.02, "it falls back from {before} to {y}");
        assert!(y - before < 0.2, "it jumps from {before} to {y}");
        before = y;
        highest = highest.max(y);
    }
    assert!((highest - 3.41).abs() < 0.02, "{highest}");
    // Down again it stays on the steps.
    app.world_mut().get_mut::<Walk>(walks).unwrap().velocity = Vec3::X * -3.0;
    for _ in 0..110 {
        app.run_ticks(1).unwrap();
        assert!(
            footing(&app, walks).ground().is_some(),
            "{}",
            place(&app, walks)
        );
    }
    assert!((place(&app, walks).y - 0.91).abs() < 0.01);
    // 0.5 m are too much.
    block(&mut app, Vec3::new(1.0, 0.5, 4.0), at(-4.0, 0.25, 0.0));
    app.run_ticks(120).unwrap();
    let there = place(&app, walks);
    assert!(
        (there.x + 3.15).abs() < 0.03 && (there.y - 0.91).abs() < 0.01,
        "{there}"
    );
}

fn ramp(app: &mut App, degrees: f32) {
    let mut place = Transform::default();
    place.rotation = Quat::from_rotation_z(degrees.to_radians());
    // The middle of its surface is at the origin.
    place.translation = place.rotation * Vec3::Y * -0.5;
    block(app, Vec3::new(40.0, 1.0, 10.0), place);
}

#[test]
fn a_person_stands_on_a_slope_and_slides_down_a_steep_one() {
    for (degrees, holds) in [(30.0_f32, true), (45.0, true), (60.0, false)] {
        let mut app = app();
        ramp(&mut app, degrees);
        let stands = person(&mut app, at(0.0, 1.6, 0.0), Vec3::ZERO);
        app.run_ticks(60).unwrap();
        let first = place(&app, stands);
        app.run_ticks(60).unwrap();
        let far = place(&app, stands).distance(first);
        assert_eq!(far < 1e-3, holds, "{degrees}: {far}");
        assert_eq!(footing(&app, stands).ground().is_some(), holds);
        // Up the slope it is as fast as on level ground, or it gets nowhere.
        app.world_mut().get_mut::<Walk>(stands).unwrap().velocity = Vec3::X * 3.0;
        let first = place(&app, stands);
        app.run_ticks(60).unwrap();
        let way = place(&app, stands) - first;
        if holds {
            assert!((way.x - 3.0).abs() < 0.2, "{degrees}: {way}");
            assert!((way.y / way.x - degrees.to_radians().tan()).abs() < 0.02);
        } else {
            assert!(way.y < 0.0, "{degrees}: {way}");
        }
    }
}

#[test]
fn a_jump_is_as_high_as_asked_for() {
    let mut app = app();
    floor(&mut app);
    let jumps = person(&mut app, at(0.0, 0.95, 0.0), Vec3::ZERO);
    app.run_ticks(20).unwrap();
    let ground = place(&app, jumps).y;
    let mut highest = 0.0_f32;
    // It asks for another one in the air, long before it lands, which is forgotten.
    for i in 0..90 {
        if i == 0 || i == 10 {
            app.world_mut().get_mut::<Walk>(jumps).unwrap().jump(1.2);
        }
        app.run_ticks(1).unwrap();
        highest = highest.max(place(&app, jumps).y - ground);
    }
    assert!((highest - 1.2).abs() < 0.03, "{highest}");
    assert!((place(&app, jumps).y - ground).abs() < 1e-3);
    // A ceiling ends it early.
    block(&mut app, Vec3::new(4.0, 1.0, 4.0), at(0.0, 2.8, 0.0));
    app.world_mut().get_mut::<Walk>(jumps).unwrap().jump(1.2);
    for _ in 0..60 {
        app.run_ticks(1).unwrap();
        assert!(place(&app, jumps).y < 1.41);
    }
    assert!((place(&app, jumps).y - ground).abs() < 1e-3);
}

#[test]
fn a_person_goes_along_with_a_lift() {
    let mut app = app();
    let shape = Shape::Box(Vec3::new(4.0, 0.2, 4.0));
    let lift = (Body::by_rules(), Collider::new(shape), at(0.0, 0.0, 0.0));
    let lift = app.world_mut().spawn(lift).id();
    let stands = person(&mut app, at(0.5, 1.05, 0.0), Vec3::ZERO);
    app.run_ticks(10).unwrap();
    let before = place(&app, stands) - place(&app, lift);
    for way in [Vec3::new(0.05, 0.05, 0.0), Vec3::new(-0.02, -0.05, 0.03)] {
        for _ in 0..60 {
            app.world_mut()
                .get_mut::<Transform>(lift)
                .unwrap()
                .translation += way;
            app.run_ticks(1).unwrap();
            let now = place(&app, stands) - place(&app, lift);
            assert!(now.distance(before) < 0.02, "{before} {now}");
        }
    }
}

#[test]
fn a_person_pushes_what_is_light_and_not_what_is_heavy() {
    let mut app = app();
    floor(&mut app);
    let mut load = |mass, z| {
        let body = Body {
            mass,
            ..Body::default()
        };
        let load = (body, cube(1.0), at(3.0, 0.5, z));
        app.world_mut().spawn(load).id()
    };
    let (light, heavy) = (load(20.0, 0.0), load(2000.0, 5.0));
    let one = person(&mut app, at(0.0, 0.95, 0.0), Vec3::X * 3.0);
    let two = person(&mut app, at(0.0, 0.95, 5.0), Vec3::X * 3.0);
    app.run_ticks(180).unwrap();
    assert!(place(&app, light).x > 6.0, "{}", place(&app, light));
    assert!(
        (place(&app, heavy).x - 3.0).abs() < 0.1,
        "{}",
        place(&app, heavy)
    );
    assert!(place(&app, one).x > 5.0 && (place(&app, two).x - 2.14).abs() < 0.1);
}

#[test]
fn people_do_not_walk_through_each_other() {
    let mut app = app();
    floor(&mut app);
    let all: Vec<Entity> = (0..60_u8)
        .map(|i| {
            let (sin, cos) = (f32::from(i) * 2.4).sin_cos();
            let far = 2.0 + f32::from(i) * 0.15;
            person(&mut app, at(cos * far, 0.95, sin * far), Vec3::ZERO)
        })
        .collect();
    for _ in 0..300 {
        for entity in &all {
            let way = -place(&app, *entity).with_y(0.0).normalize_or_zero();
            app.world_mut().get_mut::<Walk>(*entity).unwrap().velocity = way * 3.0;
        }
        app.run_ticks(1).unwrap();
    }
    for (i, a) in all.iter().enumerate() {
        let a = place(&app, *a);
        assert!((a.y - 0.91).abs() < 0.02, "{a}");
        assert!(a.length() < 6.0, "{a}");
        for b in &all[..i] {
            let far = a.distance(place(&app, *b));
            assert!(far > 0.64, "{far}");
        }
    }
}
