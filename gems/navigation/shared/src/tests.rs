use ae_gem_physics::{Character, Collider, PhysicsGem, Shape};
use astra_engine::prelude::*;

use crate::{Going, NavigationGem, Paths, Trip, Way};

fn app() -> App {
    let mut app = App::new();
    app.add_gem(PhysicsGem).add_gem(NavigationGem);
    app.set_tick_rate(TickRate::new(60).unwrap());
    app
}

fn block(app: &mut App, size: [f32; 3], place: [f32; 3]) -> Entity {
    let form = Collider::new(Shape::Box(size.into()));
    let world = app.world_mut();
    world.spawn((form, Transform::at(place.into()))).id()
}

fn floor(app: &mut App) {
    block(app, [200.0, 1.0, 200.0], [0.0, -0.5, 0.0]);
}

fn at(x: f32, y: f32, z: f32) -> Position {
    Position::default() + Vec3::new(x, y, z)
}

fn walker(app: &mut App, from: [f32; 2], trip: Trip) -> Entity {
    let place = Transform::at(Vec3::new(from[0], 0.95, from[1]));
    let world = app.world_mut();
    world.spawn((Character::default(), trip, place)).id()
}

fn place(app: &App, entity: Entity) -> Vec3 {
    app.world().get::<Transform>(entity).unwrap().translation
}

fn going(app: &App, entity: Entity) -> Going {
    app.world().get::<Way>(entity).unwrap().going()
}

/// Ticks until all have arrived.
fn arrive(app: &mut App, all: &[Entity], most: u32) -> u32 {
    for tick in 0..most {
        if all.iter().all(|e| going(app, *e) == Going::There) {
            return tick;
        }
        app.run_ticks(1).unwrap();
    }
    let left: Vec<_> = (all.iter())
        .filter(|e| going(app, **e) != Going::There)
        .map(|e| (going(app, *e), place(app, *e)))
        .collect();
    panic!(
        "{} of {} are not there: {:?}",
        left.len(),
        all.len(),
        &left[..left.len().min(5)]
    );
}

#[test]
fn it_goes_round_a_wall_on_a_short_way() {
    let mut app = app();
    floor(&mut app);
    block(&mut app, [1.0, 3.0, 20.0], [0.0, 1.5, 0.0]);
    let one = walker(&mut app, [-5.0, 0.0], Trip::to(at(5.0, 0.0, 0.0), 4.0));
    let ticks = arrive(&mut app, &[one], 60 * 12);
    // Round the end it is about 2 × √(5² + 10.4²) = 23 m, which take 5.8 s.
    assert!(ticks < 60 * 7, "{ticks}");
    assert!(
        (place(&app, one) - Vec3::new(5.0, 0.95, 0.0))
            .with_y(0.0)
            .length()
            < 0.35
    );
}

#[test]
fn it_goes_through_a_door_and_up_stairs() {
    let mut app = app();
    floor(&mut app);
    // A door of 1 m, which is not where cells would like it.
    block(&mut app, [0.2, 3.0, 50.0], [0.0, 1.5, -25.4]);
    block(&mut app, [0.2, 3.0, 50.0], [0.0, 1.5, 25.6]);
    for i in 0..10_u8 {
        let i = f32::from(i);
        block(
            &mut app,
            [0.4, 0.3, 3.0],
            [6.0 + i * 0.4, 0.15 + i * 0.3, 0.0],
        );
    }
    block(&mut app, [6.0, 0.3, 6.0], [12.8, 2.85, 0.0]);
    let up = walker(&mut app, [-5.0, 8.0], Trip::to(at(13.0, 3.0, 0.0), 4.0));
    let below = walker(&mut app, [-5.0, -8.0], Trip::to(at(13.0, 0.0, 0.0), 4.0));
    arrive(&mut app, &[up, below], 60 * 20);
    assert!((place(&app, up).y - 3.9).abs() < 0.2, "{}", place(&app, up));
    assert!(
        (place(&app, below).y - 0.9).abs() < 0.2,
        "{}",
        place(&app, below)
    );
}

