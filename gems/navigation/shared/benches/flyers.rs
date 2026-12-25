//! What a tick costs with thousands who fly through a town with towers: all after one, or each
//! to a place of its own.

use std::time::Instant;

use ae_gem_navigation::{Destination, Flyer, Going, NavigationGem, Trip, Way};
use ae_gem_physics::{Collider, PhysicsGem, Shape};
use astra_engine::prelude::*;

fn town(app: &mut App) {
    let mut put = |size: Vec3, place: Vec3| {
        let form = Collider::new(Shape::Box(size));
        app.world_mut().spawn((form, Transform::at(place)));
    };
    put(Vec3::new(400.0, 1.0, 400.0), Vec3::Y * -0.5);
    for i in 0..400_u16 {
        let high = 10.0 + f32::from(i * 7 % 5) * 8.0;
        let middle = Vec3::new(f32::from(i % 20) - 9.5, 0.0, f32::from(i / 20) - 9.5) * 16.0;
        put(Vec3::new(10.0, high, 10.0), middle + Vec3::Y * high * 0.5);
    }
}

fn run(count: usize, is_hunt: bool) {
    let mut app = App::new();
    app.add_gem(PhysicsGem).add_gem(NavigationGem);
    app.set_tick_rate(TickRate::new(60).unwrap());
    town(&mut app);
    let prey = app
        .world_mut()
        .spawn(Transform::at(Vec3::new(0.0, 3.0, 0.0)))
        .id();
    app.run_ticks(2).unwrap();
    // In the streets, from the ground up to over the roofs.
    let place = |i: usize| {
        let (street, along) = ((i % 20) as f32 - 10.0, (i / 20 % 100) as f32 * 3.0 - 150.0);
        Vec3::new(street * 16.0, 2.0 + (i / 2000) as f32 * 3.0, along)
    };
    let mut all = Vec::new();
    for i in 0..count {
        let to = if is_hunt {
            Destination::Entity(prey)
        } else {
            Destination::Place(Position::default() + place((i * 7919 + 13) % count))
        };
        let trip = Trip {
            to,
            ..Trip::to(Position::default(), 7.0)
        };
        let one = (Flyer::default(), trip, Transform::at(place(i)));
        all.push(app.world_mut().spawn(one).id());
    }
    let mut times = Vec::new();
    let mut half = None;
    for tick in 0..60 * 60 {
        if is_hunt {
            // Along a street.
            let at = Vec3::new(0.0, 3.0, tick as f32 * 0.04 - 72.0);
            app.world_mut()
                .get_mut::<Transform>(prey)
                .unwrap()
                .translation = at;
        }
        let start = Instant::now();
        app.run_ticks(1).unwrap();
        times.push(start.elapsed().as_secs_f64() * 1000.0);
        let is_on_way = |e: &&Entity| {
            let going = app.world().get::<Way>(**e).unwrap().going();
            matches!(going, Going::Walking | Going::There)
        };
        if half.is_none() && all.iter().filter(is_on_way).count() * 10 > count * 9 {
            half = Some(tick);
        }
    }
    let there = |e: &&Entity| app.world().get::<Way>(**e).unwrap().going() == Going::There;
    let there = all.iter().filter(there).count();
    times.sort_by(f64::total_cmp);
    let what = if is_hunt {
        "after one"
    } else {
        "each elsewhere"
    };
    println!(
        "{count} {what}: whole tick {:.2} ms, 99 % below {:.2}; 9 of 10 know a way after {:.1} s; {there} are there after a minute",
        times[times.len() / 2],
        times[times.len() * 99 / 100],
        half.map_or(f32::INFINITY, |tick| tick as f32 / 60.0),
    );
}

fn main() {
    for count in [1_000, 5_000] {
        run(count, true);
        run(count, false);
    }
}
