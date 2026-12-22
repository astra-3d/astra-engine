//! Someone sits between a client and the server and changes what they send. Nobody may crash,
//! and nobody else may notice.
//!
//! `SEED=7 ROUNDS=100000 cargo test --release -p ae-gem-replication --test damage` looks
//! further than the usual run.

use std::collections::BTreeMap;

use ae_gem_net::*;
use ae_gem_replication::*;
use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Component, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Walker {
    steps: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Keys([i8; 2]);

impl Drive for Walker {
    type Input = Keys;
    type World = ();

    fn check(input: Keys) -> Keys {
        input
    }

    fn held(input: &Keys) -> Keys {
        input.clone()
    }

    fn step(&mut self, body: &mut Body, input: &Keys, _: &(), seconds: f32) {
        self.steps = self.steps.wrapping_add(1);
        let way = Vec3::new(input.0[0].into(), 0.0, input.0[1].into()) / 127.0;
        body.position = body.position + way.clamp_length_max(1.0) * 5.0 * seconds;
    }
}

#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Title(String);

#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Bag(Vec<u32>);

/// Only the owner may.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Rename(NetId, String);

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Shout(String);

#[derive(Resource, Default)]
struct Renamed(u32);

fn app() -> App {
    let mut app = App::new();
    app.preset(Preset::mmorpg());
    app.add_gem(WorldGem).add_gem(ReplicationGem);
    app.replicate::<Title>("test/title", 1)
        .replicate_with::<Bag>("test/bag", 1, Rules::to(To::Owner))
        .command::<Rename>("test/rename", 1, 100)
        .event::<Shout>("test/shout", 1);
    app.drive::<Walker>("test/walker", 1);
    app
}

fn welcome(new: Query<(Entity, &Player), Added<Player>>, mut commands: Commands) {
    for (entity, player) in &new {
        commands.entity(entity).insert(Viewpoint {
            position: Position::default(),
            radius: 500.0,
        });
        commands.spawn((
            Replicated,
            Transform::IDENTITY,
            Walker::default(),
            Title(format!("player {}", player.id.0)),
            Bag(vec![7; 5]),
            Owner(player.id),
            DrivenBy(player.client),
        ));
    }
}

fn clear_up(mut commands: Commands, all: Query<(Entity, &DrivenBy)>, players: Query<&Player>) {
    for (entity, by) in &all {
        if !players.iter().any(|player| player.client == by.0) {
            commands.entity(entity).despawn();
        }
    }
}

fn rename(
    mut orders: MessageReader<FromPlayer<Rename>>,
    sight: Sight,
    mut titles: Query<(&mut Title, &Owner)>,
    mut renamed: ResMut<Renamed>,
    mut shouts: ResMut<ToPlayers>,
) {
    for order in orders.read() {
        let Some(entity) = sight.entity(order.client, order.command.0) else {
            continue;
        };
        if let Ok((mut title, owner)) = titles.get_mut(entity)
            && owner.0 == order.id
        {
            title.0.clone_from(&order.command.1);
            renamed.0 += 1;
            shouts.send(order.client, &Shout("renamed".into()));
        }
    }
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut n = self.0;
        n = (n ^ (n >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((n ^ (n >> 31)) % sides.max(1) as u64) as usize
    }

    /// Something else, but often nearly right, so that it gets past the first checks.
    fn damage(&mut self, bytes: &Bytes, others: &[Bytes]) -> Bytes {
        let mut new = bytes.to_vec();
        for _ in 0..=self.roll(3) {
            let at = self.roll(new.len());
            match self.roll(8) {
                0 if !new.is_empty() => new[at] ^= 1 << self.roll(8),
                1 if !new.is_empty() => {
                    new[at] = [0, 1, 0x7F, 0x80, 0xFF, 0xFE][self.roll(6)];
                }
                2 => new.truncate(at),
                3 => {
                    let number = [0, 1, u32::MAX, u32::MAX - 1, 1 << 31, i32::MAX as u32];
                    // Not a number, and without an end.
                    let number = [number[self.roll(6)], 0x7FC0_0000, 0x7F80_0000][self.roll(3)];
                    for (old, new) in new.iter_mut().skip(at).zip(number.to_le_bytes()) {
                        *old = new;
                    }
                }
                4 => (0..self.roll(20)).for_each(|_| new.push(self.roll(256) as u8)),
                5 if !new.is_empty() => {
                    let part = new[at..].to_vec();
                    new.extend(part);
                }
                6 if !others.is_empty() => {
                    let other = &others[self.roll(others.len())];
                    new.truncate(at);
                    new.extend(&other[self.roll(other.len())..]);
                }
                7 if !new.is_empty() => drop(new.remove(at)),
                _ => {}
            }
        }
        new.truncate(1_100);
        // An empty message has a meaning of its own, one level below.
        if new.is_empty() { vec![0] } else { new }.into()
    }
}

/// The two halves of a connection with someone in between.
struct Middle {
    to_server: ClientLink,
    to_client: ServerLink,
    client: Option<ClientId>,
    inside: Rehearsal,
}

const VILLAINS: u64 = 4;

fn play(seed: u64, rounds: u32, changes_server: bool, changes_client: bool) -> [u32; 4] {
    let mut dice = Dice(seed);
    let (mut network, link) = Rehearsal::new(Conditions::default());
    let mut server = app();
    server
        .insert_resource(link)
        .init_resource::<Renamed>()
        .add_systems(
            FixedUpdate,
            (welcome, clear_up, rename)
                .chain()
                .after(ReplicationSet::Receive)
                .before(ReplicationSet::Drive),
        );
    for i in 0..20 {
        let at = Transform::at(Vec3::X * i as f32);
        let owner = Owner(PlayerId(i % VILLAINS));
        let title = Title(format!("thing {i}"));
        server
            .world_mut()
            .spawn((Replicated, at, title, Bag(vec![1, 2, 3]), owner));
    }
    // This one plays as usual, and nobody is in between.
    let mut witness = app();
    witness.insert_resource(network.connect(PlayerId(99)));

    let connect = |network: &mut Rehearsal, i: u64, client: &mut App| {
        let (mut inside, to_client) = Rehearsal::new(Conditions::default());
        client.insert_resource(inside.connect(PlayerId(i)));
        Middle {
            to_server: network.connect(PlayerId(i)),
            to_client,
            client: None,
            inside,
        }
    };
    let mut villains: Vec<(App, Middle)> = (0..VILLAINS)
        .map(|i| {
            let mut client = app();
            let middle = connect(&mut network, i, &mut client);
            (client, middle)
        })
        .collect();
    let mut old: [Vec<Bytes>; 2] = Default::default();
    let mut remember = |way: usize, bytes: &Bytes, dice: &mut Dice| {
        if old[way].len() < 500 {
            old[way].push(bytes.clone());
        } else if dice.roll(10) == 0 {
            let place = dice.roll(500);
            old[way][place] = bytes.clone();
        }
        // Only a few, or nobody would get far enough to be interesting.
        old[way].clone()
    };
    let mut count = [0; 4];
    for round in 0..rounds {
        network.step();
        server.run_ticks(1).unwrap();
        witness.run_ticks(1).unwrap();
        for (i, (client, middle)) in villains.iter_mut().enumerate() {
            middle.inside.step();
            let mut is_over = false;
            while let Some(event) = middle.to_client.receive() {
                let (bytes, is_message) = match event {
                    ServerEvent::Joined(client, ..) => {
                        middle.client = Some(client);
                        continue;
                    }
                    ServerEvent::Message(_, bytes) => (bytes, true),
                    ServerEvent::Datagram(_, bytes) => (bytes, false),
                    _ => continue,
                };
                let others = remember(0, &bytes, &mut dice);
                let bytes = if changes_server && dice.roll(12) == 0 {
                    count[0] += 1;
                    dice.damage(&bytes, &others)
                } else {
                    bytes
                };
                let _ = if is_message {
                    middle.to_server.send(bytes)
                } else {
                    middle.to_server.send_datagram(&bytes)
                };
            }
            while let Some(event) = middle.to_server.receive() {
                let (bytes, is_message) = match event {
                    ClientEvent::Message(bytes) => (bytes, true),
                    ClientEvent::Datagram(bytes) => (bytes, false),
                    ClientEvent::Closed(_) => {
                        is_over = true;
                        continue;
                    }
                    _ => continue,
                };
                let others = remember(1, &bytes, &mut dice);
                let bytes = if changes_client && dice.roll(4) == 0 {
                    count[1] += 1;
                    dice.damage(&bytes, &others)
                } else {
                    bytes
                };
                let Some(id) = middle.client else { continue };
                let _ = if is_message {
                    middle.to_client.send(id, bytes)
                } else {
                    middle.to_client.send_datagram(id, &bytes)
                };
            }
            let world = client.world_mut();
            let turn = (round / 20) as f32;
            let keys = [turn.cos(), turn.sin()].map(|v| (v * 127.0) as i8);
            world.resource_mut::<Pilot<Walker>>().input = Keys(keys);
            let mut names = world.query::<(&NetId, &Title)>();
            let names: Vec<_> = names.iter(world).map(|(id, _)| *id).collect();
            assert!(names.len() < 5_000, "a client is flooded");
            if !names.is_empty() {
                let id = names[dice.roll(names.len())];
                let command = Rename(id, format!("by {i}"));
                world.resource_mut::<ToServer>().send(&command);
            }
            client.run_ticks(1).unwrap();
            // A client whose world is in ruins sees little that is new.
            if is_over || dice.roll(300) == 0 {
                count[2] += 1;
                *client = app();
                *middle = connect(&mut network, i as u64, client);
            }
        }
        // The server is as it should be, and the witness knows it.
        if round % 50 == 49 {
            let world = server.world_mut();
            let mut all = world.query::<(&NetId, &Title, &Sector, &Transform, Option<&Walker>)>();
            let mut truth = BTreeMap::new();
            for (id, title, _, transform, walker) in all.iter(world) {
                assert!(transform.translation.is_finite() && transform.rotation.is_finite());
                truth.insert(*id, (title.0.clone(), walker.is_some()));
            }
            assert!(truth.len() <= 20 + 1 + 2 * VILLAINS as usize);
            let world = witness.world_mut();
            assert!(world.resource::<ClientLink>().round_trip().is_some());
            let mut all = world.query::<(&NetId, &Title)>();
            let seen = all.iter(world).filter(|(id, _)| truth.contains_key(id));
            assert!(seen.count() >= 20, "the witness does not see everything");
        }
    }
    count[3] = server.world().resource::<Renamed>().0;
    count
}

fn number(name: &str, otherwise: u64) -> u64 {
    std::env::var(name).map_or(otherwise, |text| text.parse().expect("a number"))
}

#[test]
fn a_server_survives_everything_that_clients_send() {
    let seed = number("SEED", 1);
    let count = play(seed, number("ROUNDS", 3_000) as u32, true, false);
    println!("seed {seed}: to the server, to clients, new connections, renamed: {count:?}");
    assert!(count[0] > 500 && count[3] > 500, "{count:?}");
}

#[test]
fn a_client_survives_everything_that_a_server_sends() {
    let seed = number("SEED", 1);
    let count = play(seed, number("ROUNDS", 3_000) as u32, false, true);
    println!("seed {seed}: to the server, to clients, new connections, renamed: {count:?}");
    assert!(count[1] > 500 && count[3] > 500, "{count:?}");
}
