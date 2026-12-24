//! What a director costs with thousands of enemies who see the players, and how long it takes to
//! find a hidden place.

use std::time::Instant;

use ae_gem_ai::{AiGem, Director, Directs, Senses, Side, Stress};
use ae_gem_navigation::NavigationGem;
use ae_gem_physics::{Character, Collider, PhysicsGem, Shape};
use astra_engine::prelude::*;
use astra_engine::scene::SceneFileGem;

script! {
    /// Lets the app have scripts.
    struct Nothing {}
}
impl Script for Nothing {}

/// The whole tick in milliseconds, and the time for a hidden place up to 20 and 40 m away.
fn measure(count: usize, has_director: bool) -> (f64, [f64; 2]) {
    let mut app = App::new();
    app.add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_gem(AiGem)
        .add_gem(SceneFileGem::default())
        .add_script::<Nothing>();
    app.set_tick_rate(TickRate::new(60).unwrap());
    app.run_ticks(0).unwrap();
    let mut put = |size: Vec3, place: Vec3| {
        let form = Collider::new(Shape::Box(size));
        app.world_mut().spawn((form, Transform::at(place)));
    };
    put(Vec3::new(400.0, 1.0, 400.0), Vec3::Y * -0.5);
    for i in 0..400_u16 {
        let [x, z] = [i % 20, i / 20].map(|v| (f32::from(v) - 9.5) * 12.0);
        put(Vec3::new(4.0, 3.0, 4.0), Vec3::new(x, 1.5, z));
    }
    for i in 0..4_u16 {
        let place = Transform::at(Vec3::new(f32::from(i) * 2.0 - 3.0, 0.92, 0.0));
        let player = (Character::default(), Side::new("Players"), place);
        let player = app.world_mut().spawn(player).id();
        if has_director {
            app.world_mut().entity_mut(player).insert(Stress::default());
        }
    }
    let director = app.world_mut().spawn(Transform::default()).id();
    if has_director {
        let director = &mut app.world_mut().entity_mut(director);
        director.insert(Director::new("Monsters"));
    }
    let side = (count as f32).sqrt().ceil() as usize;
    for i in 0..count {
        let [x, z] = [i % side, i / side].map(|v| (v as f32 / side as f32 - 0.5) * 100.0);
        let senses = Senses {
            sight: 60.0,
            angle: 360.0,
            ..Senses::default()
        };
        let place = Transform::at(Vec3::new(x, 0.92, z));
        app.world_mut()
            .spawn((Side::new("Monsters"), senses, place));
    }
    let mut times = Vec::new();
    for tick in 0..420_u32 {
        let start = Instant::now();
        app.run_ticks(1).unwrap();
        if tick >= 120 {
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
    }
    let middle = |mut all: Vec<f64>| {
        all.sort_by(f64::total_cmp);
        all[all.len() / 2]
    };
    let hidden = [20.0, 40.0].map(|far| {
        if !has_director {
            return 0.0;
        }
        let find = |app: &mut App| Me::of(app.world_mut(), director).hidden_place(10.0, far);
        // The ground is measured piece by piece, as in a game that asks now and then.
        for _ in 0..60 {
            _ = find(&mut app);
            app.run_ticks(1).unwrap();
        }
        let mut found = 0;
        let all: Vec<f64> = (0..100)
            .map(|_| {
                let start = Instant::now();
                let place = find(&mut app);
                found += u32::from(place.is_some());
                start.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        println!("{found} of 100 searches up to {far} m find a place");
        middle(all)
    });
    (middle(times), hidden)
}

fn main() {
    for count in [1000, 10_000] {
        let (without, _) = measure(count, false);
        let (with, [near, far]) = measure(count, true);
        println!(
            "{count} enemies: a tick takes {without:.2} ms without a director and {with:.2} with \
             one; a hidden place within 20 m {near:.2} ms, within 40 m {far:.2}"
        );
    }
}
