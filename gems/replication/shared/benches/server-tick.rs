//! What a full server costs per tick, and what its clients get.
//!
//! ```sh
//! cargo bench -p ae-gem-replication
//! SCENE=shooter cargo bench -p ae-gem-replication
//! ```
//!
//! 10,000 entities walk around, 500 clients look at them from different places, and each has
//! about 1,000 of them within 512 m. That is the busy area of the targets. The network is
//! pretended, with 50 ms each way and 2% loss, so what QUIC costs is not in these numbers.

use std::time::{Duration, Instant};

use ae_gem_net::{Conditions, PlayerId, Rehearsal, Traffic};
use ae_gem_replication::*;
use astra_engine::ecs::tasks::{ComputeTaskPool, TaskPoolBuilder};
use astra_engine::prelude::*;
use astra_engine::world::Position;
use serde::{Deserialize, Serialize};

struct Setup {
    entities: usize,
    clients: usize,
    radius: f32,
    /// The size of the square in which everything happens.
    side: f32,
    preset: Preset,
}

/// 1,000 entities are in every circle of that radius.
static BUSY: Setup = Setup {
    entities: 10_000,
    clients: 500,
    radius: 512.0,
    side: 2_870.0,
    preset: Preset::mmorpg(),
};

/// A match, late enough that everyone is close: 100 players and 200 other things that move.
static SHOOTER: Setup = Setup {
    entities: 300,
    clients: 100,
    radius: 1_000.0,
    side: 2_000.0,
    preset: Preset::shooter(),
};

fn setup() -> &'static Setup {
    match std::env::var("SCENE").as_deref() {
        Err(_) => &BUSY,
        Ok("shooter") => &SHOOTER,
        Ok(other) => panic!("there is no scene `{other}`"),
    }
}

const SPEED: f32 = 5.0;
/// Threads, unless `THREADS` says another number.
const THREADS: usize = 8;
const TICKS: usize = 600;

#[derive(Component, Serialize, Deserialize)]
struct Health(u32);

#[derive(Component)]
struct Walk(Vec3);

struct Side(f32);

impl Default for Side {
    fn default() -> Self {
        Self(setup().side)
    }
}

fn app() -> App {
    let mut app = App::new();
    app.add_gem(WorldGem).add_gem(ReplicationGem);
    app.preset(setup().preset);
    app.replicate::<Health>("bench/health", 1);
    app
}

/// A number from 0 to 1.
fn roll(state: &mut u64) -> f32 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1);
    (*state >> 40) as f32 / (1_u32 << 24) as f32
}

fn walk(
    side: Local<Side>,
    time: Res<TickTime>,
    mut all: Query<(&Sector, &mut Transform, &mut Walk, &mut Health)>,
) {
    for (i, (sector, mut transform, mut walk, mut health)) in all.iter_mut().enumerate() {
        let at = Position::new(*sector, transform.translation) - middle();
        for axis in [0, 2] {
            if at[axis].abs() > side.0 / 2.0 {
                walk.0[axis] = walk.0[axis].abs() * -at[axis].signum();
            }
        }
        transform.translation += walk.0 * time.delta.as_secs_f32();
        // Each is hit every five seconds.
        if (time.tick as usize + i).is_multiple_of(100) {
            health.0 = health.0.wrapping_sub(7) % 1_000;
        }
    }
}

fn middle() -> Position {
    Position::new(Sector::new(90, -40), Vec3::ZERO)
}

