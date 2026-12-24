//! What a tick costs with thousands who look around between houses: two armies that see each
//! other, and one player whom all hunt.

use std::time::Instant;

use ae_gem_ai::{AiGem, Memory, Noise, Noises, Sense, Senses, Side};
use ae_gem_navigation::NavigationGem;
use ae_gem_physics::{Collider, PhysicsGem, Shape};
use astra_engine::prelude::*;

/// How long the systems of this gem took.
#[derive(Resource)]
struct Clock(Instant, f64);

fn run(count: u32, are_armies: bool) {
    let mut app = App::new();
    app.add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_gem(AiGem);
    app.set_tick_rate(TickRate::new(60).unwrap());
    app.insert_resource(Clock(Instant::now(), 0.0));
    let begin = |mut clock: ResMut<Clock>| clock.0 = Instant::now();
    let end = |mut clock: ResMut<Clock>| clock.1 = clock.0.elapsed().as_secs_f64() * 1000.0;
    app.add_systems(FixedUpdate, (begin.before(Sense), end.after(Sense)));
    app.run_ticks(0).unwrap();
    for i in 0..400_u16 {
        let at = Vec3::new(f32::from(i % 20) - 9.5, 0.0, f32::from(i / 20) - 9.5) * 16.0;
        let form = Collider::new(Shape::Box(Vec3::new(8.0, 6.0, 8.0)));
        app.world_mut()
            .spawn((form, Transform::at(at + Vec3::Y * 3.0)));
    }
    let mut all = Vec::new();
    for i in 0..count {
        let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
        let far = 12.0 + (i as f32).sqrt() * 1.4;
        let mut at = Transform::at(Vec3::new(cos * far, 1.0, sin * far));
        at.rotation = Quat::from_rotation_y(i as f32);
        let side = if are_armies && i % 2 == 0 {
            "Blue"
        } else {
            "Red"
        };
        all.push((
            app.world_mut()
                .spawn((Side::new(side), Senses::default(), at))
                .id(),
            at,
        ));
    }
    app.world_mut()
        .spawn((Side::new("Player"), Transform::at(Vec3::Y)));
    let mut times = Vec::new();
    for tick in 0..600_u32 {
        // They turn, as everybody does who looks around.
        for (entity, at) in &mut all {
            at.rotation *= Quat::from_rotation_y(0.02);
            *app.world_mut().get_mut::<Transform>(*entity).unwrap() = *at;
        }
        for (who, at) in all.iter().skip(tick as usize % 50).step_by(500) {
            let place = Position::default() + at.translation;
            let noise = Noise {
                who: *who,
                place,
                reach: 25.0,
            };
            app.world_mut().resource_mut::<Noises>().0.push(noise);
        }
        app.run_ticks(1).unwrap();
        if tick >= 60 {
            times.push(app.world().resource::<Clock>().1);
        }
    }
    times.sort_by(f64::total_cmp);
    let known = all
        .iter()
        .map(|(e, _)| app.world().get::<Memory>(*e).unwrap().all().len());
    let known = known.sum::<usize>() as f32 / count as f32;
    let what = if are_armies {
        "in two armies"
    } else {
        "who hunt one"
    };
    println!(
        "{count} {what}: {:.2} ms, 99 % below {:.2}; each knows {known:.1} others",
        times[times.len() / 2],
        times[times.len() * 99 / 100],
    );
}

fn main() {
    for are_armies in [false, true] {
        for count in [1_000, 5_000, 10_000] {
            run(count, are_armies);
        }
    }
}
