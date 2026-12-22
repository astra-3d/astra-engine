//! Players go from world to world, through a bad network, and nothing exists twice.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ae_gem_net::*;
use ae_gem_replication::*;
use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

const TICK: Duration = Duration::from_millis(50);

/// There is one of each number. A newcomer gets a new one.
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Coin(u64);

/// Shows in which world an entity is.
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Landmark(WorldNumber);
type WorldNumber = u64;

#[derive(Serialize, Deserialize)]
struct Go(u8);
/// Something in the world that the client sees.
#[derive(Serialize, Deserialize)]
struct Touch(NetId, WorldNumber);
#[derive(Serialize, Deserialize)]
struct Boom;

#[derive(Resource, Clone)]
struct Mint(Arc<AtomicU64>);

/// Counts, for tests.
#[derive(Resource, Default)]
struct Touched(u32);

#[derive(Resource)]
struct Number(WorldNumber);

fn app() -> App {
    let mut app = App::new();
    app.preset(Preset::mmorpg());
    app.add_gem(WorldGem).add_gem(ReplicationGem);
    app.replicate::<Landmark>("test/landmark", 1)
        .command::<Go>("test/go", 1, 1_000)
        .command::<Touch>("test/touch", 1, 1_000)
        .command::<Boom>("test/boom", 1, 1_000);
    app
}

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

fn go(mut orders: MessageReader<FromPlayer<Go>>, link: Res<ServerLink>) {
    for order in orders.read() {
        let worlds = link.worlds();
        if let Some(world) = worlds.get(order.command.0 as usize) {
            link.travel(order.client, world.id);
        }
    }
}

fn touch(
    mut orders: MessageReader<FromPlayer<Touch>>,
    sight: Sight,
    landmarks: Query<&Landmark>,
    number: Res<Number>,
    mut touched: ResMut<Touched>,
) {
    for order in orders.read() {
        let Touch(id, meant) = order.command;
        assert_eq!(meant, number.0, "a command got to another world");
        if let Some(entity) = sight.entity(order.client, id) {
            assert_eq!(landmarks.get(entity).unwrap().0, meant);
            touched.0 += 1;
        }
    }
}

fn boom(mut orders: MessageReader<FromPlayer<Boom>>) {
    assert_eq!(orders.read().count(), 0, "on purpose");
}

struct Game {
    network: Rehearsal,
    worlds: Worlds,
    clients: BTreeMap<u64, App>,
    mint: Arc<AtomicU64>,
    dice: u64,
}

impl Game {
    fn new(conditions: Conditions, knows_coins: fn(WorldNumber) -> bool) -> Self {
        let (network, link) = Rehearsal::new(conditions);
        let mut worlds = Worlds::new(link);
        let mint = Arc::new(AtomicU64::new(1));
        let (numbers, for_worlds) = (AtomicU64::new(0), mint.clone());
        worlds.kind("place", 5, move || {
            let number = numbers.fetch_add(1, Ordering::Relaxed);
            let mut app = app();
            app.insert_resource(Mint(for_worlds.clone()))
                .insert_resource(Number(number))
                .init_resource::<Touched>()
                .add_systems(
                    FixedUpdate,
                    (go, touch, boom).after(ReplicationSet::Receive),
                );
            if knows_coins(number) {
                app.travels::<Coin>("test/coin", 1)
                    .add_systems(FixedUpdate, equip.after(ReplicationSet::Receive));
            }
            app.world_mut().spawn((Replicated, Landmark(number)));
            app
        });
        for _ in 0..3 {
            worlds.open("place").unwrap();
        }
        Self {
            network,
            worlds,
            clients: BTreeMap::new(),
            mint,
            dice: 7,
        }
    }

