//! Worlds that see each other through a bad network.

use std::collections::BTreeMap;

use ae_gem_net::{ClientLink, Conditions, PlayerId, Rehearsal, ServerLink};
use ae_gem_replication::*;
use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Health(u32);

#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Name(String);

#[derive(Component)]
struct Secret;

struct Game {
    network: Rehearsal,
    server: App,
    clients: Vec<App>,
}

fn app() -> App {
    let mut app = App::new();
    app.add_gem(WorldGem).add_gem(ReplicationGem);
    app.replicate::<Name>("test/name", 1);
    app.replicate::<Health>("test/health", 1);
    app
}

impl Game {
    fn new(conditions: Conditions, clients: u64) -> Self {
        let (network, link) = Rehearsal::new(conditions);
        let mut server = app();
        server.insert_resource(link);
        let mut game = Self {
            network,
            server,
            clients: Vec::new(),
        };
        (0..clients).for_each(|_| game.join());
        game
    }

    fn join(&mut self) {
        let mut client = app();
        let player = PlayerId(self.clients.len() as u64);
        client.insert_resource(self.network.connect(player));
        self.clients.push(client);
    }

    fn step(&mut self) {
        self.server.run_ticks(1).unwrap();
        self.network.step();
        for client in &mut self.clients {
            client.run_ticks(1).unwrap();
        }
    }

    fn world(&mut self) -> &mut World {
        self.server.world_mut()
    }

    /// Fails unless every client has what the server has.
    fn assert_same(&mut self) {
        let expected = view(self.server.world_mut());
        for (i, client) in self.clients.iter_mut().enumerate() {
            let seen = view(client.world_mut());
            assert_eq!(seen.len(), expected.len(), "client {i}");
            for (id, (health, name, place)) in &expected {
                let (seen_health, seen_name, seen_place) = &seen[id];
                assert_eq!(
                    (seen_health, seen_name),
                    (health, name),
                    "client {i}, {id:?}"
                );
                assert_eq!(seen_place.is_some(), place.is_some());
                if let (Some(seen), Some(place)) = (seen_place, place) {
                    let away = (*seen - *place).length();
                    assert!(away < 0.02, "client {i}, {id:?}: {away} m");
                }
            }
        }
    }
}

type Seen = (Option<Health>, Option<Name>, Option<Position>);

fn view(world: &mut World) -> BTreeMap<NetId, Seen> {
    type Parts<'a> = (
        &'a NetId,
        Option<&'a Health>,
        Option<&'a Name>,
        Option<(&'a Sector, &'a Transform)>,
    );
    let mut all = world.query_filtered::<Parts, With<Replicated>>();
    let all = all.iter(world).map(|(id, health, name, place)| {
        let place = place.map(|(sector, transform)| Position {
            sector: *sector,
            local: transform.translation,
        });
        (*id, (health.cloned(), name.cloned(), place))
    });
    all.collect()
}

const BAD: Conditions = Conditions {
    delay: 2,
    jitter: 2,
    loss: 0.2,
};

/// Numbers without a pattern below a limit.
fn dice() -> impl FnMut(usize) -> usize {
    let mut state = 99_u32;
    move |below| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as usize % below
    }
}

#[test]
fn clients_end_up_with_what_the_server_has() {
    let mut game = Game::new(BAD, 3);
    let mut dice = dice();
    let mut all: Vec<Entity> = Vec::new();
    for step in 0..400 {
        for _ in 0..20 {
            let what = dice(100);
            let world = game.world();
            if all.len() < 40 || what < 4 {
                let place = Transform::at(Vec3::new(dice(900) as f32 - 450.0, 5.0, 0.0));
                let sector = Sector::new(976_563, dice(3) as i32);
                let entity = world.spawn((Replicated, place, sector));
                all.push(entity.id());
                continue;
            }
            let i = dice(all.len());
            let mut entity = world.entity_mut(all[i]);
            match what {
                4..=5 => {
                    entity.despawn();
                    all.swap_remove(i);
                }
                6..=20 => {
                    entity.insert(Health(dice(1_000) as u32));
                }
                21..=25 => {
                    entity.remove::<Health>();
                }
                26..=35 => {
                    entity.insert(Name("x".repeat(dice(60))));
                }
                // Far too large for a datagram.
                36 => {
                    entity.insert(Name("y".repeat(5_000)));
                }
                _ => {
                    // Often over the edge of the sector.
                    let mut transform = entity.get_mut::<Transform>().unwrap();
                    transform.translation += Vec3::new(37.7, 0.1, -61.3);
                }
            }
        }
        if step == 200 {
            // In the middle of it all.
            game.join();
        }
        game.step();
    }
    assert!(all.len() > 40);
    (0..80).for_each(|_| game.step());
    game.assert_same();
}

