//! What does a player notice who goes from one world to another?
//!
//! ```sh
//! cargo bench -p ae-gem-replication --bench border
//! ```
//!
//! Both worlds have the same number of moving entities around the player. It says for how many
//! ticks the client shows nothing at all, when it shows most of them again, and how much was
//! sent for that. The network has 50 ms each way and 2% loss.

use std::time::Duration;

use ae_gem_net::*;
use ae_gem_replication::*;
use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

const HZ: u32 = 20;
const MOVES: usize = 20;

#[derive(Serialize, Deserialize)]
struct Cross;

/// On a client, an entity of the world that it is about to leave.
#[derive(Component)]
struct Old;

fn app() -> App {
    let mut app = App::new();
    app.preset(Preset::mmorpg());
    app.add_gem(WorldGem).add_gem(ReplicationGem);
    app.command::<Cross>("bench/cross", 1, 10);
    app
}

fn world(entities: u32) -> App {
    let mut app = app();
    for i in 0..entities {
        // A sunflower: the same density everywhere, up to 250 m.
        let far = 250.0 * ((i as f32 + 0.5) / entities as f32).sqrt();
        let turn = i as f32 * 2.399_963;
        let at = Vec3::new(turn.cos() * far, 0.0, turn.sin() * far);
        app.world_mut().spawn((Replicated, Transform::at(at)));
    }
    let wander = |time: Res<TickTime>, mut all: Query<&mut Transform>| {
        let way = if time.tick % 80 < 40 { 0.2 } else { -0.2 };
        all.iter_mut().for_each(|mut at| at.translation.x += way);
    };
    let welcome = |new: Query<Entity, Added<Player>>, mut commands: Commands| {
        for player in &new {
            commands.entity(player).insert(Viewpoint {
                position: Position::default(),
                radius: 500.0,
            });
        }
    };
    let cross =
        |mut orders: MessageReader<FromPlayer<Cross>>, link: Res<ServerLink>, me: Res<WorldId>| {
            for order in orders.read() {
                let worlds = link.worlds();
                if let Some(other) = worlds.iter().find(|world| world.id != *me) {
                    link.travel(order.client, other.id);
                }
            }
        };
    app.add_systems(
        FixedUpdate,
        (wander, welcome, cross).after(ReplicationSet::Receive),
    );
    app
}

fn median(all: &mut [f32]) -> f32 {
    all.sort_unstable_by(f32::total_cmp);
    all[all.len() / 2]
}

fn measure(entities: u32) {
    let (mut network, link) = Rehearsal::new(Conditions {
        delay: HZ / 20,
        jitter: 0,
        loss: 0.02,
    });
    let mut worlds = Worlds::new(link);
    worlds.kind("land", 9, move || world(entities));
    worlds.open("land").unwrap();
    worlds.open("land").unwrap();
    let mut client = app();
    client.insert_resource(network.connect(PlayerId(1)));
    let step = Duration::from_secs(1) / HZ;
    let mut go = |network: &mut Rehearsal, client: &mut App| {
        network.step();
        worlds.step(step);
        client.run_ticks(1).unwrap();
        let world = client.world_mut();
        let old = world.query::<&Old>().iter(world).count();
        (world.query::<&NetId>().iter(world).count(), old == 0)
    };
    for _ in 0..HZ * 10 {
        go(&mut network, &mut client);
    }
    let [mut order, mut empty, mut half, mut most, mut bytes] = [const { Vec::new() }; 5];
    for _ in 0..MOVES {
        let before = network.traffic_to_clients().bytes;
        let world = client.world_mut();
        let known: Vec<_> = world
            .query_filtered::<Entity, With<NetId>>()
            .iter(world)
            .collect();
        for entity in known {
            world.entity_mut(entity).insert(Old);
        }
        world.resource_mut::<ToServer>().send(&Cross);
        let mut counts = Vec::new();
        for _ in 0..HZ * 5 {
            counts.push(go(&mut network, &mut client));
        }
        let spent = network.traffic_to_clients().bytes - before;
        // The moment at which the old world is forgotten.
        let start = counts.iter().position(|&(_, is_new)| is_new);
        let start = start.expect("it changes worlds");
        let until = |part: f32| {
            let enough = (entities as f32 * part) as usize;
            let after = counts[start..]
                .iter()
                .position(|&(n, _)| n >= enough.max(1));
            after.map_or(f32::NAN, |ticks| ticks as f32 * 1e3 / HZ as f32)
        };
        order.push(start as f32 * 1e3 / HZ as f32);
        empty.push(until(0.0));
        half.push(until(0.5));
        most.push(until(0.95));
        bytes.push(spent as f32 / 1024.0);
    }
    println!(
        "{entities:>5} entities: leaves {:>4.0} ms after the order, then nothing for {:>4.0} ms, half \
         after {:>4.0} ms, 95% after {:>4.0} ms; {:>4.0} KB in 5 s",
        median(&mut order),
        median(&mut empty),
        median(&mut half),
        median(&mut most),
        median(&mut bytes),
    );
}

fn main() {
    for entities in [50, 200, 1_000, 3_000] {
        measure(entities);
    }
}