fn main() {
    let setup = setup();
    let threads = std::env::var("THREADS").map_or(THREADS, |n| n.parse().expect("a number"));
    ComputeTaskPool::get_or_init(|| TaskPoolBuilder::new().num_threads(threads).build());
    let (mut network, link) = Rehearsal::new(Conditions {
        delay: 1,
        jitter: 0,
        loss: 0.02,
    });
    let mut server = app();
    server
        .insert_resource(link)
        .add_systems(FixedUpdate, walk.after(ReplicationSet::Receive));
    let mut dice = 7;
    let mut anywhere = |side: f32| {
        let (x, z) = (roll(&mut dice) - 0.5, roll(&mut dice) - 0.5);
        Vec3::new(x * side, 0.0, z * side)
    };
    for i in 0..setup.entities {
        let place = middle() + anywhere(setup.side);
        let way = anywhere(1.0).normalize_or(Vec3::X);
        let mut transform = Transform::at(place.local);
        transform.rotation = Quat::from_rotation_y(way.x.atan2(way.z));
        let entity = (
            Replicated,
            place.sector,
            transform,
            Walk(way * SPEED),
            Health(i as u32),
        );
        server.world_mut().spawn(entity);
    }
    let mut clients: Vec<App> = (0..setup.clients as u64)
        .map(|i| {
            let mut client = app();
            client.insert_resource(network.connect(PlayerId(i)));
            // As they arrive, so that their age can be seen.
            client.insert_resource(ClientSettings { smooth: false });
            client
        })
        .collect();
    server.run_ticks(1).unwrap();
    let world = server.world_mut();
    let players: Vec<Entity> = world
        .query_filtered::<Entity, With<Player>>()
        .iter(world)
        .collect();
    assert_eq!(players.len(), setup.clients);
    for player in players {
        // Not at the edge, where less is going on.
        let position = middle() + anywhere(setup.side - 2.0 * setup.radius);
        let viewpoint = Viewpoint {
            position,
            radius: setup.radius,
        };
        world.entity_mut(player).insert(viewpoint);
    }

    let mut step = |server: &mut App, clients: &mut [App]| {
        let start = Instant::now();
        server.run_ticks(1).unwrap();
        let took = start.elapsed();
        network.step();
        std::thread::scope(|scope| {
            for clients in clients.chunks_mut(setup.clients.div_ceil(THREADS)) {
                scope.spawn(|| {
                    clients.iter_mut().for_each(|c| {
                        c.run_ticks(1).unwrap();
                    })
                });
            }
        });
        (took, network.traffic_to_clients())
    };
    let (_, before) = step(&mut server, &mut clients);
    let mut joining = Vec::new();
    let mut seen_by_first = Vec::new();
    for _ in 0..200 {
        joining.push(step(&mut server, &mut clients).0);
        let world = clients[0].world_mut();
        seen_by_first.push(world.query::<&Replicated>().iter(world).count());
    }
    let joined = step(&mut server, &mut clients).1;
    let mut steady = Vec::new();
    let mut last = joined;
    for _ in 0..TICKS {
        let (took, traffic) = step(&mut server, &mut clients);
        steady.push(took);
        last = traffic;
    }

    let delta = server.world().resource::<TickTime>().delta;
    let (entities, players) = (setup.entities, setup.clients);
    println!("{entities} moving entities, {players} clients, {threads} threads");
    report("while all join", &mut joining);
    report("after that", &mut steady);
    let rate = |from: Traffic, to: Traffic, ticks: usize| {
        // 60 bytes are what IP, UDP and QUIC add.
        let bytes = to.bytes - from.bytes + 60 * (to.count - from.count);
        bytes as f32 / setup.clients as f32 / (ticks as f32 * delta.as_secs_f32()) / 1024.0
    };
    println!("sent to a client:  {:.1} KB/s", rate(joined, last, TICKS));
    println!("  while joining:   {:.1} KB/s", rate(before, joined, 201));
    let all = *seen_by_first.last().unwrap();
    let ticks = seen_by_first.iter().position(|seen| *seen * 20 >= all * 19);
    let seconds = ticks.unwrap() as f32 * delta.as_secs_f32();
    println!("the first client sees {all}, and 95% of them after {seconds:.1} s");
    ages(&mut server, &mut clients);
}

fn report(what: &str, times: &mut [Duration]) {
    times.sort_unstable();
    let ms = |part: f32| {
        let i = (times.len() as f32 * part) as usize;
        times[i.min(times.len() - 1)].as_secs_f32() * 1_000.0
    };
    let (median, most, longest) = (ms(0.5), ms(0.99), ms(1.0));
    println!("{what:<18} median {median:.2} ms, 99% {most:.2} ms, longest {longest:.2} ms");
}

/// How old what clients see is: how far from its real place, by the speed.
fn ages(server: &mut App, clients: &mut [App]) {
    fn places(world: &mut World) -> Vec<(NetId, Position)> {
        let mut all = world.query::<(&NetId, &Sector, &Transform)>();
        let all = all.iter(world);
        all.map(|(id, sector, t)| (*id, Position::new(*sector, t.translation)))
            .collect()
    }
    let real: std::collections::HashMap<_, _> = places(server.world_mut()).into_iter().collect();
    let world = server.world_mut();
    let mut eyes = world.query::<(&Player, &Viewpoint)>();
    let eyes: std::collections::HashMap<_, _> =
        eyes.iter(world).map(|(p, v)| (p.id, v.position)).collect();
    let mut bands = [0.125, 0.25, 0.5, 1.0]
        .map(|part| part * setup().radius)
        .map(|end| (end, Vec::new()));
    for (i, client) in clients.iter_mut().enumerate() {
        for (id, place) in places(client.world_mut()) {
            let Some(&real) = real.get(&id) else { continue };
            let distance = (real - eyes[&PlayerId(i as u64)]).length();
            if let Some((_, ages)) = bands.iter_mut().find(|(end, _)| distance < *end) {
                ages.push((real - place).length() / SPEED);
            }
        }
    }
    println!("age of what clients see, with one tick of delay");
    for (end, mut ages) in bands {
        ages.sort_unstable_by(f32::total_cmp);
        let at = |part: f32| ages[(ages.len() as f32 * part) as usize] * 1_000.0;
        let count = ages.len() / setup().clients;
        let (median, most) = (at(0.5), at(0.95));
        println!("  up to {end:>4} m: median {median:>5.0} ms, 95% {most:>5.0} ms ({count} each)");
    }
}