#[test]
fn it_goes_beside_something_that_stands_on_a_pedestal() {
    let mut app = app();
    floor(&mut app);
    block(&mut app, [1.0, 1.0, 1.0], [8.0, 0.5, 3.0]);
    // In the corner of four tiles.
    block(&mut app, [1.0, 1.0, 1.0], [0.0, 0.5, 0.0]);
    let from_afar = Trip {
        near: 1.2,
        ..Trip::to(at(8.0, 1.1, 3.0), 4.0)
    };
    let one = walker(&mut app, [-30.0, 0.0], from_afar);
    let near = walker(&mut app, [5.0, 6.0], Trip::to(at(8.0, 1.1, 3.0), 4.0));
    arrive(&mut app, &[one, near], 60 * 15);
    for one in [one, near] {
        let place = place(&app, one);
        let far = (place - Vec3::new(8.0, 0.9, 3.0)).with_y(0.0).length();
        assert!(far < 1.5 && (place.y - 0.9).abs() < 0.1, "{place}");
    }
    let middle = Trip {
        near: 1.2,
        ..Trip::to(at(0.0, 1.15, 0.0), 4.0)
    };
    let two = walker(&mut app, [-20.0, 9.0], middle);
    arrive(&mut app, &[two], 60 * 15);
    // Nobody can reach a high tower.
    block(&mut app, [1.0, 6.0, 1.0], [-8.0, 3.0, 3.0]);
    let up = walker(&mut app, [-5.0, 6.0], Trip::to(at(-8.0, 6.0, 3.0), 4.0));
    app.run_ticks(200).unwrap();
    assert_eq!(going(&app, up), Going::NoWay);
}

#[test]
fn it_goes_around_a_bench_to_the_place_behind_it() {
    let mut app = app();
    floor(&mut app);
    block(&mut app, [2.2, 0.44, 0.5], [-16.0, 0.22, -6.0]);
    let mut all = Vec::new();
    for (i, x) in [-16.7, -16.2, -15.8, -15.3].into_iter().enumerate() {
        // The height of a place is that of the middle of the bench.
        let to = at(-16.5 + (i % 2) as f32, 0.22, -6.65);
        let trip = Trip {
            near: 0.25,
            ..Trip::to(to, 1.5)
        };
        let one = walker(&mut app, [x, -5.0 + i as f32], trip);
        app.run_ticks(60 * 8).unwrap();
        all.push(going(&app, one));
        app.world_mut().despawn(one);
    }
    assert_eq!(all, [Going::There; 4]);
}

#[test]
fn it_notices_when_a_door_opens_and_closes() {
    let mut app = app();
    floor(&mut app);
    for (size, middle) in [
        ([10.0, 3.0, 0.5], [5.0, 1.5, 0.0]),
        ([10.0, 3.0, 0.5], [5.0, 1.5, 10.0]),
        ([0.5, 3.0, 10.0], [10.0, 1.5, 5.0]),
    ] {
        block(&mut app, size, middle);
    }
    let door = block(&mut app, [0.5, 3.0, 10.0], [0.0, 1.5, 5.0]);
    let one = walker(&mut app, [-5.0, 5.0], Trip::to(at(5.0, 0.0, 5.0), 4.0));
    app.run_ticks(120).unwrap();
    assert_eq!(going(&app, one), Going::NoWay);
    app.world_mut()
        .get_mut::<Transform>(door)
        .unwrap()
        .translation
        .y = 20.0;
    arrive(&mut app, &[one], 60 * 6);
    // Shut in.
    app.world_mut()
        .get_mut::<Transform>(door)
        .unwrap()
        .translation
        .y = 1.5;
    app.run_ticks(30).unwrap();
    let out = Trip::to(at(-5.0, 0.0, 5.0), 4.0);
    app.world_mut().entity_mut(one).insert(out);
    app.run_ticks(120).unwrap();
    assert_eq!(going(&app, one), Going::NoWay);
}

#[test]
fn it_follows_somebody_who_moves() {
    let mut app = app();
    floor(&mut app);
    block(&mut app, [1.0, 3.0, 20.0], [0.0, 1.5, 0.0]);
    let prey = walker(&mut app, [5.0, 0.0], Trip::to(at(20.0, 0.0, 20.0), 2.0));
    let hunter = walker(&mut app, [-5.0, 0.0], Trip::after(prey, 5.0));
    app.run_ticks(60 * 20).unwrap();
    let far = (place(&app, prey) - place(&app, hunter)).length();
    assert!(far < 1.4, "{far}");
    app.world_mut().entity_mut(hunter).remove::<Trip>();
    let before = place(&app, hunter);
    app.run_ticks(30).unwrap();
    assert!(place(&app, hunter).distance(before) < 0.3, "it stops");
}

