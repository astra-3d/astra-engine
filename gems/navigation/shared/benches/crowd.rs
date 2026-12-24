//! What a tick costs with thousands who find their way through a town of houses: all after one
//! who runs about, and each to a place of its own.

use std::time::Instant;

use ae_gem_navigation::{Going, Navigate, NavigationGem, Paths, Trip, Way};
use ae_gem_physics::{Character, Collider, PhysicsGem, Shape, Simulate};
use astra_engine::prelude::*;

/// How long the systems of this gem took.
#[derive(Resource)]
struct Clock(Instant, f64);

fn town(app: &mut App) {
    let mut put = |size: Vec3, place: Vec3| {
        let form = Collider::new(Shape::Box(size));
        app.world_mut().spawn((form, Transform::at(place)));
    };
    put(Vec3::new(400.0, 1.0, 400.0), Vec3::Y * -0.5);
    // Houses of 10 m with streets of 6 m, and every third is an open yard with a door.
    for i in 0..400_u16 {
        let (x, z) = (f32::from(i % 20), f32::from(i / 20));
        let middle = Vec3::new(x - 9.5, 0.0, z - 9.5) * 16.0;
        if i % 3 != 0 {
            put(Vec3::new(10.0, 6.0, 10.0), middle + Vec3::Y * 3.0);
            continue;
        }
        for (size, way) in [
            (Vec3::new(10.0, 3.0, 0.3), Vec3::Z * 5.0),
            (Vec3::new(10.0, 3.0, 0.3), Vec3::Z * -5.0),
            (Vec3::new(0.3, 3.0, 10.0), Vec3::X * 5.0),
            (Vec3::new(0.3, 3.0, 4.0), Vec3::new(-5.0, 0.0, -3.0)),
            (Vec3::new(0.3, 3.0, 4.0), Vec3::new(-5.0, 0.0, 3.0)),
        ] {
            put(size, middle + way + Vec3::Y * 1.5);
        }
    }
}

/// A place in a street.
fn street(i: u32) -> Vec3 {
    let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
    let far = 12.0 + (i as f32).sqrt() * 1.35;
    let snap = |v: f32| (v / 16.0).round() * 16.0;
    let (x, z) = (cos * far, sin * far);
    if i.is_multiple_of(2) {
        Vec3::new(snap(x) + (i % 7) as f32 * 0.7 - 2.1, 0.95, z)
    } else {
        Vec3::new(x, 0.95, snap(z) + (i % 7) as f32 * 0.7 - 2.1)
    }
}

fn run(count: u32, is_hunt: bool) {
    let mut app = App::new();
    app.add_gem(PhysicsGem).add_gem(NavigationGem);
    app.set_tick_rate(TickRate::new(60).unwrap());
    app.insert_resource(Clock(Instant::now(), 0.0));
    let begin = |mut clock: ResMut<Clock>| clock.0 = Instant::now();
    let end = |mut clock: ResMut<Clock>| clock.1 = clock.0.elapsed().as_secs_f64() * 1000.0;
    app.add_systems(FixedUpdate, begin.before(Navigate));
    app.add_systems(FixedUpdate, end.after(Navigate).before(Simulate));
    town(&mut app);
    let goal = |i: u32| Position::default() + street(i).with_y(0.0);
    // It always goes on to the next place.
    let prey = (Character::default(), Transform::at(street(0)));
    let prey = app.world_mut().spawn((prey, Trip::to(goal(1), 5.0))).id();
    let all: Vec<Entity> = (0..count)
        .map(|i| {
            let trip = if is_hunt {
                Trip::after(prey, 3.5)
            } else {
                Trip::to(goal((i * 7919 + 13) % count), 3.5)
            };
            let walker = (Character::default(), Transform::at(street(i + 8)), trip);
            app.world_mut().spawn(walker).id()
        })
        .collect();
    let mut ticks = [Vec::new(), Vec::new(), Vec::new()];
    let mut moved = 0.0;
    for tick in 0..900_u32 {
        if tick % 240 == 0 {
            let to = Trip::to(goal(tick * 5 + 40), 5.0);
            app.world_mut().entity_mut(prey).insert(to);
        }
        let start = Instant::now();
        app.run_ticks(1).unwrap();
        let whole = start.elapsed().as_secs_f64() * 1000.0;
        let own = app.world().resource::<Clock>().1;
        if tick < 60 {
            ticks[0].push(own);
        } else {
            ticks[1].push(own);
            ticks[2].push(whole);
        }
        if tick == 300 {
            let world = app.world();
            let speeds = all
                .iter()
                .filter_map(|e| world.get::<ae_gem_physics::Footing>(*e));
            moved = speeds.map(|f| f.speed().length()).sum::<f32>() / count as f32;
        }
    }
    for times in &mut ticks {
        times.sort_by(f64::total_cmp);
    }
    let at = |i: usize, share: usize| ticks[i][ticks[i].len() * share / 100];
    let world = app.world();
    let lost = all.iter().filter_map(|e| world.get::<Way>(*e));
    let lost = lost.filter(|w| matches!(w.going(), Going::NoWay | Going::Looking));
    let paths = world.resource::<Paths>();
    println!(
        "{count} {}: finding ways {:.2} ms, 99 % below {:.2}, with physics {:.2} and {:.2}; \
         in the first second at most {:.1}; {:.1} m/s after 5 s; {} lost; {} tiles, {} goals",
        if is_hunt {
            "after one"
        } else {
            "each to its own place"
        },
        at(1, 50),
        at(1, 99),
        at(2, 50),
        at(2, 99),
        ticks[0][ticks[0].len() - 1],
        moved,
        lost.count(),
        paths.tiles(),
        paths.goals(),
    );
}

fn main() {
    for count in [1000, 5000, 10_000] {
        run(count, true);
        run(count, false);
    }
}