    fn roll(&mut self, sides: u64) -> u64 {
        self.dice = self
            .dice
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695);
        (self.dice >> 33) % sides
    }

    /// Also a second time, while the first connection is still there.
    fn connect(&mut self, player: u64) {
        let mut client = app();
        client.insert_resource(self.network.connect(PlayerId(player)));
        self.clients.insert(player, client);
    }

    fn step(&mut self) {
        self.network.step();
        self.worlds.step(TICK);
        for client in self.clients.values_mut() {
            client.run_ticks(1).unwrap();
        }
        self.coins();
    }

    fn steps(&mut self, count: u32) {
        (0..count).for_each(|_| self.step());
    }

    /// Who has which coin, and in which world. Never twice.
    fn coins(&mut self) -> BTreeMap<u64, (u64, WorldNumber)> {
        let mut all = BTreeMap::new();
        let mut coins = BTreeSet::new();
        for world in self.worlds.list() {
            let world = self.worlds.app(world.id).unwrap().world_mut();
            let number = world.resource::<Number>().0;
            let mut players = world.query::<(&Player, Option<&Coin>)>();
            for (player, coin) in players.iter(world) {
                let coin = coin.map_or(0, |coin| coin.0);
                assert!(
                    coin == 0 || coins.insert(coin),
                    "coin {coin} is there twice"
                );
                let is_new = all.insert(player.id.0, (coin, number)).is_none();
                assert!(is_new, "player {} is there twice", player.id.0);
            }
        }
        all
    }

    fn say<T: Serialize + 'static>(&mut self, player: u64, command: &T) {
        let client = self.clients.get_mut(&player).unwrap();
        client.world_mut().resource_mut::<ToServer>().send(command);
    }

    /// The landmarks that a client sees.
    fn seen(&mut self, player: u64) -> Vec<(NetId, WorldNumber)> {
        let world = self.clients.get_mut(&player).unwrap().world_mut();
        let mut all = world.query::<(&NetId, &Landmark)>();
        all.iter(world)
            .map(|(id, landmark)| (*id, landmark.0))
            .collect()
    }

    /// Everyone at random: go, touch, leave, come back, come twice.
    fn act(&mut self) {
        for player in 1..=9 {
            if !self.clients.contains_key(&player) {
                if self.roll(10) == 0 {
                    self.connect(player);
                }
                continue;
            }
            if let Some(&(id, number)) = self.seen(player).first() {
                self.say(player, &Touch(id, number));
            }
            match self.roll(100) {
                0..15 => {
                    let to = self.roll(4) as u8;
                    self.say(player, &Go(to));
                }
                15 => drop(self.clients.remove(&player)),
                16 => self.connect(player),
                _ => {}
            }
        }
    }
}

const BAD: Conditions = Conditions {
    delay: 2,
    jitter: 3,
    loss: 0.1,
};

#[test]
fn whatever_happens_everyone_keeps_exactly_their_own() {
    let mut game = Game::new(BAD, |_| true);
    // Three worlds with five places each are enough, also for those on the way.
    (1..=9).for_each(|player| game.connect(player));
    game.steps(20);
    let before = game.coins();
    assert_eq!(before.len(), 9);
    let mut moved = 0;
    let mut last = before.clone();
    for _ in 0..3_000 {
        game.act();
        game.step();
        let now = game.coins();
        for (player, (coin, world)) in &now {
            assert_eq!(*coin, before[player].0, "player {player}");
            moved += u32::from(last.insert(*player, (*coin, *world)).unwrap().1 != *world);
        }
    }
    println!("{moved} moves");
    assert!(moved > 500, "{moved}");
    for player in 1..=9 {
        if !game.clients.contains_key(&player) {
            game.connect(player);
        }
    }
    game.steps(100);
    let after = game.coins();
    assert_eq!(after.len(), 9);
    for (player, (coin, world)) in after {
        assert_eq!(coin, before[&player].0);
        // Clients see the world in which they are, and nothing of the others.
        let seen: Vec<_> = game
            .seen(player)
            .iter()
            .map(|(_, number)| *number)
            .collect();
        assert_eq!(seen, [world], "player {player}");
    }
    assert_eq!(
        game.mint.load(Ordering::Relaxed),
        10,
        "nobody was new twice"
    );
    let mut touched = 0;
    for world in game.worlds.list() {
        let app = game.worlds.app(world.id).unwrap();
        touched += app.world().resource::<Touched>().0;
    }
    assert!(touched > 5_000, "{touched}");
}

