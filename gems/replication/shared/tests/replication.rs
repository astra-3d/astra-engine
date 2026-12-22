//! Worlds that see each other through a bad network.

use std::collections::BTreeMap;

use ae_gem_net::{ClientLink, Conditions, PlayerId, Rehearsal, ServerLink};
use ae_gem_replication::*;
use astra_engine::prelude::*;
use astra_engine::world::Position;
use serde::{Deserialize, Serialize};

#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Health(u32);

#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Name(String);

#[derive(Component)]
struct Secret;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Hit(NetId, u32);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Chat(String);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Refused(u32);

/// What the server got: who sent it, whether they see the entity, and the number.
#[derive(Resource, Default)]
struct Hits(Vec<(PlayerId, bool, u32)>);

#[derive(Resource, Default)]
struct Refusals(Vec<u32>);

fn hit(
    mut orders: MessageReader<FromPlayer<Hit>>,
    sight: Sight,
    mut hits: ResMut<Hits>,
    mut players: ResMut<ToPlayers>,
) {
    for order in orders.read() {
        let Hit(target, number) = order.command;
        let is_seen = sight.entity(order.client, target).is_some();
        hits.0.push((order.id, is_seen, number));
        if !is_seen {
            players.send(order.client, &Refused(number));
        }
    }
}

fn note_refusals(mut events: MessageReader<FromServer<Refused>>, mut all: ResMut<Refusals>) {
    all.0.extend(events.read().map(|event| event.0.0));
}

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
    app.command::<Hit>("test/hit", 1, 20);
    app.command::<Chat>("test/chat", 1, 2);
    app.event::<Refused>("test/refused", 1);
    app.init_resource::<Hits>().init_resource::<Refusals>();
    let rules = (hit, note_refusals).after(ReplicationSet::Receive);
    app.add_systems(FixedUpdate, rules);
    app
}

/// Everyone sees everything, unless a test changes that.
fn welcome(new: Query<Entity, Added<Player>>, mut commands: Commands) {
    for player in &new {
        commands.entity(player).insert(Viewpoint {
            position: at(0.0),
            radius: f32::INFINITY,
        });
    }
}

fn at(x: f32) -> Position {
    Position::new(Sector::ORIGIN, Vec3::X * x)
}

impl Game {
    /// Changes something about the first player.
    fn change_player(&mut self, what: impl Bundle) {
        let world = self.world();
        let mut players = world.query::<(Entity, &Player)>();
        let first = players.iter(world).min_by_key(|(_, player)| player.client);
        let entity = first.unwrap().0;
        world.entity_mut(entity).insert(what);
    }

    fn seen_by_first(&mut self) -> usize {
        view(self.clients[0].world_mut()).len()
    }

