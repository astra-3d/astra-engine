//! Many worlds behind one server.

use std::time::Duration;

use ae_gem_net::*;
use astra_engine::prelude::*;

const TICK: Duration = Duration::from_millis(50);

/// What a world has been told.
#[derive(Resource, Debug, Default)]
struct Told(Vec<String>);

/// Something that a client says. `boom` and `bye` have consequences.
fn listen(mut link: ResMut<ServerLink>, mut told: ResMut<Told>, mut exit: ResMut<ExitRequest>) {
    while let Some(event) = link.receive() {
        told.0.push(match event {
            ServerEvent::Joined(_, player, _) => format!("+{}", player.0),
            ServerEvent::Left(..) => "-".into(),
            ServerEvent::Datagram(..) => "datagram".into(),
            ServerEvent::Leaving(..) | ServerEvent::Refused(..) => unreachable!(),
            ServerEvent::Message(client, bytes) => {
                let text = String::from_utf8(bytes.to_vec()).unwrap();
                match text.as_str() {
                    "boom" => panic!("on purpose"),
                    "bye" => exit.exit(AppExit::Success),
                    _ => link.send(client, bytes).unwrap(),
                }
                text
            }
        });
    }
}

/// Panics on another thread than the one of the world.
fn listen_side_by_side(link: ResMut<ServerLink>, numbers: Query<&Number>) {
    let count = link.clients().count();
    numbers.par_iter().for_each(|number| {
        assert!(number.0 != 300 || count == 0, "on purpose");
    });
}

#[derive(Component)]
struct Number(u32);

fn room() -> App {
    let mut app = App::new();
    app.set_tick_rate(TickRate::new(20).unwrap());
    app.init_resource::<Told>().add_systems(FixedUpdate, listen);
    app
}

struct Game {
    network: Rehearsal,
    worlds: Worlds,
}

impl Game {
    /// Rooms for two.
    fn new() -> Self {
        let (network, link) = Rehearsal::new(Conditions::default());
        let mut worlds = Worlds::new(link);
        worlds.kind("room", 2, room);
        Self { network, worlds }
    }

    fn steps(&mut self, count: u32) {
        for _ in 0..count {
            self.network.step();
            self.worlds.step(TICK);
        }
    }

    fn told(&mut self, world: WorldId) -> String {
        let app = self.worlds.app(world).unwrap();
        app.world().resource::<Told>().0.join(" ")
    }

    fn ticks(&mut self, world: WorldId) -> u64 {
        let app = self.worlds.app(world).unwrap();
        app.world().resource::<TickTime>().tick
    }

    fn players(&self) -> Vec<usize> {
        self.worlds
            .list()
            .iter()
            .map(|world| world.players)
            .collect()
    }
}

fn say(link: &ClientLink, text: &'static str) {
    link.send(Bytes::from_static(text.as_bytes())).unwrap();
}

/// Why it ended, if it did.
fn closed(link: &mut ClientLink) -> Option<String> {
    std::iter::from_fn(|| link.receive()).find_map(|event| match event {
        ClientEvent::Closed(reason) => Some(reason),
        _ => None,
    })
}

#[test]
fn each_world_only_hears_its_own_players() {
    let mut game = Game::new();
    let a = game.worlds.open("room").unwrap();
    let b = game.worlds.open("room").unwrap();
    let mut links: Vec<_> = (1..=5).map(|i| game.network.connect(PlayerId(i))).collect();
    game.steps(2);
    say(&links[0], "one");
    say(&links[3], "four");
    game.steps(2);
    assert_eq!(game.told(a), "+1 +2 one");
    assert_eq!(game.told(b), "+3 +4 four");
    assert_eq!(game.players(), [2, 2]);
    assert_eq!(closed(&mut links[4]).unwrap(), "there is no place left");
    let heard = std::iter::from_fn(|| links[0].receive());
    let heard = heard
        .filter(|e| matches!(e, ClientEvent::Message(_)))
        .count();
    assert_eq!(heard, 1, "answers come back");
}

#[test]
fn a_panic_ends_one_world_and_no_other() {
    let mut game = Game::new();
    let a = game.worlds.open("room").unwrap();
    let b = game.worlds.open("room").unwrap();
    let mut links: Vec<_> = (1..=3).map(|i| game.network.connect(PlayerId(i))).collect();
    game.steps(2);
    say(&links[0], "boom");
    game.steps(10);
    assert!(game.worlds.app(a).is_none());
    for link in &mut links[..2] {
        assert!(closed(link).unwrap().contains("because of an error"));
    }
    assert_eq!(game.ticks(b), 12, "it has not missed a tick");
    say(&links[2], "still here");
    game.steps(1);
    // Those from the other come back, and find the one that is left.
    let _again = game.network.connect(PlayerId(1));
    game.steps(2);
    assert_eq!(game.told(b), "+3 still here +1");
}

#[test]
fn a_panic_on_another_thread_is_caught_too() {
    let mut game = Game::new();
    game.worlds.kind("wide", 9, || {
        let mut app = room();
        app.world_mut().spawn_batch((0..5_000).map(Number));
        app.add_systems(FixedUpdate, listen_side_by_side.after(listen));
        app
    });
    let wide = game.worlds.open("wide").unwrap();
    let room = game.worlds.open("room").unwrap();
    game.steps(3);
    assert!(game.worlds.app(wide).is_some());
    let mut link = game.network.connect(PlayerId(1));
    game.steps(3);
    assert!(game.worlds.app(wide).is_none());
    assert!(closed(&mut link).is_some());
    assert_eq!(game.ticks(room), 6);
}