/// Pseudorandom numbers from 0 to 1.
fn random(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed % 10_000) as f32 / 10_000.0
}

/// A maze of walls, far from the middle of the world too. Everybody gets everywhere.
#[test]
fn everybody_finds_a_way_through_mazes() {
    for (seed, sector) in [
        (1, Sector::ORIGIN),
        (2, Sector::new(100_000, -7)),
        (3, Sector::ORIGIN),
    ] {
        let mut seed = seed * 7919;
        let mut app = app();
        // Across the corner of four sectors.
        let middle = Position::new(sector, Vec3::new(512.0, 0.0, 512.0));
        let mut put = |size: Vec3, way: Vec3| {
            let place = middle + way;
            let form = Collider::new(Shape::Box(size));
            app.world_mut()
                .spawn((form, place.sector, Transform::at(place.local)));
        };
        put(Vec3::new(82.0, 1.0, 82.0), Vec3::Y * -0.5);
        // Each room of 5 m has a wall on one of two sides, so all rooms hang together.
        for x in 0..16_u8 {
            for z in 0..16_u8 {
                let way = Vec3::new(f32::from(x) * 5.0 - 40.0, 1.5, f32::from(z) * 5.0 - 40.0);
                match (x, z) {
                    // Beside the wall around everything.
                    (0, _) | (_, 0) => {}
                    _ if random(&mut seed) < 0.5 => {
                        put(Vec3::new(5.2, 3.0, 0.2), way + Vec3::X * 2.5)
                    }
                    _ => put(Vec3::new(0.2, 3.0, 5.2), way + Vec3::Z * 2.5),
                }
            }
        }
        for (size, way) in [
            (Vec3::new(82.0, 3.0, 0.5), Vec3::Z * 40.0),
            (Vec3::new(82.0, 3.0, 0.5), Vec3::Z * -40.0),
            (Vec3::new(0.5, 3.0, 82.0), Vec3::X * 40.0),
            (Vec3::new(0.5, 3.0, 82.0), Vec3::X * -40.0),
        ] {
            put(size, way + Vec3::Y * 1.5);
        }
        let mut room = || (random(&mut seed) * 15.99).floor() * 5.0 - 37.5;
        let walkers: Vec<Entity> = (0..60)
            .map(|_| {
                let from = middle + Vec3::new(room(), 0.95, room());
                let to = middle + Vec3::new(room(), 0.0, room());
                let trip = Trip::to(to, 6.0);
                let all = (
                    Character::default(),
                    trip,
                    from.sector,
                    Transform::at(from.local),
                );
                app.world_mut().spawn(all).id()
            })
            .collect();
        arrive(&mut app, &walkers, 60 * 120);
    }
}

#[test]
fn two_crowds_pass_each_other_and_share_a_search() {
    let mut app = app();
    floor(&mut app);
    block(&mut app, [1.0, 3.0, 30.0], [0.0, 1.5, 0.0]);
    let mut all = Vec::new();
    for i in 0..100_u8 {
        let (x, z) = (f32::from(i % 10) * 1.2, f32::from(i / 10) * 1.2 - 5.0);
        for side in [1.0, -1.0] {
            let to = at(-20.0 * side, 0.0, 0.0);
            all.push(walker(&mut app, [side * (15.0 + x), z], Trip::to(to, 4.0)));
        }
    }
    app.run_ticks(30).unwrap();
    assert!(app.world().resource::<Paths>().goals() <= 4);
    // Forty times it took between 31 and 39 s.
    let ticks = arrive(&mut app, &all, 60 * 60);
    assert!(ticks < 60 * 50, "{ticks}");
    // Whoever waits in the queue is not there yet. A hundred fill a circle of about 5 m.
    for (i, one) in all.iter().enumerate() {
        let goal = Vec3::X * if i % 2 == 0 { -20.0 } else { 20.0 };
        let far = (place(&app, *one) - goal).with_y(0.0).length();
        assert!(far < 11.0, "{far} m");
    }
}
