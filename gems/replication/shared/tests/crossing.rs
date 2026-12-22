//! A player goes over a border between two worlds, and the client does not notice.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ae_gem_net::*;
use ae_gem_replication::*;
use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

const SPEED: f32 = 5.0;
const THINGS: u32 = 60;

#[derive(Component, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Walker {
    steps: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Keys {
    way: [f32; 2],
}

impl Drive for Walker {
    type Input = Keys;
    type World = ();

    fn check(input: Keys) -> Keys {
        let way = input.way.map(|v| {
            if v.is_finite() {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        });
        Keys { way }
    }

    fn held(input: &Keys) -> Keys {
        input.clone()
    }

    fn step(&mut self, body: &mut Body, input: &Keys, _: &(), seconds: f32) {
        self.steps += 1;
        let way = Vec3::new(input.way[0], 0.0, input.way[1]).clamp_length_max(1.0);
        body.position = body.position + way * SPEED * seconds;
    }
}

/// Which thing it is, and a value that changes rarely, so that a lost change would stay wrong.
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Mark(u32, u32);

#[derive(Component)]
struct Number(u32);

/// Only the server knows it.
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Secret(u32);

#[derive(Serialize, Deserialize)]
struct Say(u32);

/// The same for all worlds, so that they have the same contents.
#[derive(Resource, Clone, Default)]
struct Now(Arc<AtomicU32>);

#[derive(Resource, Clone, Default)]
struct Heard(Arc<Mutex<Vec<u32>>>);

fn app(rate: u32) -> App {
    let mut app = App::new();
    app.preset(Preset {
        tick_rate: TickRate::new(rate).unwrap(),
        ..Preset::mmorpg()
    });
    app.add_gem(WorldGem).add_gem(ReplicationGem);
    app.replicate::<Mark>("test/mark", 1)
        .command::<Say>("test/say", 1, 1_000);
    app.drive::<Walker>("test/walker", 1);
    app
}

/// What the mark of a thing is at this time.
fn mark(number: u32, now: u32) -> Mark {
    Mark(number, (now + THINGS - number) / THINGS)
}

fn change(now: Res<Now>, mut things: Query<(&Number, &mut Mark)>) {
    let now = now.0.load(Ordering::Relaxed);
    for (number, mut old) in &mut things {
        old.set_if_neq(mark(number.0, now));
    }
}

fn hear(mut said: MessageReader<FromPlayer<Say>>, heard: Res<Heard>) {
    let mut heard = heard.0.lock().unwrap();
    heard.extend(said.read().map(|said| said.command.0));
}

fn welcome(new: Query<(Entity, &Player, Has<Crossed>), Added<Player>>, mut commands: Commands) {
    for (entity, player, has_crossed) in &new {
        if has_crossed {
            continue;
        }
        commands.entity(entity).insert(Viewpoint {
            position: Position::default(),
            radius: f32::INFINITY,
        });
        commands.spawn((
            Replicated,
            Transform::IDENTITY,
            Walker::default(),
            Owner(player.id),
            DrivenBy(player.client),
            Secret(77),
        ));
    }
}

struct Game {
    network: Rehearsal,
    worlds: Worlds,
    places: [WorldId; 2],
    here: usize,
    client: App,
    now: Now,
    heard: Heard,
    said: u32,
    period: Duration,
}

impl Game {
    /// `late` is how many ticks the second world is behind the first.
    fn new(rate: u32, late: u32, loss: f32) -> Self {
        let ticks = |ms: u32| (ms * rate).div_ceil(1_000);
        let (mut network, link) = Rehearsal::new(Conditions {
            delay: ticks(50),
            jitter: ticks(20),
            loss,
        });
        let period = TickRate::new(rate).unwrap().period();
        network.set_step(period);
        let mut worlds = Worlds::new(link);
        let (now, heard) = (Now::default(), Heard::default());
        let for_worlds = (now.clone(), heard.clone());
        worlds.kind("region", 5, move || {
            let (now, heard) = for_worlds.clone();
            let mut app = app(rate);
            app.crosses::<Secret>("test/secret", 1);
            let time = now.0.load(Ordering::Relaxed);
            for i in 0..THINGS {
                app.world_mut().spawn((
                    Replicated,
                    Transform::at(Vec3::new(i as f32, 0.0, 0.0)),
                    Number(i),
                    mark(i, time),
                ));
            }
            app.insert_resource(now).insert_resource(heard).add_systems(
                FixedUpdate,
                (welcome, hear, change).after(ReplicationSet::Receive),
            );
            app
        });
        let first = worlds.open("region").unwrap();
        let mut client = app(rate);
        client.insert_resource(network.connect(PlayerId(1)));
        let mut game = Self {
            network,
            worlds,
            places: [first, first],
            here: 0,
            client,
            now,
            heard,
            said: 0,
            period,
        };
        game.steps(late);
        // The two tick at different moments.
        game.worlds.step(period / 3);
        game.places[1] = game.worlds.open("region").unwrap();
        game.worlds.step(period - period / 3);
        game.steps(3 * rate);
        game
    }

