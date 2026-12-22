//! One large world, or the same map in four regions?
//!
//! ```sh
//! cargo bench -p ae-gem-replication --bench regions
//! ```
//!
//! 10,000 entities walk on 4 km by 4 km and 500 clients look 256 m far. Either they are
//! spread evenly, or half of all are within 400 m of the corner where all regions meet. All
//! regions run in turn on one thread here, so their sum is what they cost, and the largest is
//! how long a server with enough cores needs.

use std::time::Duration;

use ae_gem_net::{Conditions, PlayerId, Rehearsal, WorldId, Worlds};
use ae_gem_replication::*;
use astra_engine::app::TickStats;
use astra_engine::ecs::tasks::{ComputeTaskPool, TaskPoolBuilder};
use astra_engine::prelude::*;
use astra_engine::world::Position;

const ENTITIES: usize = 10_000;
const CLIENTS: u64 = 500;
const SIDE: f32 = 4_000.0;
const SIGHT: f32 = 256.0;
const TICKS: usize = 200;

#[derive(Component)]
struct Walk(Vec3);

fn roll(state: &mut u64) -> f32 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1);
    (*state >> 40) as f32 / (1_u32 << 24) as f32
}

/// Places for number `i`. Every second one can be in the crowd.
fn place(i: usize, is_crowded: bool) -> Position {
    let mut dice = i as u64 * 7_919 + 13;
    roll(&mut dice);
    let side = if is_crowded && i.is_multiple_of(2) {
        800.0
    } else {
        SIDE
    };
    let (x, z) = (roll(&mut dice) - 0.5, roll(&mut dice) - 0.5);
    Position::default() + Vec3::new(x * side, 0.0, z * side)
}

/// To and fro, so that the crowd stays.
fn walk(time: Res<TickTime>, mut all: Query<(&mut Transform, &Walk)>) {
    let side = if (time.tick / 100).is_multiple_of(2) {
        1.0
    } else {
        -1.0
    };
    for (mut transform, walk) in &mut all {
        transform.translation += walk.0 * side * time.delta.as_secs_f32();
    }
}

fn app() -> App {
    let mut app = App::new();
    app.add_gem(WorldGem).add_gem(ReplicationGem);
    app.preset(Preset::mmorpg());
    app
}

fn run(is_crowded: bool, areas: &[Area]) {
    let (mut network, link) = Rehearsal::new(Conditions {
        delay: 1,
        jitter: 0,
        loss: 0.02,
    });
    let mut worlds = Worlds::new(link);
    let map = Map::new(SIGHT);
    let is_map = areas.len() > 1;
    // As a game does it when a player comes back: into the region where the character is.
    let homes: Vec<usize> = (0..CLIENTS as usize)
        .map(|i| {
            let at = place(i, is_crowded);
            areas.iter().position(|area| area.contains(at)).unwrap()
        })
        .collect();
    let for_entry = homes.clone();
    worlds.entry(move |player, open| Some(open[for_entry[player.0 as usize]].id));
    const KINDS: [&str; 4] = ["0", "1", "2", "3"];
    let mut ids: Vec<WorldId> = Vec::new();
    for (&area, kind) in areas.iter().zip(KINDS) {
        let map = map.clone();
        worlds.kind(kind, 1_000, move || {
            let mut app = app();
            app.add_systems(
                FixedUpdate,
                (
                    walk,
                    move |new: Query<(Entity, &Player), Added<Player>>, mut commands: Commands| {
                        for (entity, player) in &new {
                            commands.entity(entity).insert(Viewpoint {
                                position: place(player.id.0 as usize, is_crowded),
                                radius: SIGHT,
                            });
                        }
                    },
                )
                    .after(ReplicationSet::Receive),
            );
            if is_map {
                app.insert_resource(Region::new(&map, area));
            }
            for i in 0..ENTITIES {
                let at = place(i, is_crowded);
                if area.contains(at) {
                    let turn = i as f32;
                    let way = Vec3::new(turn.cos(), 0.0, turn.sin()) * 5.0;
                    app.world_mut().spawn((
                        Replicated,
                        at.sector,
                        Transform::at(at.local),
                        Walk(way),
                    ));
                }
            }
            app
        });
        ids.push(worlds.open(kind).unwrap());
    }
    let mut clients: Vec<App> = (0..CLIENTS)
        .map(|i| {
            let mut client = app();
            client.insert_resource(network.connect(PlayerId(i)));
            client.insert_resource(ClientSettings { smooth: false });
            client
        })
        .collect();
    let (mut sums, mut largest) = (Vec::new(), Vec::new());
    for tick in 0..TICKS + 60 {
        network.step();
        worlds.step(Duration::from_millis(50));
        let times: Vec<f32> = ids
            .iter()
            .map(|&id| {
                let world = worlds.app(id).unwrap().world();
                world.resource::<TickStats>().last.as_secs_f32() * 1_000.0
            })
            .collect();
        if tick >= 60 {
            sums.push(times.iter().sum::<f32>());
            largest.push(times.iter().copied().fold(0.0, f32::max));
        }
        std::thread::scope(|scope| {
            for clients in clients.chunks_mut(CLIENTS as usize / 8 + 1) {
                scope.spawn(|| {
                    clients
                        .iter_mut()
                        .for_each(|client| assert!(client.run_ticks(1).unwrap().is_none()));
                });
            }
        });
    }
    let at = |all: &mut Vec<f32>, part: usize| {
        all.sort_unstable_by(f32::total_cmp);
        all[(all.len() - 1) * part / 100]
    };
    println!(
        "{:<8} {} region(s): all together {:5.2} ms, 99% {:5.2}; the largest {:5.2} ms, 99% {:5.2}",
        if is_crowded { "crowded" } else { "even" },
        areas.len(),
        at(&mut sums, 50),
        at(&mut sums, 99),
        at(&mut largest, 50),
        at(&mut largest, 99),
    );
}

fn main() {
    // As for a world among many others: it has one thread.
    ComputeTaskPool::get_or_init(|| TaskPoolBuilder::new().num_threads(1).build());
    let middle = Position::default();
    let (west, east) = Area::EVERYWHERE.cut_x(middle);
    let ((a, b), (c, d)) = (west.cut_z(middle), east.cut_z(middle));
    for is_crowded in [false, true] {
        run(is_crowded, &[Area::EVERYWHERE]);
        run(is_crowded, &[a, b, c, d]);
    }
}
