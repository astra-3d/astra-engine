//! What a tick costs with 1,000 boxes that fall on each other, the same once they lie still,
//! rays, and thousands of monsters that all run to the player and push each other.

use std::hint::black_box;
use std::time::Instant;

use ae_gem_physics::{
    Body, Character, Collider, Joint, Link, Locks, Look, Physics, PhysicsGem, Shape, Simulate,
    Velocity, Walk,
};
use astra_engine::prelude::*;

/// Median and 99th percentile of some ticks, in milliseconds.
fn ticks(app: &mut App, count: usize) -> [f64; 2] {
    let mut times: Vec<f64> = (0..count)
        .map(|_| {
            let start = Instant::now();
            app.run_ticks(1).unwrap();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    [times[count / 2], times[count * 99 / 100]]
}

fn pile(side: u16, layers: u16) -> App {
    let mut app = App::new();
    app.add_gem(PhysicsGem);
    let floor = Shape::Box(Vec3::new(200.0, 1.0, 200.0));
    let floor = Collider::new(floor);
    let world = app.world_mut();
    world.spawn((floor, Transform::at(Vec3::Y * -0.5)));
    for i in 0..side * side * layers {
        let [x, y, z] = [i % side, i / (side * side), i / side % side].map(f32::from);
        // A little beside each other, so that they tumble.
        let place = Vec3::new(x * 1.2 + y * 0.1, y * 1.3 + 1.0, z * 1.2 + y * 0.07);
        let form = Collider::new(Shape::Box(Vec3::ONE));
        world.spawn((Body::default(), form, Transform::at(place)));
    }
    app
}

#[derive(Component)]
struct Monster;

/// Every monster runs to the middle, as fast as a person.
fn chase(mut all: Query<(&Sector, &Transform, &mut Velocity), With<Monster>>) {
    for (sector, transform, mut velocity) in &mut all {
        let place = Position {
            sector: *sector,
            local: transform.translation,
        };
        let way = (Position::default() - place)
            .with_y(0.0)
            .normalize_or_zero()
            * 4.0;
        velocity.linear = way.with_y(velocity.linear.y);
    }
}

/// The same for those that are characters.
fn stroll(mut all: Query<(&Sector, &Transform, &mut Walk)>) {
    for (sector, transform, mut walk) in &mut all {
        let place = Position {
            sector: *sector,
            local: transform.translation,
        };
        walk.velocity = (Position::default() - place)
            .with_y(0.0)
            .normalize_or_zero()
            * 4.0;
    }
}

fn crowd(count: u16, are_characters: bool) -> App {
    let mut app = App::new();
    app.add_gem(PhysicsGem);
    app.set_tick_rate(TickRate::new(60).unwrap());
    app.add_systems(FixedUpdate, (chase, stroll).before(Simulate));
    let world = app.world_mut();
    let floor = Collider::new(Shape::Box(Vec3::new(900.0, 1.0, 900.0)));
    world.spawn((floor, Transform::at(Vec3::Y * -0.5)));
    let body = Body {
        locks: Locks::UPRIGHT,
        ..Body::default()
    };
    let mut form = Collider::new(Shape::Capsule {
        radius: 0.4,
        height: 1.8,
    });
    form.friction = 0.0;
    for i in 0..count {
        // Spread evenly over a disc, like the seeds of a sunflower.
        let (sin, cos) = (f32::from(i) * 2.399_963).sin_cos();
        let far = 5.0 + f32::from(i).sqrt() * 0.7;
        let place = Transform::at(Vec3::new(cos * far, 0.9, sin * far));
        if are_characters {
            world.spawn((Character::default(), form.clone(), place));
        } else {
            world.spawn((Monster, body, form.clone(), place));
        }
    }
    app
}

/// Chains of ten links each that swing.
fn chains(count: u16) -> App {
    let mut app = App::new();
    app.add_gem(PhysicsGem);
    app.set_tick_rate(TickRate::new(60).unwrap());
    let world = app.world_mut();
    let form = Collider::new(Shape::Capsule {
        radius: 0.05,
        height: 0.5,
    });
    for i in 0..count {
        let mut above = None;
        for link in 0..10_u8 {
            let joint = Joint::new(above, Link::Ball).at(Vec3::Y * 0.25);
            let place = Transform {
                translation: Vec3::new(
                    f32::from(i % 32) * 2.0,
                    0.0,
                    f32::from(i / 32) * 7.0 + f32::from(link) * 0.5,
                ),
                rotation: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
                ..Transform::default()
            };
            let body = (Body::default(), form.clone(), joint, place);
            above = Some(world.spawn(body).id());
        }
    }
    app
}

fn main() {
    let mut app = pile(10, 10);
    app.run_ticks(10).unwrap();
    let [median, worst] = ticks(&mut app, 60);
    println!("1,000 boxes tumble: {median:.2} ms, 99 % below {worst:.2} ms");
    app.run_ticks(1200).unwrap();
    let awake = app.world().resource::<Physics>().awake();
    let [median, worst] = ticks(&mut app, 400);
    println!("a minute later, {awake} awake: {median:.4} ms, 99 % below {worst:.4} ms");

    let physics = app.world().resource::<Physics>();
    let start = Instant::now();
    for i in 0..10_000_u16 {
        let from = Vec3::new(f32::from(i % 100) * 0.12, 30.0, f32::from(i / 100) * 0.12);
        let from = Position::new(Sector::ORIGIN, from);
        black_box(physics.ray(from, Vec3::NEG_Y, 50.0, &Look::default()));
    }
    let each = start.elapsed().as_secs_f64() * 1e6 / 10_000.0;
    println!("a ray into the pile: {each:.2} µs");

    for count in [100, 500, 1000] {
        let mut app = chains(count);
        app.run_ticks(30).unwrap();
        let [median, worst] = ticks(&mut app, 200);
        let links = u32::from(count) * 10;
        println!("{links} links of chains: {median:.2} ms, 99 % below {worst:.2} ms");
    }

    for (are_characters, name) in [(false, "bodies"), (true, "characters")] {
        for count in [1000, 5000, 10_000] {
            let mut app = crowd(count, are_characters);
            app.run_ticks(180).unwrap();
            let [median, worst] = ticks(&mut app, 120);
            println!("{count} {name} in a crowd: {median:.2} ms, 99 % below {worst:.2} ms");
        }
    }
}