    fn step(&mut self) {
        self.now.0.fetch_add(1, Ordering::Relaxed);
        self.network.step();
        // In pieces, as real threads wake up.
        let part = self.period / 3;
        for part in [part, part, self.period - 2 * part] {
            self.worlds.step(part);
        }
        self.client.run_ticks(1).unwrap();
    }

    fn steps(&mut self, count: u32) {
        (0..count).for_each(|_| self.step());
    }

    fn cross(&mut self) {
        let to = 1 - self.here;
        let world = self.worlds.app(self.places[self.here]).unwrap().world_mut();
        let client = world.query::<&Player>().single(world).unwrap().client;
        world
            .resource::<ServerLink>()
            .cross(client, self.places[to]);
        self.here = to;
    }

    /// Everything that the client has: which entity it is, and its mark.
    fn seen(&mut self) -> BTreeMap<String, (Entity, Option<Mark>)> {
        let world = self.client.world_mut();
        let mut all = world.query::<(Entity, &NetId, Option<&Mark>)>();
        all.iter(world)
            .map(|(entity, id, mark)| (format!("{id:?}"), (entity, mark.copied())))
            .collect()
    }

    fn shown(&mut self) -> Vec3 {
        let world = self.client.world_mut();
        let mut all = world.query_filtered::<(&Sector, &Transform), Without<Mark>>();
        let (sector, transform) = all.single(world).unwrap();
        Position::new(*sector, transform.translation) - Position::default()
    }