#[test]
fn crashes_can_lose_something_but_never_copy_it() {
    let mut game = Game::new(BAD, |_| true);
    (1..=9).for_each(|player| game.connect(player));
    let mut crashes = 0;
    for i in 0..3_000 {
        game.act();
        if i % 20 == 0 {
            let player = game.roll(9) + 1;
            if game.clients.contains_key(&player) {
                game.say(player, &Boom);
            }
        }
        // Checks that nothing is there twice.
        game.step();
        while game.worlds.list().len() < 3 {
            game.worlds.open("place").unwrap();
            crashes += 1;
        }
    }
    println!(
        "{crashes} crashes, {} coins",
        game.mint.load(Ordering::Relaxed) - 1
    );
    assert!(crashes > 30, "{crashes}");
}

#[test]
fn a_world_that_breaks_before_it_takes_someone_in_gives_them_back() {
    let mut game = Game::new(Conditions::default(), |_| true);
    game.worlds.entry(|_, worlds| Some(worlds[0].id));
    game.connect(1);
    game.steps(5);
    let before = game.coins()[&1];
    let second = game.worlds.list()[1].id;
    let app = game.worlds.app(second).unwrap();
    // As soon as someone is there.
    app.add_systems(FixedUpdate, |new: Query<&Player>| {
        assert!(new.is_empty(), "on purpose")
    });
    game.say(1, &Go(1));
    game.steps(10);
    assert_eq!(game.worlds.list().len(), 2);
    assert!(game.coins().is_empty());
    game.connect(1);
    game.steps(5);
    assert_eq!(
        game.coins()[&1],
        before,
        "back where it was, with everything"
    );
}

#[test]
fn a_full_or_closed_world_refuses_and_nothing_changes() {
    #[derive(Resource, Default)]
    struct Count(usize);
    let mut game = Game::new(Conditions::default(), |_| true);
    let worlds = game.worlds.list();
    let app = game.worlds.app(worlds[0].id).unwrap();
    app.init_resource::<Count>().add_systems(
        FixedUpdate,
        (|mut refused: MessageReader<Refused>, mut count: ResMut<Count>| {
            count.0 += refused.read().count();
        })
        .after(ReplicationSet::Receive),
    );
    // Five in the first, five in the second.
    (1..=10).for_each(|player| game.connect(player));
    game.steps(5);
    game.say(1, &Go(1));
    game.steps(10);
    assert_eq!(game.coins()[&1].1, 0);
    let first = game.worlds.app(worlds[0].id).unwrap();
    assert_eq!(first.world().resource::<Count>().0, 1);
    // Into the third, and only one more than there is place for.
    (1..=6).for_each(|player| game.say(player, &Go(2)));
    game.steps(10);
    let third = game
        .coins()
        .values()
        .filter(|(_, world)| *world == 2)
        .count();
    assert_eq!(third, 5);
}

#[test]
fn a_world_without_bags_does_not_lose_them() {
    let mut game = Game::new(Conditions::default(), |number| number != 1);
    game.worlds.entry(|_, worlds| Some(worlds[0].id));
    game.connect(1);
    game.steps(5);
    let (coin, _) = game.coins()[&1];
    game.say(1, &Go(1));
    game.steps(10);
    assert_eq!(
        game.coins()[&1],
        (0, 1),
        "it is there, but nobody can see it"
    );
    game.say(1, &Go(2));
    game.steps(10);
    assert_eq!(game.coins()[&1], (coin, 2));
}

/// Which world has which coin, told by the worlds themselves at the moment it changes.
#[derive(Resource, Clone, Default)]
struct Ledger(Arc<Mutex<BTreeMap<u64, WorldNumber>>>);

fn came(it: On<Insert<Coin>>, coins: Query<&Coin>, ledger: Res<Ledger>, number: Res<Number>) {
    let coin = coins.get(it.entity).unwrap().0;
    let before = ledger.0.lock().unwrap().insert(coin, number.0);
    if before.is_some() {
        DOUBLES.fetch_add(1, Ordering::Relaxed);
    }
}

fn went(it: On<Remove<Coin>>, coins: Query<&Coin>, ledger: Res<Ledger>) {
    let coin = coins.get(it.entity).unwrap().0;
    ledger.0.lock().unwrap().remove(&coin);
}

/// A panic in a world would only end that world.
static DOUBLES: AtomicU64 = AtomicU64::new(0);