#[test]
fn a_player_is_only_there_once() {
    let mut game = Game::new();
    let a = game.worlds.open("room").unwrap();
    let b = game.worlds.open("room").unwrap();
    // The second connection would have a place in the other.
    game.worlds
        .entry(|_, worlds| worlds.iter().min_by_key(|w| w.players).map(|w| w.id));
    let mut first = game.network.connect(PlayerId(7));
    game.steps(1);
    say(&first, "late");
    let second = game.network.connect(PlayerId(7));
    game.steps(2);
    say(&second, "new");
    game.steps(2);
    assert_eq!(game.told(a), "+7 - +7 new", "it left before it came back");
    assert_eq!(game.told(b), "");
    assert!(closed(&mut first).unwrap().contains("connected again"));
    assert_eq!(game.players(), [1, 0]);
}

#[test]
fn a_place_is_kept_for_a_while() {
    for (keep, expected) in [(Duration::from_secs(60), [2, 0]), (Duration::ZERO, [1, 1])] {
        let mut game = Game::new();
        game.worlds.keep_places(keep);
        let a = game.worlds.open("room").unwrap();
        let _friend = game.network.connect(PlayerId(1));
        let lost = game.network.connect(PlayerId(2));
        game.steps(1);
        drop(lost);
        game.steps(2);
        assert_eq!(game.told(a), "+1 +2 -");
        let b = game.worlds.open("room").unwrap();
        // The newest that has a place, unless a place was kept.
        game.worlds
            .entry(|_, worlds| worlds.last().map(|world| world.id));
        let _back = game.network.connect(PlayerId(2));
        game.steps(1);
        assert_eq!(game.players(), expected);
        assert_eq!(game.told(b).is_empty(), keep > Duration::ZERO);
    }
}

#[test]
fn rooms_come_and_go() {
    let mut game = Game::new();
    let town = game.worlds.open("room").unwrap();
    for _ in 0..1_000 {
        let room = game.worlds.open("room").unwrap();
        game.worlds.step(TICK);
        assert!(game.worlds.close(room, "over") && !game.worlds.close(room, "over"));
    }
    assert_eq!(game.worlds.list().len(), 1);
    assert_eq!(game.ticks(town), 1_000);
    // And one that closes itself.
    let mut link = game.network.connect(PlayerId(1));
    game.steps(1);
    say(&link, "bye");
    game.steps(2);
    assert!(game.worlds.list().is_empty());
    assert_eq!(closed(&mut link).unwrap(), "the world has closed");
}

#[test]
fn a_world_that_does_not_fit_is_not_opened() {
    let mut game = Game::new();
    game.worlds
        .kind("fast", 2, || {
            let mut app = room();
            app.set_tick_rate(TickRate::new(60).unwrap());
            app
        })
        .kind("broken", 2, || panic!("on purpose"));
    let room = game.worlds.open("room").unwrap();
    assert!(matches!(game.worlds.open("fast"), Err(OpenError::TickRate)));
    assert!(matches!(
        game.worlds.open("broken"),
        Err(OpenError::Broken(_))
    ));
    assert!(matches!(
        game.worlds.open("none"),
        Err(OpenError::Unknown("none"))
    ));
    game.steps(1);
    assert_eq!(game.ticks(room), 1);
}

#[test]
fn a_slow_world_does_not_hold_up_the_others() {
    let mut game = Game::new();
    game.worlds.kind("stuck", 2, || {
        let mut app = room();
        app.add_systems(FixedUpdate, |time: Res<TickTime>| {
            if time.tick == 2 {
                std::thread::sleep(Duration::from_millis(1_500));
            }
        });
        app
    });
    let quick = game.worlds.open("room").unwrap();
    let stuck = game.worlds.open("stuck").unwrap();
    let start = std::time::Instant::now();
    let mut ticks = 0;
    game.worlds.threads(2).run(|worlds| {
        if let Some(app) = worlds.app(quick) {
            ticks = app.world().resource::<TickTime>().tick;
        }
        if start.elapsed() > Duration::from_secs(1) {
            // The one that is stuck closes when it can.
            worlds.close(quick, "the end");
            worlds.close(stuck, "the end");
        }
    });
    assert!(start.elapsed() > Duration::from_millis(1_500));
    // About 20 in that second, also on a machine that is busy.
    assert!((12..=21).contains(&ticks), "{ticks}");
}

#[test]
fn rooms_open_and_break_while_others_run() {
    let mut game = Game::new();
    game.worlds.kind("hall", 9, || {
        let mut app = room();
        app.add_systems(FixedUpdate, |time: Res<TickTime>, link: Res<ServerLink>| {
            if time.tick <= 5 {
                link.open(["room", "bad", "broken", "none"][time.tick as usize % 4]);
            }
        });
        app
    });
    game.worlds.kind("broken", 9, || panic!("on purpose"));
    game.worlds.kind("bad", 9, || {
        let mut app = room();
        app.add_systems(FixedUpdate, |time: Res<TickTime>| {
            assert!(time.tick < 3, "on purpose");
        });
        app
    });
    let hall = game.worlds.open("hall").unwrap();
    let start = std::time::Instant::now();
    let mut left = Vec::new();
    game.worlds.run(|worlds| {
        if start.elapsed() > Duration::from_secs(1) {
            let list = worlds.list();
            if left.is_empty() {
                left = list.iter().map(|world| world.kind).collect();
            }
            for world in &list {
                worlds.close(world.id, "the end");
            }
        }
    });
    assert_eq!(left, ["hall", "room"]);
    assert!(!game.worlds.close(hall, "again"));
}
