//! A map of four regions. Players and monsters walk over the borders, and nobody notices.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use ae_gem_net::*;
use ae_gem_replication::*;
use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

const RATE: u32 = 20;
const SIGHT: f32 = 60.0;
const SPEED: f32 = 12.0;
const MONSTERS: u32 = 40;
/// Belongs to the third player.
const CHEST: u32 = 901;
/// Things that stand on both sides of all borders.
const STONES: u32 = 100;

#[derive(Component, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Walker;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Keys([f32; 2]);

impl Drive for Walker {
    type Input = Keys;
    type World = ();

    fn check(input: Keys) -> Keys {
        Keys(input.0.map(|v| {
            if v.is_finite() {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        }))
    }

    fn held(input: &Keys) -> Keys {
        input.clone()
    }

    fn step(&mut self, body: &mut Body, input: &Keys, _: &(), seconds: f32) {
        let way = Vec3::new(input.0[0], 0.0, input.0[1]).clamp_length_max(1.0);
        body.position = body.position + way * SPEED * seconds;
    }
}

/// Who it is, and a value that changes rarely.
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Name(u32, u32);

/// Where a monster goes. Only the server knows it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Course(f32, f32);

/// Only for its owner.
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Purse(u32);

#[derive(Resource, Clone, Default)]
struct Now(Arc<AtomicU32>);

#[derive(Resource)]
struct Bomb;

fn app() -> App {
    let mut app = App::new();
    app.preset(Preset {
        tick_rate: TickRate::new(RATE).unwrap(),
        ..Preset::mmorpg()
    });
    app.add_gem(WorldGem).add_gem(ReplicationGem);
    app.replicate::<Name>("test/name", 1)
        .replicate_with::<Purse>("test/purse", 1, Rules::to(To::Owner));
    app.drive::<Walker>("test/walker", 1);
    app
}

fn value(name: u32, now: u32) -> u32 {
    (now + 2_000 - name) / 200
}

fn change(now: Res<Now>, mut all: Query<&mut Name, Without<DrivenBy>>) {
    let now = now.0.load(Ordering::Relaxed);
    for mut name in &mut all {
        let new = Name(name.0, value(name.0, now));
        name.set_if_neq(new);
    }
}

fn roam(mut all: Query<(&mut Transform, &Sector, &mut Course)>) {
    for (mut transform, sector, mut course) in &mut all {
        let at = Position::new(*sector, transform.translation) - Position::default();
        if at.x.abs() > 80.0 {
            course.0 = -course.0.abs() * at.x.signum();
        }
        if at.z.abs() > 80.0 {
            course.1 = -course.1.abs() * at.z.signum();
        }
        transform.translation += Vec3::new(course.0, 0.0, course.1) / RATE as f32;
    }
}

type Newcomer = (Entity, &'static Player, Has<Crossed>);

fn welcome(new: Query<Newcomer, Added<Player>>, mut commands: Commands) {
    for (entity, player, has_crossed) in &new {
        if has_crossed {
            continue;
        }
        commands.entity(entity).insert(Viewpoint {
            position: Position::default(),
            radius: SIGHT,
        });
        commands.spawn((
            Replicated,
            Transform::at(Vec3::new(-30.0, 0.0, -20.0)),
            Walker,
            Name(1_000 + player.id.0 as u32, 0),
            Purse(500 + player.id.0 as u32),
            Owner(player.id),
            DrivenBy(player.client),
        ));
    }
}

fn watch(
    mut players: Query<(&Player, &mut Viewpoint)>,
    characters: Query<(&DrivenBy, &Sector, &Transform)>,
) {
    for (player, mut eye) in &mut players {
        let mut own = characters.iter().filter(|(by, ..)| by.0 == player.client);
        if let Some((_, sector, transform)) = own.next() {
            eye.position = Position::new(*sector, transform.translation);
        }
    }
}

fn explode(bomb: Option<Res<Bomb>>) {
    assert!(bomb.is_none(), "on purpose");
}

struct Game {
    network: Rehearsal,
    worlds: Worlds,
    regions: [WorldId; 4],
    clients: Vec<App>,
    now: Now,
    /// Of each client: which entity each name is.
    seen: Vec<BTreeMap<u32, (Entity, Vec3)>>,
}

impl Game {
    fn new(players: u64) -> Self {
        let (mut network, link) = Rehearsal::new(Conditions {
            delay: 1,
            jitter: 1,
            loss: 0.02,
        });
        let mut worlds = Worlds::new(link);
        // Everyone begins in the same one.
        worlds.entry(|_, open| open.first().map(|world| world.id));
        let now = Now::default();
        let map = Map::new(SIGHT);
        let middle = Position::default();
        let (west, east) = Area::EVERYWHERE.cut_x(middle);
        let ((a, b), (c, d)) = (west.cut_z(middle), east.cut_z(middle));
        let part = Duration::from_secs(1) / RATE / 4;
        let mut regions = Vec::new();
        for (i, (kind, area)) in [("a", a), ("b", b), ("c", c), ("d", d)]
            .into_iter()
            .enumerate()
        {
            let (map, now) = (map.clone(), now.clone());
            worlds.kind(kind, 100, move || {
                let mut app = app();
                app.crosses::<Course>("test/course", 1)
                    .insert_resource(Region::new(&map, area))
                    .insert_resource(now.clone())
                    .add_systems(
                        FixedUpdate,
                        (
                            (explode, welcome, change, roam)
                                .chain()
                                .after(ReplicationSet::Receive)
                                .before(ReplicationSet::Drive),
                            watch.after(ReplicationSet::Drive),
                        ),
                    );
                let world = app.world_mut();
                for n in 0..STONES {
                    let at = Vec3::new(
                        (n % 10) as f32 * 14.0 - 62.0,
                        0.0,
                        (n / 10) as f32 * 14.0 - 62.0,
                    );
                    if area.contains(Position::new(Sector::default(), at)) {
                        world.spawn((Replicated, Transform::at(at), Name(n, 0)));
                    }
                }
                for n in 0..MONSTERS {
                    let at = Vec3::new(
                        (n % 7) as f32 * 20.0 - 61.0,
                        0.0,
                        (n / 7) as f32 * 20.0 - 61.0,
                    );
                    if area.contains(Position::new(Sector::default(), at)) {
                        let turn = n as f32 * 2.4;
                        let course = Course(turn.cos() * 9.0, turn.sin() * 9.0);
                        let name = Name(200 + n, 0);
                        world.spawn((Replicated, Transform::at(at), name, course, Roams));
                    }
                }
                if i == 2 {
                    // The third player sees what is in it from the other side of a border.
                    let at = Transform::at(Vec3::new(10.0, 0.0, -20.0));
                    let owner = Owner(PlayerId(2));
                    world.spawn((Replicated, at, Name(CHEST, 0), Purse(9), owner));
                }
                if i == 3 {
                    // There is one score on the map.
                    world.spawn((Replicated, Name(900, 0)));
                }
                app
            });
            regions.push(worlds.open(kind).unwrap());
            // They tick at different moments.
            worlds.step(part);
        }
        let clients = (0..players).map(|i| {
            let mut client = app();
            client.insert_resource(ClientSettings { smooth: false });
            client.insert_resource(network.connect(PlayerId(i)));
            client
        });
        let clients: Vec<_> = clients.collect();
        let mut game = Self {
            network,
            worlds,
            regions: regions.try_into().unwrap(),
            seen: vec![BTreeMap::new(); clients.len()],
            clients,
            now,
        };
        (0..3 * RATE).for_each(|_| game.step());
        game
    }

    fn step(&mut self) {
        self.now.0.fetch_add(1, Ordering::Relaxed);
        self.network.step();
        for _ in 0..4 {
            self.worlds.step(Duration::from_secs(1) / RATE / 4);
        }
        for client in &mut self.clients {
            client.run_ticks(1).unwrap();
        }
    }

    fn walk(&mut self, client: usize, to: [f32; 2]) {
        let world = self.clients[client].world_mut();
        world.resource_mut::<Pilot<Walker>>().input = Keys(to);
    }

    /// Everything that is really there, by name, and in which region. Never twice.
    fn truth(&mut self) -> BTreeMap<u32, (usize, Option<Vec3>, u32)> {
        let mut all = BTreeMap::new();
        for (i, id) in self.regions.into_iter().enumerate() {
            let Some(app) = self.worlds.app(id) else {
                continue;
            };
            let world = app.world_mut();
            let mut named = world.query::<(&Name, Option<(&Sector, &Transform)>)>();
            for (name, at) in named.iter(world) {
                let at = at.map(|(sector, transform)| {
                    Position::new(*sector, transform.translation) - Position::default()
                });
                let old = all.insert(name.0, (i, at, name.1));
                assert!(old.is_none(), "{name:?} is in {i} and {old:?}");
            }
        }
        all
    }

    fn sight(&mut self, client: usize) -> BTreeMap<u32, (Entity, Vec3, u32, Option<u32>)> {
        let world = self.clients[client].world_mut();
        let mut all =
            world.query::<(Entity, &Name, Option<(&Sector, &Transform)>, Option<&Purse>)>();
        let all = all.iter(world).map(|(entity, name, at, purse)| {
            let at = at.map_or(Vec3::ZERO, |(sector, transform)| {
                Position::new(*sector, transform.translation) - Position::default()
            });
            (name.0, (entity, at, name.1, purse.map(|purse| purse.0)))
        });
        all.collect()
    }

    /// What each client sees is there without a gap, moves without a jump, and is right.
    fn check(&mut self, tick: u32) {
        let truth = self.truth();
        for i in 0..self.clients.len() {
            let seen = self.sight(i);
            let own = 1_000 + i as u32;
            let Some(&(_, Some(eye), _)) = truth.get(&own) else {
                // On its way, for a tick.
                continue;
            };
            for (name, &(region, at, _)) in &truth {
                let far = at.map_or(0.0, |at| at.distance(eye));
                let old = self.seen[i].get(name);
                let Some(now) = seen.get(name) else {
                    assert!(
                        far > SIGHT - 8.0,
                        "tick {tick}, client {i}: {name} in region {region} is {far} m away and not seen"
                    );
                    continue;
                };
                let is_own = *name == own || (*name == CHEST && i == 2);
                let hides = now.3.is_some() == is_own;
                assert!(hides, "client {i} sees the purse of {name}: {:?}", now.3);
                if let Some(old) = old.filter(|_| far < SIGHT) {
                    assert_eq!(old.0, now.0, "tick {tick}, client {i}: {name} is another");
                    let way = old.1.distance(now.1);
                    assert!(way < 6.0, "tick {tick}, client {i}: {name} jumps {way} m");
                }
                if let Some(at) = at.filter(|_| far < SIGHT) {
                    let late = at.distance(now.1);
                    assert!(
                        late < 12.0,
                        "tick {tick}, client {i}: {name} is {late} m off"
                    );
                }
            }
            self.seen[i] = seen
                .into_iter()
                .map(|(name, (entity, at, ..))| (name, (entity, at)))
                .collect();
        }
    }
}

#[test]
fn nobody_notices_the_borders_of_a_map() {
    let mut game = Game::new(3);
    let mut borders = [0; 3];
    let mut wandered = 0;
    let mut last: BTreeMap<u32, usize> = BTreeMap::new();
    for tick in 0..90 * RATE {
        // One walks in circles around the corner of all four, one to and fro over a border,
        // and one watches.
        let turn = tick as f32 / RATE as f32 * 0.4;
        game.walk(0, [turn.cos(), turn.sin()]);
        let side = if (tick / 100).is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        game.walk(1, [side, 0.0]);
        game.step();
        game.check(tick);
        let truth = game.truth();
        for (name, (region, ..)) in &truth {
            if last
                .insert(*name, *region)
                .is_some_and(|old| old != *region)
            {
                match name {
                    1_000..=1_002 => borders[*name as usize - 1_000] += 1,
                    _ => wandered += 1,
                }
            }
        }
        // One can be on its way for a tick.
        let missing = (STONES + MONSTERS + 2 + 3) as usize - truth.len();
        assert!(missing <= 4, "tick {tick}: {missing} are nowhere");
    }
    println!("players crossed {borders:?} times, monsters {wandered} times");
    assert!(borders[0] >= 8 && borders[1] >= 8 && wandered > 50);
    // All values are right in the end.
    (0..RATE).for_each(|_| game.step());
    let truth = game.truth();
    assert_eq!(truth.len() as u32, STONES + MONSTERS + 2 + 3);
    let now = game.now.0.load(Ordering::Relaxed);
    for i in 0..3 {
        for (name, (.., seen, _)) in game.sight(i) {
            let real = truth[&name].2;
            let is_new = name < 1_000 && value(name, now - 10) != real;
            assert!(
                seen == real || is_new,
                "client {i}, {name}: {seen}, not {real}"
            );
        }
    }
}

#[test]
fn what_a_region_had_goes_when_it_stops() {
    let mut game = Game::new(1);
    let gone = game.regions[2];
    let stones = |game: &mut Game| {
        let seen = game.sight(0).into_values();
        seen.filter(|(_, at, ..)| at.x > 0.0 && at.z < 0.0).count()
    };
    assert!(stones(&mut game) > 5, "it sees over the border");
    let world = game.worlds.app(gone).unwrap().world_mut();
    world.insert_resource(Bomb);
    (0..RATE / 2).for_each(|_| game.step());
    let left = stones(&mut game);
    assert!(
        left <= 4,
        "{left} are still there, and a few can have come over"
    );
    // The border to nowhere holds, and the player stays.
    game.walk(0, [1.0, 0.0]);
    (0..6 * RATE).for_each(|_| game.step());
    let own = game.truth()[&1_000];
    assert_eq!(own.0, 0);
}

/// As on a real server: each region on any thread, at its own moments, in real time.
#[test]
fn nor_when_regions_run_side_by_side() {
    let game = Game::new(3);
    let Game {
        mut network,
        mut worlds,
        mut clients,
        now,
        ..
    } = game;
    let is_over = Arc::new(AtomicU32::new(0));
    let stop = is_over.clone();
    let players = std::thread::spawn(move || {
        // Also when a check fails.
        struct Stop(Arc<AtomicU32>);
        impl Drop for Stop {
            fn drop(&mut self) {
                self.0.store(1, Ordering::Relaxed);
            }
        }
        let _stop = Stop(stop);
        let start = std::time::Instant::now();
        let mut before: Vec<BTreeMap<u32, Entity>> = vec![BTreeMap::new(); clients.len()];
        let mut turns = 0;
        for tick in 0..10 * RATE {
            now.0.fetch_add(1, Ordering::Relaxed);
            network.step();
            for (i, client) in clients.iter_mut().enumerate() {
                // To and fro over a border, and one at rest.
                let side = if (tick / 60).is_multiple_of(2) {
                    1.0
                } else {
                    -1.0
                };
                let way = [[side, 0.0], [0.0, side], [0.0, 0.0]][i];
                client.world_mut().resource_mut::<Pilot<Walker>>().input = Keys(way);
                client.run_ticks(1).unwrap();
                let own = client.world().resource::<Pilot<Walker>>().body().position;
                let world = client.world_mut();
                let mut all = world.query::<(Entity, &Name, &Sector, &Transform)>();
                let mut seen = BTreeMap::new();
                for (entity, name, sector, transform) in all.iter(world) {
                    let at = Position::new(*sector, transform.translation);
                    assert_eq!(seen.insert(name.0, entity), None, "{name:?} is there twice");
                    let is_near = (at - own).length() < SIGHT - 15.0;
                    if let Some(old) = before[i].get(&name.0).filter(|_| is_near) {
                        assert_eq!(*old, entity, "tick {tick}, client {i}: {name:?} is another");
                    }
                }
                for n in 0..STONES {
                    let at = Vec3::new((n % 10) as f32, 0.0, (n / 10) as f32) * 14.0;
                    let at = Position::default() + (at - Vec3::new(62.0, 0.0, 62.0));
                    let far = (at - own).length();
                    let is_right = far > SIGHT - 15.0 || seen.contains_key(&n);
                    assert!(
                        is_right,
                        "tick {tick}, client {i}: {n} is {far} m away and not seen"
                    );
                }
                assert!(seen.contains_key(&(1_000 + i as u32)), "its own character");
                before[i] = seen;
            }
            turns += 1;
            let next = Duration::from_secs(1) / RATE * turns;
            std::thread::sleep(next.saturating_sub(start.elapsed()));
        }
    });
    worlds.run(|worlds| {
        if is_over.load(Ordering::Relaxed) == 1 {
            worlds.close_all("the test is over");
        }
    });
    players.join().unwrap();
}