#[test]
fn it_is_the_same_on_many_threads_in_real_time() {
    let mut game = Game::new(BAD, |_| true);
    let Game { worlds, mint, .. } = &mut game;
    let ledger = Ledger::default();
    for world in worlds.list() {
        let app = worlds.app(world.id).unwrap();
        app.insert_resource(ledger.clone());
        app.world_mut().add_observer(came);
        app.world_mut().add_observer(went);
    }
    let mint = mint.clone();
    let end = Arc::new(AtomicU64::new(0));
    let is_over = end.clone();
    let mut network = std::mem::replace(&mut game.network, Rehearsal::new(BAD).0);
    let mut dice = 99_u64;
    let players = std::thread::spawn(move || {
        let mut clients = BTreeMap::<u64, App>::new();
        let mut roll = |sides: u64| {
            dice = dice
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695);
            (dice >> 33) % sides
        };
        for i in 0..2_000 {
            for player in 1..=9 {
                let what = roll(100);
                if !clients.contains_key(&player) || what == 16 {
                    if i < 1_900 || !clients.contains_key(&player) {
                        let mut client = app();
                        client.insert_resource(network.connect(PlayerId(player)));
                        clients.insert(player, client);
                    }
                } else if what < 15 && i < 1_900 {
                    let world = clients.get_mut(&player).unwrap().world_mut();
                    world.resource_mut::<ToServer>().send(&Go(roll(3) as u8));
                } else if what == 15 && i < 1_900 {
                    clients.remove(&player);
                }
            }
            network.step();
            clients
                .values_mut()
                .for_each(|client| drop(client.run_ticks(1)));
            std::thread::sleep(Duration::from_millis(2));
        }
        // Time for the last of them to arrive.
        std::thread::sleep(Duration::from_millis(500));
        end.store(1, Ordering::Relaxed);
        clients
    });
    let mut last = Vec::new();
    game.worlds.threads(4).run(|worlds| {
        if is_over.load(Ordering::Relaxed) == 1 {
            let list = worlds.list();
            if last.is_empty() {
                last = ledger.0.lock().unwrap().keys().copied().collect();
            }
            for world in &list {
                worlds.close(world.id, "the end");
            }
        }
    });
    players.join().unwrap();
    assert_eq!(DOUBLES.load(Ordering::Relaxed), 0);
    assert_eq!(mint.load(Ordering::Relaxed), 10, "nobody was new twice");
    assert_eq!(
        last,
        (1..=9).collect::<Vec<_>>(),
        "nobody has lost anything"
    );
}

#[test]
fn going_back_and_forth_does_not_allow_more_commands() {
    #[derive(Serialize, Deserialize)]
    struct Shout;
    #[derive(Resource, Clone, Default)]
    struct Heard(Arc<AtomicU64>);
    fn hear(mut shouts: MessageReader<FromPlayer<Shout>>, heard: Res<Heard>) {
        heard
            .0
            .fetch_add(shouts.read().count() as u64, Ordering::Relaxed);
    }
    let with_shouts = || {
        let mut app = app();
        // Two per second.
        app.command::<Shout>("test/shout", 1, 2);
        app
    };
    let heard = Heard::default();
    let (mut network, link) = Rehearsal::new(Conditions::default());
    let mut worlds = Worlds::new(link);
    let for_worlds = heard.clone();
    worlds.kind("place", 5, move || {
        let mut app = with_shouts();
        app.insert_resource(for_worlds.clone())
            .add_systems(FixedUpdate, (go, hear).after(ReplicationSet::Receive));
        app
    });
    worlds.open("place").unwrap();
    worlds.open("place").unwrap();
    let mut client = with_shouts();
    client.insert_resource(network.connect(PlayerId(1)));
    for i in 0..200 {
        let mut commands = client.world_mut().resource_mut::<ToServer>();
        commands.send(&Shout);
        commands.send(&Go((i / 8 % 2) as u8));
        network.step();
        worlds.step(TICK);
        client.run_ticks(1).unwrap();
    }
    // Ten seconds, and what it had at the start.
    let heard = heard.0.load(Ordering::Relaxed);
    assert!((15..=22).contains(&heard), "{heard}");
}