    fn new(conditions: Conditions, clients: u64) -> Self {
        let (network, link) = Rehearsal::new(conditions);
        let mut server = app();
        server.insert_resource(link);
        server.add_systems(FixedUpdate, welcome.after(ReplicationSet::Receive));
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
    game.world().entity_mut(shown).remove::<Replicated>();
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
fn both_sides_have_to_name_the_same() {
    type Naming = fn(&mut App);
    let protocol = |names: &[Naming]| {
        let mut app = App::new();
        app.add_gem(WorldGem).add_gem(ReplicationGem);
        names.iter().for_each(|name| name(&mut app));
        app.build().unwrap();
        app.protocol(1)
    };
    let health: Naming = |app| {
        app.replicate::<Health>("health", 1);
    };
    let hit: Naming = |app| {
        app.command::<Hit>("hit", 1, 10);
    };
    let same = protocol(&[health, hit]);
    assert_eq!(same, protocol(&[hit, health]), "in any order");
    let others: [&[Naming]; 4] = [
        &[health],
        &[hit, |app| {
            app.replicate::<Health>("health", 2);
        }],
        &[health, |app| {
            app.event::<Hit>("hit", 1);
        }],
        &[health, hit, |app| {
            app.event::<Refused>("refused", 1);
        }],
    ];
    for other in others {
        assert_ne!(same, protocol(other));
    }
    let faster: Naming = |app| {
        app.preset(Preset::shooter());
    };
    assert_ne!(same, protocol(&[health, hit, faster]));
    let as_usual: Naming = |app| {
        app.preset(Preset::strategy());
    };
    assert_eq!(
        same,
        protocol(&[health, hit, as_usual]),
        "budgets may differ"
    );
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
        let _ = link.send_datagram(first, &noise);
        let link = game.clients[0].world_mut().resource::<ClientLink>();
        let _ = match i % 4 {
            0 => link.send(noise.into()),
            _ => link.send_datagram(&noise),
        };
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

#[test]
fn entities_appear_when_near_and_disappear_a_little_later() {
    let mut game = Game::new(Conditions::default(), 1);
    game.step();
    game.change_player(Viewpoint {
        position: at(0.0),
        radius: 500.0,
    });
    let place = |x| (Sector::ORIGIN, Transform::at(Vec3::new(x, 9_000.0, 0.0)));
    let walker = game.world().spawn((Replicated, place(5_000.0))).id();
    for (x, is_seen) in [
        (5_000.0, false),
        (540.0, false),
        (490.0, true),
        (540.0, true),
        (560.0, false),
        (540.0, false),
        (-499.0, true),
    ] {
        game.world().entity_mut(walker).insert(place(x));
        (0..4).for_each(|_| game.step());
        assert_eq!(game.seen_by_first() == 1, is_seen, "at {x}");
    }
    // The player can go away as well, and something without a place stays.
    game.world().spawn((Replicated, Health(1)));
    game.change_player(Viewpoint {
        position: Position::new(Sector::new(900_000, 0), Vec3::ZERO),
        radius: 500.0,
    });
    (0..4).for_each(|_| game.step());
    assert_eq!(game.seen_by_first(), 1);
    let seen = view(game.clients[0].world_mut()).into_values().next();
    assert_eq!(seen.unwrap().0, Some(Health(1)));
}

#[test]
fn nothing_is_sent_about_what_a_player_may_not_know() {
    let mut game = Game::new(Conditions::default(), 1);
    game.step();
    game.change_player(Groups(0b10));
    let name = Name("SECRET".into());
    let spy = (Replicated, Audience(0b101), Transform::IDENTITY, name);
    let spy = game.world().spawn(spy).id();
    (0..5).for_each(|_| game.step());
    let before = game.network.traffic_to_clients();
    for i in 0..10 {
        game.world().entity_mut(spy).insert(Health(i));
        game.step();
    }
    let after = game.network.traffic_to_clients();
    assert_eq!(
        after.bytes - before.bytes,
        10 * 9,
        "only the mark of the world, the number and the tick"
    );
    assert_eq!(game.seen_by_first(), 0);
    game.change_player(Groups(0b110));
    // It looks around every fourth tick.
    (0..6).for_each(|_| game.step());
    game.assert_same();
    game.world().entity_mut(spy).insert(Audience(0));
    (0..3).for_each(|_| game.step());
    assert_eq!(game.seen_by_first(), 0);
}

#[test]
fn the_budget_holds_and_nothing_waits_forever() {
    let mut game = Game::new(BAD, 1);
    game.server.insert_resource(ServerSettings {
        bytes_per_second: 8 * 1024,
        ..ServerSettings::default()
    });
    // The ages below are those of what arrives.
    game.clients[0].insert_resource(ClientSettings { smooth: false });
    game.step();
    game.change_player(Viewpoint {
        position: at(0.0),
        radius: 500.0,
    });
    for i in 0..400 {
        game.world()
            .spawn((Replicated, Transform::at(Vec3::X * i as f32)));
    }
    let rate = game
        .server
        .world()
        .resource::<TickTime>()
        .delta
        .as_secs_f32()
        .recip();
    let seconds = 20.0;
    // All of them change in every tick, which is far more than fits.
    for _ in 0..(rate * seconds) as u32 {
        let world = game.world();
        for mut transform in world.query::<&mut Transform>().iter_mut(world) {
            transform.translation.y += 1.0;
        }
        game.step();
    }
    let traffic = game.network.traffic_to_clients();
    let bytes = (traffic.bytes + 60 * traffic.count) as f32 / seconds;
    assert!(
        (7_000.0..8_600.0).contains(&bytes),
        "{bytes} bytes per second"
    );

    let now = game.server.world().resource::<TickTime>().tick as f32;
    let client = game.clients[0].world_mut();
    let mut all = client.query_filtered::<(&Sector, &Transform), With<Replicated>>();
    let ages = all
        .iter(client)
        .map(|(_, transform)| now - transform.translation.y);
    let ages: Vec<f32> = ages.collect();
    assert_eq!(ages.len(), 400);
    let oldest = ages.iter().copied().fold(0.0, f32::max);
    assert!(oldest < 12.0 * rate, "one is {oldest} ticks old");
}

#[test]
fn commands_arrive_in_order_and_only_reach_what_the_player_sees() {
    let mut game = Game::new(BAD, 2);
    game.world().spawn((Replicated, Health(1)));
    game.world().spawn((Replicated, Audience(1), Health(2)));
    (0..40).for_each(|_| game.step());
    let world = game.world();
    let mut ids = world.query::<(&NetId, &Health)>();
    let mut ids: Vec<_> = ids
        .iter(world)
        .map(|(id, health)| (health.0, *id))
        .collect();
    ids.sort_unstable();
    let (open, hidden) = (ids[0].1, ids[1].1);
    for number in 0..30 {
        for client in &mut game.clients {
            let target = if number % 10 == 3 { hidden } else { open };
            let mut server = client.world_mut().resource_mut::<ToServer>();
            server.send(&Hit(target, number));
        }
        // Slowly enough for the limit.
        (0..2).for_each(|_| game.step());
    }
    (0..60).for_each(|_| game.step());
    let hits = &game.server.world().resource::<Hits>().0;
    for player in [PlayerId(0), PlayerId(1)] {
        let hits = hits.iter().filter(|hit| hit.0 == player);
        let hits: Vec<_> = hits
            .map(|&(_, is_seen, number)| (is_seen, number))
            .collect();
        let expected: Vec<_> = (0..30).map(|number| (number % 10 != 3, number)).collect();
        assert_eq!(hits, expected);
    }
    for client in &game.clients {
        assert_eq!(client.world().resource::<Refusals>().0, [3, 13, 23]);
    }
}

#[test]
fn too_many_commands_are_ignored_one_kind_at_a_time() {
    let mut game = Game::new(Conditions::default(), 1);
    game.world().spawn((Replicated, Health(1)));
    (0..3).for_each(|_| game.step());
    let client = game.clients[0].world_mut();
    let id = *client.query::<&NetId>().iter(client).next().unwrap();
    let mut server = client.resource_mut::<ToServer>();
    for number in 0..100 {
        server.send(&Chat("spam".into()));
        server.send(&Hit(id, number));
    }
    (0..3).for_each(|_| game.step());
    let hits = game.server.world().resource::<Hits>().0.len();
    assert!((20..=24).contains(&hits), "{hits}");
    let world = game.world();
    assert_eq!(
        world.query::<&Player>().iter(world).count(),
        1,
        "still there"
    );
}

/// How something moved on a client, in every tick, by the way that it really went.
struct Walked(Vec<f32>);

impl Walked {
    fn longest(&self) -> f32 {
        self.0.iter().copied().fold(0.0, f32::max)
    }

    /// The part of all ticks in which it nearly stood still.
    fn stops(&self) -> f32 {
        self.0.iter().filter(|way| **way < 0.5).count() as f32 / self.0.len() as f32
    }
}

/// Lets a line of units walk with little room to say so. Returns how the nearest and the
/// one furthest away moved.
fn walk(smooth: bool, loss: f32) -> [Walked; 2] {
    let mut game = Game::new(Conditions { loss, ..BAD }, 1);
    game.clients[0].insert_resource(ClientSettings { smooth });
    game.server.insert_resource(ServerSettings {
        bytes_per_second: 8 * 1024,
        ..ServerSettings::default()
    });
    game.step();
    game.change_player(Viewpoint {
        position: at(0.0),
        radius: 500.0,
    });
    for i in 0..100 {
        let place = Vec3::new(-100.0, 0.0, i as f32 * 4.0);
        let walker = (Replicated, Transform::at(place), Health(i));
        game.world().spawn(walker);
    }
    let step = 5.0
        * game
            .server
            .world()
            .resource::<TickTime>()
            .delta
            .as_secs_f32();
    let mut last = [f32::NAN; 2];
    let mut walked = [(); 2].map(|()| Walked(Vec::new()));
    for tick in 0..1_000 {
        let world = game.world();
        for mut transform in world.query::<&mut Transform>().iter_mut(world) {
            transform.translation.x += step;
        }
        game.step();
        let client = game.clients[0].world_mut();
        for (health, transform) in client.query::<(&Health, &Transform)>().iter(client) {
            let Some(i) = [0, 99].iter().position(|number| *number == health.0) else {
                continue;
            };
            // It learns the delay first.
            if tick > 200 {
                walked[i].0.push((transform.translation.x - last[i]) / step);
            }
            last[i] = transform.translation.x;
        }
    }
    let world = game.world();
    let real = world.query::<&Transform>().iter(world).next().unwrap();
    let behind = (real.translation.x - last[0]) / step;
    println!("smooth {smooth}, loss {loss}: near is {behind:.1} ticks behind");
    assert!(behind < 20.0, "{behind} ticks behind");
    walked
}

#[test]
fn movement_is_even_although_updates_are_not() {
    let jumps = walk(false, 0.02);
    assert!(jumps[0].longest() > 1.9 && jumps[1].longest() > 3.0);
    assert!(jumps[0].stops() > 0.3 && jumps[1].stops() > 0.7);
    for (loss, most) in [(0.02, 0.02), (0.2, 0.05)] {
        for walked in walk(true, loss) {
            let (longest, stops) = (walked.longest(), walked.stops());
            println!("  longest {longest}, stops {stops}");
            assert!(longest < 1.5 && stops <= most, "{loss}: {longest}, {stops}");
        }
    }
}

#[test]
fn what_stands_still_starts_without_creeping_and_what_is_moved_does_not_slide() {
    let mut game = Game::new(Conditions::default(), 1);
    let unit = game.world().spawn((Replicated, Transform::IDENTITY)).id();
    (0..100).for_each(|_| game.step());
    let mut seen = Vec::new();
    let mut go = |game: &mut Game, x: f32| {
        let mut unit = game.world().get_mut::<Transform>(unit).unwrap();
        unit.translation.x = x;
        game.step();
        let client = game.clients[0].world_mut();
        let place = client.query::<&Transform>().single(client).unwrap();
        seen.push(place.translation.x);
    };
    (1..=20).for_each(|x| go(&mut game, x as f32));
    (0..10).for_each(|_| go(&mut game, 20.0));
    (0..10).for_each(|_| go(&mut game, 400.0));
    let started = seen.iter().position(|x| *x > 0.05).unwrap();
    assert!((1..6).contains(&started), "after {started} ticks");
    let ways: Vec<f32> = seen.windows(2).map(|pair| pair[1] - pair[0]).collect();
    let walked = &ways[..29];
    assert!(
        walked.iter().all(|way| (-0.02..1.5).contains(way)),
        "{walked:?}"
    );
    assert_eq!(ways.iter().filter(|way| **way > 1.5).count(), 1, "one jump");
    assert!((seen.last().unwrap() - 400.0).abs() < 0.02);
}

#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Bag(String);

#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Mana(u32);

#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Mood(u32);

/// Players 0 and 1, who see everything, with rules about some components.
fn game_with_rules(conditions: Conditions) -> Game {
    let mut game = Game::new(conditions, 0);
    let name = |app: &mut App| {
        app.replicate_with::<Bag>("test/bag", 1, Rules::to(To::Owner));
        app.replicate_with::<Mana>("test/mana", 1, Rules::to(To::Allies));
        app.replicate_with::<Mood>("test/mood", 1, Rules::default().at_most(2.0));
    };
    name(&mut game.server);
    for _ in 0..2 {
        game.join();
        name(game.clients.last_mut().unwrap());
    }
    game
}

/// The bag and the mana of the only entity, as each client sees them.
fn private(game: &mut Game) -> Vec<(Option<String>, Option<u32>)> {
    let clients = game.clients.iter_mut().map(|client| {
        let world = client.world_mut();
        let mut all = world.query_filtered::<(Option<&Bag>, Option<&Mana>), With<Replicated>>();
        let (bag, mana) = all.single(world).unwrap();
        (bag.map(|bag| bag.0.clone()), mana.map(|mana| mana.0))
    });
    clients.collect()
}

#[test]
fn only_the_owner_and_allies_get_what_is_for_them() {
    let mut game = game_with_rules(BAD);
    (0..10).for_each(|_| game.step());
    let hero = (Replicated, Bag("sword".into()), Mana(5), Health(1));
    let hero = game.world().spawn((hero, Owner(PlayerId(0)))).id();
    let bag = || Some("sword".to_owned());
    (0..60).for_each(|_| game.step());
    assert_eq!(private(&mut game), [(bag(), Some(5)), (None, None)]);

    // The other becomes an ally.
    let world = game.world();
    let mut players = world.query::<(Entity, &Player)>();
    let players = players.iter(world);
    let other = players.max_by_key(|(_, player)| player.id).unwrap().0;
    world.entity_mut(other).insert(Groups(0b100));
    world.entity_mut(hero).insert(Allies(0b110));
    (0..60).for_each(|_| game.step());
    assert_eq!(private(&mut game), [(bag(), Some(5)), (None, Some(5))]);

    // It changes hands, and the first may not keep what it had.
    game.world()
        .entity_mut(hero)
        .insert((Owner(PlayerId(1)), Mana(6)));
    (0..60).for_each(|_| game.step());
    assert_eq!(private(&mut game), [(None, None), (bag(), Some(6))]);

    // It has none any more.
    game.world().entity_mut(hero).remove::<(Owner, Allies)>();
    (0..60).for_each(|_| game.step());
    assert_eq!(private(&mut game), [(None, None), (None, None)]);
}

#[test]
fn nobody_can_tell_that_something_private_changes() {
    let traffic = |has_bag: bool| {
        let mut game = game_with_rules(Conditions::default());
        let hero = game.world().spawn((Replicated, Health(1))).id();
        if has_bag {
            // Of someone who is not here.
            let bag = (Bag(String::new()), Mana(1), Owner(PlayerId(77)));
            game.world().entity_mut(hero).insert(bag);
        }
        for i in 0..40 {
            if has_bag {
                let more = (Bag("x".repeat(i)), Mana(i as u32));
                game.world().entity_mut(hero).insert(more);
            }
            game.step();
        }
        game.network.traffic_to_clients()
    };
    assert_eq!(
        traffic(true),
        traffic(false),
        "not one byte differs in number"
    );
}

#[test]
fn a_component_travels_as_often_as_it_may_and_the_last_value_arrives() {
    let mut game = game_with_rules(Conditions::default());
    let hero = game.world().spawn((Replicated, Mood(0))).id();
    (0..5).for_each(|_| game.step());
    let mut seen = Vec::new();
    for i in 1..=100 {
        // Twenty times per second, for four and a half seconds.
        game.world().entity_mut(hero).insert(Mood(i.min(90)));
        game.step();
        let client = game.clients[0].world_mut();
        seen.push(client.query::<&Mood>().single(client).unwrap().0);
    }
    assert_eq!(seen.last(), Some(&90));
    seen.dedup();
    assert!((9..=11).contains(&seen.len()), "{seen:?}");
}

#[test]
fn what_is_important_is_newer() {
    let mut game = Game::new(Conditions::default(), 1);
    game.clients[0].insert_resource(ClientSettings { smooth: false });
    game.server.insert_resource(ServerSettings {
        bytes_per_second: 8 * 1024,
        ..ServerSettings::default()
    });
    for i in 0..300 {
        let walker = (Replicated, Transform::IDENTITY, Health(i));
        let entity = game.world().spawn(walker).id();
        if i == 0 {
            game.world().entity_mut(entity).insert(Importance(10.0));
        }
    }
    let mut behind = [0.0; 2];
    for tick in 0..400 {
        let world = game.world();
        for mut transform in world.query::<&mut Transform>().iter_mut(world) {
            transform.translation.y = tick as f32;
        }
        game.step();
        if tick < 200 {
            continue;
        }
        let client = game.clients[0].world_mut();
        for (health, transform) in client.query::<(&Health, &Transform)>().iter(client) {
            let share = if health.0 == 0 { 1.0 } else { 1.0 / 299.0 };
            behind[usize::from(health.0 > 0)] += (tick as f32 - transform.translation.y) * share;
        }
    }
    assert!(behind[0] * 4.0 < behind[1], "{behind:?}");
}