    /// Who drives where, in all worlds.
    fn walkers(&mut self) -> Vec<(usize, Vec3, u32)> {
        let mut found = Vec::new();
        for (i, id) in self.places.into_iter().enumerate() {
            let world = self.worlds.app(id).unwrap().world_mut();
            let mut all = world.query::<(&Sector, &Transform, &Walker, &Secret)>();
            for (sector, transform, _, secret) in all.iter(world) {
                let at = Position::new(*sector, transform.translation) - Position::default();
                found.push((i, at, secret.0));
            }
        }
        found
    }
}

fn walk_over(rate: u32, late: u32, loss: f32) {
    let mut game = Game::new(rate, late, loss);
    let before = game.seen();
    assert_eq!(before.len() as u32, THINGS + 1);
    let step = SPEED / rate as f32;
    let mut last = game.shown();
    let mut corrections = Vec::new();
    let mut slowest = f32::MAX;
    let lead = |game: &Game| game.client.world().resource::<Pilot<Walker>>().lead();
    let mut leads = (u32::MAX, 0);
    for tick in 0..20 * rate {
        // Not at the same moment of a second each time.
        if tick % (rate + 7) == 3 {
            game.cross();
        }
        let turn = tick as f32 / rate as f32 * 0.3;
        let world = game.client.world_mut();
        world.resource_mut::<Pilot<Walker>>().input.way = [turn.cos(), turn.sin()];
        world.resource_mut::<ToServer>().send(&Say(game.said));
        game.said += 1;
        game.step();
        let seen = game.seen();
        for (id, (entity, _)) in &before {
            assert_eq!(
                seen.get(id).map(|(entity, _)| entity),
                Some(entity),
                "tick {tick}: entity {id} has gone or is another"
            );
        }
        assert_eq!(seen.len(), before.len(), "tick {tick}: something is new");
        assert!(game.walkers().len() <= 1, "tick {tick}: it is there twice");
        let now = game.shown();
        slowest = slowest.min((now - last).length() / step);
        last = now;
        leads = (leads.0.min(lead(&game)), leads.1.max(lead(&game)));
        let pilot = game.client.world().resource::<Pilot<Walker>>();
        corrections.push(pilot.last_correction());
    }
    corrections.sort_unstable_by(f32::total_cmp);
    let count = corrections.len();
    println!(
        "{rate} Hz, {late} ticks behind, loss {loss}: slowest step {slowest:.2}, lead {leads:?}, \
         corrections 95% {:.4}, largest {:.4}",
        corrections[count * 95 / 100],
        corrections[count - 1],
    );

    let world = game.client.world_mut();
    world.resource_mut::<Pilot<Walker>>().input = Keys::default();
    // The things go on changing, so all of them have to be right at the end.
    game.steps(2 * rate);
    let now = game.now.0.load(Ordering::Relaxed);
    let old = now - rate / 2;
    for (_, seen) in game.seen().into_values() {
        let Some(seen) = seen else { continue };
        let number = seen.0;
        assert!(
            (mark(number, old).1..=mark(number, now).1).contains(&seen.1),
            "thing {number} has {seen:?} and should have {:?}",
            mark(number, now)
        );
    }
    let walkers = game.walkers();
    let [(place, at, secret)] = walkers[..] else {
        panic!("{walkers:?}");
    };
    assert_eq!((place, secret), (game.here, 77));
    assert!((game.shown() - at).length() < 0.001);
    let heard = game.heard.0.lock().unwrap();
    assert_eq!(
        *heard,
        (0..game.said).collect::<Vec<_>>(),
        "once and in order"
    );
    assert!(slowest > 0.5, "{slowest}");
    let worst = corrections[count * 95 / 100];
    assert!(worst < 0.001, "95% need no correction, but {worst}");
}

#[test]
fn the_client_does_not_notice_a_border() {
    walk_over(20, 0, 0.0);
    walk_over(60, 0, 0.0);
}

#[test]
fn nor_with_a_bad_network_and_other_tick_numbers() {
    for rate in [20, 60] {
        for late in [1, 500, 5_000] {
            walk_over(rate, late, 0.02);
        }
    }
}

/// There is one of each number.
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Coin(u32);

#[derive(Resource, Clone, Default)]
struct Mint(Arc<AtomicU32>);

#[derive(Resource)]
struct Bomb;

fn equip(
    new: Query<(Entity, Option<&Coin>), Added<Player>>,
    mint: Res<Mint>,
    mut commands: Commands,
) {
    for (player, coin) in &new {
        if coin.is_none() {
            let coin = Coin(mint.0.fetch_add(1, Ordering::Relaxed));
            commands.entity(player).insert(coin);
        }
    }
}

/// A character goes when its player has gone for good, or to a room.
fn farewell(
    players: Query<&Player, Without<Leaving>>,
    walkers: Query<(Entity, &DrivenBy), With<Walker>>,
    mut commands: Commands,
) {
    for (walker, by) in &walkers {
        if !players.iter().any(|player| player.client == by.0) {
            commands.entity(walker).despawn();
        }
    }
}

fn explode(bomb: Option<Res<Bomb>>) {
    assert!(bomb.is_none(), "on purpose");
}

/// Everyone crosses, travels, leaves and comes back at random. Returns how often.
fn chaos(steps: u32, with_bombs: bool) -> [u32; 5] {
    const RATE: u32 = 20;
    let (mut network, link) = Rehearsal::new(Conditions {
        delay: 1,
        jitter: 1,
        loss: 0.05,
    });
    let mut worlds = Worlds::new(link);
    let mint = Mint::default();
    let for_worlds = mint.clone();
    worlds.kind("region", 100, move || {
        let mut app = app(RATE);
        app.crosses::<Secret>("test/secret", 1)
            .travels::<Coin>("test/coin", 1)
            .insert_resource(for_worlds.clone())
            .add_systems(
                FixedUpdate,
                (explode, welcome, equip, farewell)
                    .chain()
                    .after(ReplicationSet::Receive),
            );
        app
    });
    let part = Duration::from_millis(50) / 3;
    for _ in 0..3 {
        worlds.open("region").unwrap();
        worlds.step(part);
    }
    let mut dice = 5_u64;
    let mut roll = move |sides: u64| {
        dice = dice
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695);
        (dice >> 33) % sides
    };
    let mut clients = BTreeMap::new();
    let mut first_coins = BTreeMap::new();
    let mut count = [0; 5];
    // Where they were last sent through a door. The rule there needs a tick to clear away.
    let mut doors = Vec::new();
    for step in 0..steps + 100 {
        let is_calm = step >= steps;
        for player in 1..=6 {
            if clients.contains_key(&player) && (is_calm || roll(60) > 0) {
                continue;
            }
            // Also while the last connection is still there.
            let mut client = app(RATE);
            client.insert_resource(network.connect(PlayerId(player)));
            if clients.insert(player, client).is_some() {
                count[2] += 1;
                if roll(2) == 0 {
                    clients.remove(&player);
                }
            }
        }
        network.step();
        for _ in 0..3 {
            worlds.step(part);
        }
        for client in clients.values_mut() {
            client.run_ticks(1).unwrap();
        }
        let open: Vec<_> = worlds.list().iter().map(|world| world.id).collect();
        let mut coins = BTreeMap::new();
        let mut walkers = BTreeMap::new();
        let mut connected = Vec::new();
        for &id in &open {
            let world = worlds.app(id).unwrap().world_mut();
            let mut players = world.query::<&Player>();
            connected.extend(players.iter(world).map(|player| player.client));
        }
        // In between two worlds it is in none, and has no character anywhere either.
        let is_connected = |client: &ClientId| connected.contains(client);
        for &id in &open {
            let world = worlds.app(id).unwrap().world_mut();
            let mut players = world.query::<(&Player, &Coin)>();
            for (player, coin) in players.iter(world) {
                let old = coins.insert(coin.0, player.id);
                assert_eq!(old, None, "step {step}: coin {} is there twice", coin.0);
                let first = *first_coins.entry(player.id).or_insert(coin.0);
                assert!(with_bombs || first == coin.0, "someone has lost a coin");
            }
            let here: Vec<_> = world
                .query::<&Player>()
                .iter(world)
                .map(|player| player.client)
                .collect();
            let mut all = world.query_filtered::<&DrivenBy, With<Walker>>();
            for by in all.iter(world) {
                if !here.contains(&by.0) {
                    let has_left = !is_connected(&by.0) || doors.contains(&(by.0, id));
                    assert!(
                        has_left,
                        "step {step}: a crossing has left a character behind"
                    );
                    continue;
                }
                let old = walkers.insert(by.0, id);
                assert_eq!(old, None, "step {step}: a character is there twice");
            }
            if is_calm {
                continue;
            }
            let mut players = world.query::<&Player>();
            for player in players.iter(world) {
                let to = open[roll(open.len() as u64) as usize];
                let link = world.resource::<ServerLink>();
                match roll(30) {
                    0..4 if to != id => {
                        link.cross(player.client, to);
                        count[0] += 1;
                    }
                    4 if to != id => {
                        link.travel(player.client, to);
                        doors.push((player.client, id));
                        count[1] += 1;
                    }
                    _ => {}
                }
            }
            if with_bombs && roll(400) == 0 {
                world.insert_resource(Bomb);
                count[3] += 1;
            }
        }
        while with_bombs && worlds.list().len() < 3 {
            worlds.open("region").unwrap();
        }
        // Those who were thrown out by a panic come again.
        clients.retain(|_, client: &mut App| {
            let is_here = client
                .world()
                .resource::<ClientLink>()
                .round_trip()
                .is_some();
            is_here || with_bombs == is_calm || !with_bombs
        });
        if step + 1 == steps + 100 {
            count[4] = walkers.len() as u32;
            if !with_bombs {
                assert_eq!((coins.len(), walkers.len()), (6, 6));
                for client in clients.values_mut() {
                    let world = client.world_mut();
                    let mut own = world.query_filtered::<Entity, With<Driven>>();
                    assert_eq!(own.iter(world).count(), 1);
                }
            }
        }
    }
    count
}

#[test]
fn nobody_is_lost_or_there_twice() {
    let count = chaos(6_000, false);
    println!("crossed, travelled, came again, panics, characters: {count:?}");
    assert!(
        count[0] > 1_000 && count[1] > 100 && count[2] > 100,
        "{count:?}"
    );
}

#[test]
fn a_panic_makes_no_copies() {
    std::panic::set_hook(Box::new(|info| {
        if !info.to_string().contains("on purpose") {
            eprintln!("{info}");
        }
    }));
    let count = chaos(6_000, true);
    println!("crossed, travelled, came again, panics, characters: {count:?}");
    assert!(count[0] > 500 && count[3] > 10, "{count:?}");
}