#[test]
fn a_large_value_is_not_lost_when_a_newer_datagram_overtakes_it() {
    let mut game = Game::new(Conditions::default(), 1);
    let entity = game.world().spawn((Replicated, Health(1))).id();
    (0..5).for_each(|_| game.step());
    // The message is on its way for longer than the datagrams after it.
    game.network.set_conditions(Conditions {
        delay: 10,
        ..Conditions::default()
    });
    game.world()
        .entity_mut(entity)
        .insert(Name("y".repeat(5_000)));
    game.step();
    game.network.set_conditions(Conditions::default());
    game.world().entity_mut(entity).insert(Health(2));
    (0..3).for_each(|_| game.step());
    let client = game.clients[0].world_mut();
    let seen = view(client).into_values().next().unwrap();
    assert_eq!(
        (seen.0, seen.1),
        (Some(Health(2)), None),
        "the message is not there yet"
    );
    (0..15).for_each(|_| game.step());
    game.assert_same();
}

#[test]
fn only_what_is_marked_is_seen() {
    let mut game = Game::new(Conditions::default(), 1);
    let shown = game.world().spawn((Replicated, Health(3), Secret)).id();
    game.world().spawn((Health(4), Transform::IDENTITY));
    (0..5).for_each(|_| game.step());
    game.assert_same();
    let client = game.clients[0].world_mut();
    assert_eq!(client.query::<&Health>().iter(client).count(), 1);
    assert_eq!(client.query::<&Secret>().iter(client).count(), 0);

    // It disappears for clients when it is no longer marked, and can come back.
    game.world()
        .entity_mut(shown)
        .remove::<(Replicated, NetId)>();
    (0..5).for_each(|_| game.step());
    let client = game.clients[0].world_mut();
    assert_eq!(client.query::<&Health>().iter(client).count(), 0);
    game.world().entity_mut(shown).insert(Replicated);
    (0..5).for_each(|_| game.step());
    game.assert_same();
    assert_eq!(view(game.clients[0].world_mut()).len(), 1);
}

#[test]
fn what_does_not_change_is_not_sent_again() {
    let mut game = Game::new(Conditions::default(), 1);
    for i in 0..100 {
        let place = Transform::at(Vec3::X * i as f32);
        game.world().spawn((Replicated, place, Health(i)));
    }
    (0..20).for_each(|_| game.step());
    game.assert_same();
    // Marked as changed, but the same.
    let world = game.world();
    let mut all = world.query::<&mut Health>();
    all.iter_mut(world)
        .for_each(|mut health| health.set_changed());
    game.server.run_ticks(1).unwrap();
    game.network.step();
    let client = game.clients[0].world_mut();
    let mut size = 0;
    while let Some(event) = client.resource_mut::<ClientLink>().receive() {
        if let ae_gem_net::ClientEvent::Datagram(bytes) = event {
            size += bytes.len();
        }
    }
    assert_eq!(size, 8, "only the number and the tick");
}

#[test]
fn both_sides_have_to_name_the_same_components() {
    let mut other_order = App::new();
    other_order.replicate::<Health>("test/health", 1);
    other_order.replicate::<Name>("test/name", 1);
    other_order.add_gem(WorldGem).add_gem(ReplicationGem);
    other_order.build().unwrap();
    let mut built = app();
    built.build().unwrap();
    assert_eq!(built.protocol(1), other_order.protocol(1));
    let mut newer = App::new();
    newer.add_gem(WorldGem).add_gem(ReplicationGem);
    newer.replicate::<Name>("test/name", 2);
    newer.replicate::<Health>("test/health", 1);
    newer.build().unwrap();
    assert_ne!(built.protocol(1), newer.protocol(1));
}

#[test]
fn garbage_from_either_side_breaks_nothing() {
    let mut game = Game::new(Conditions::default(), 2);
    game.world()
        .spawn((Replicated, Health(1), Transform::IDENTITY));
    (0..5).for_each(|_| game.step());
    let first = game
        .world()
        .resource::<ServerLink>()
        .clients()
        .min()
        .unwrap();
    let mut dice = dice();
    for i in 0..3_000 {
        // Half of them begin like real ones, so that they get further.
        let mut noise: Vec<u8> = (0..dice(40)).map(|_| dice(256) as u8).collect();
        if i % 2 == 0 {
            noise.splice(0..0, [(i % 3) as u8, 255, 255, 0, 0, 1, dice(8) as u8]);
        }
        let link = game.world().resource::<ServerLink>();
        let _ = link.send(first, noise.clone().into());
        let _ = link.send_datagram(first, noise.clone().into());
        let link = game.clients[0].world_mut().resource::<ClientLink>();
        let _ = link.send_datagram(noise.into());
        game.step();
    }
    let world = game.world();
    let left = world.resource::<ServerLink>().clients().count();
    assert_eq!(
        left, 1,
        "the one that sends garbage is gone, the other stays"
    );
    game.clients.remove(0);
    game.world().spawn((Replicated, Health(2)));
    (0..5).for_each(|_| game.step());
    game.assert_same();
}

#[test]
fn nothing_is_left_of_the_last_connection() {
    let mut game = Game::new(Conditions::default(), 1);
    let gone = game.world().spawn((Replicated, Health(1))).id();
    game.world().spawn((Replicated, Health(2)));
    (0..5).for_each(|_| game.step());
    // The old link is dropped, and with it the connection.
    let link = game.network.connect(PlayerId(0));
    game.clients[0].insert_resource(link);
    game.world().despawn(gone);
    (0..5).for_each(|_| game.step());
    game.assert_same();
}
