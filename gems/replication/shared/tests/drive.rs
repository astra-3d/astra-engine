//! A player walks ahead of the server, through a bad network.

use std::time::Duration;

use ae_gem_net::{ClientLink, Conditions, PlayerId, Rehearsal};
use ae_gem_replication::*;
use astra_engine::app::TickPace;
use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

const SPEED: f32 = 5.0;

#[derive(Component, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Walker {
    fall: f32,
    jumps: u32,
}

/// A client of ours only sends sensible numbers, but one that is modified does not.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Keys {
    way: [f32; 2],
    jump: bool,
}

/// Nobody gets past this, and only the server knows where it is.
#[derive(Resource)]
struct Wall(f32);

impl Drive for Walker {
    type Input = Keys;
    type World = Option<Res<'static, Wall>>;

    fn check(input: Keys) -> Keys {
        let way = input.way.map(|v| {
            if v.is_finite() {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        });
        Keys { way, ..input }
    }

    fn held(input: &Keys) -> Keys {
        Keys {
            jump: false,
            ..input.clone()
        }
    }

    fn step(&mut self, body: &mut Body, input: &Keys, wall: &Option<Res<Wall>>, seconds: f32) {
        let way = Vec3::new(input.way[0], 0.0, input.way[1]).clamp_length_max(1.0);
        let height = body.position.local.y;
        self.fall = if height > 0.0 {
            self.fall - 9.81 * seconds
        } else {
            0.0
        };
        if input.jump && height <= 0.0 {
            self.fall = 4.0;
            self.jumps += 1;
        }
        let way = (way * SPEED + Vec3::Y * self.fall) * seconds;
        body.position = body.position + way;
        body.position.local.y = body.position.local.y.max(0.0);
        if let Some(wall) = wall {
            let x = (body.position - Position::default()).x;
            body.position = body.position + Vec3::NEG_X * (x - wall.0).max(0.0);
        }
    }
}

struct Game {
    network: Rehearsal,
    server: App,
    clients: Vec<App>,
    hero: Entity,
}

fn app(rate: u32) -> App {
    let mut app = App::new();
    app.preset(Preset {
        tick_rate: TickRate::new(rate).unwrap(),
        ..Preset::mmorpg()
    });
    app.add_gem(WorldGem).add_gem(ReplicationGem);
    app.drive::<Walker>("test/walker", 1);
    app
}

fn welcome(new: Query<Entity, Added<Player>>, mut commands: Commands) {
    for player in &new {
        commands.entity(player).insert(Viewpoint {
            position: Position::default(),
            radius: f32::INFINITY,
        });
    }
}

fn ticks_ms(ms: u32, rate: u32) -> u32 {
    (ms * rate).div_ceil(1_000)
}

/// 100 ms each way, some of it uneven, and 2% loss.
fn bad(rate: u32) -> Conditions {
    Conditions {
        delay: ticks_ms(80, rate),
        jitter: ticks_ms(20, rate),
        loss: 0.02,
    }
}

impl Game {
    /// The first of two clients walks.
    fn new(rate: u32, conditions: Conditions) -> Self {
        let (mut network, link) = Rehearsal::new(conditions);
        network.set_step(TickRate::new(rate).unwrap().period());
        let mut server = app(rate);
        server
            .insert_resource(link)
            .add_systems(FixedUpdate, welcome.after(ReplicationSet::Receive));
        let clients = (0..2).map(|i| {
            let mut client = app(rate);
            client.insert_resource(network.connect(PlayerId(i)));
            client
        });
        let clients = clients.collect();
        let hero = server.world_mut().spawn((Replicated, Transform::IDENTITY));
        let hero = hero.id();
        let mut game = Self {
            network,
            server,
            clients,
            hero,
        };
        game.server
            .world_mut()
            .entity_mut(hero)
            .insert(Walker::default());
        game.steps(1);
        game.give_to(0);
        game.steps(2 * rate);
        game
    }

    fn give_to(&mut self, player: u64) {
        let world = self.server.world_mut();
        let mut players = world.query::<&Player>();
        let player = players.iter(world).find(|p| p.id == PlayerId(player));
        let client = player.unwrap().client;
        world.entity_mut(self.hero).insert(DrivenBy(client));
    }

    fn step(&mut self) {
        self.server.run_ticks(1).unwrap();
        self.network.step();
        for client in &mut self.clients {
            client.run_ticks(1).unwrap();
        }
    }

    fn steps(&mut self, count: u32) {
        (0..count).for_each(|_| self.step());
    }

    fn pilot(&mut self) -> Mut<'_, Pilot<Walker>> {
        self.clients[0].world_mut().resource_mut::<Pilot<Walker>>()
    }

    fn on_server(&self) -> (Vec3, Walker) {
        let hero = self.server.world().entity(self.hero);
        let at = Position {
            sector: *hero.get::<Sector>().unwrap(),
            local: hero.get::<Transform>().unwrap().translation,
        };
        let state = hero.get::<Walker>().unwrap().clone();
        (at - Position::default(), state)
    }

    /// As a client shows it.
    fn shown(&mut self, client: usize) -> Vec3 {
        let world = self.clients[client].world_mut();
        let mut all = world.query::<(&Sector, &Transform)>();
        let (sector, transform) = all.single(world).unwrap();
        Position::new(*sector, transform.translation) - Position::default()
    }
}

#[test]
fn a_character_reacts_at_once_and_agrees_with_the_server() {
    for rate in [20, 60] {
        let mut game = Game::new(rate, bad(rate));
        let step = SPEED / rate as f32;
        let mut corrections = Vec::new();
        let mut last = game.shown(0);
        for tick in 0..10 * rate {
            // A curve, with jumps, over the edge of a sector.
            let turn = tick as f32 / rate as f32 * 0.3;
            let mut pilot = game.pilot();
            pilot.input.way = [turn.cos(), turn.sin()];
            pilot.input.jump |= tick % rate == 0;
            game.step();
            let now = game.shown(0);
            let way = now - last;
            let flat = way.x.hypot(way.z) / step;
            if tick == 0 {
                assert!(flat > 0.95, "it walks in the very first tick: {flat}");
            }
            assert!(
                (0.5..1.5).contains(&flat),
                "{rate} Hz, tick {tick}: {flat} steps"
            );
            last = now;
            corrections.push(game.pilot().last_correction());
        }
        corrections.sort_unstable_by(f32::total_cmp);
        let worst = corrections[corrections.len() * 98 / 100];
        assert!(worst < 0.001, "98% need no correction, but {worst}");
        let lead = game.pilot().lead();
        println!(
            "{rate} Hz: {lead} ticks repeated, largest correction {:?}",
            corrections.last()
        );
        assert!(lead < rate / 2, "{lead}");

        game.pilot().input = Keys::default();
        game.steps(2 * rate);
        let (at, state) = game.on_server();
        assert!((game.shown(0) - at).length() < 0.001);
        assert!((game.shown(1) - at).length() < 0.02, "others see it too");
        assert!(at.length() > 10.0);
        assert!((9..=10).contains(&state.jumps), "{} jumps", state.jumps);
    }
}

#[test]
fn the_server_is_right_and_the_eye_does_not_notice_much() {
    let mut game = Game::new(60, bad(60));
    game.server.world_mut().insert_resource(Wall(4.0));
    game.pilot().input.way = [1.0, 0.0];
    let mut last = 0.0;
    let mut corrected = 0.0_f32;
    for _ in 0..180 {
        game.step();
        corrected = corrected.max(game.pilot().last_correction());
        let x = game.shown(0).x;
        assert!((x - last).abs() < 0.25, "from {last} to {x}");
        last = x;
    }
    assert!(corrected > 0.05, "the server has stopped it: {corrected}");
    // It keeps pressing against the wall, which it does not see, by what it is ahead.
    assert!(last < 4.0 + SPEED * 0.4, "{last}");
    game.pilot().input.way = [0.0, 0.0];
    game.steps(60);
    assert!((game.shown(0).x - 4.0).abs() < 0.001, "{}", game.shown(0).x);
}

#[test]
fn someone_who_cheats_is_not_faster() {
    let far = |cheat: fn(&mut Game, u32)| {
        let mut game = Game::new(
            20,
            Conditions {
                delay: 2,
                ..Conditions::default()
            },
        );
        let start = game.on_server().0;
        for tick in 0..200 {
            game.pilot().input.way = [1.0, 0.0];
            cheat(&mut game, tick);
            game.step();
        }
        (game.on_server().0 - start).length()
    };
    let honest = far(|_, _| {});
    // The first of its inputs are still under way.
    assert!((honest - 10.0 * SPEED).abs() < 2.0, "{honest}");
    let limit = 10.0 * SPEED + 0.01;

    // Runs its own world three times as fast.
    let faster = far(|game, _| {
        game.clients[0].run_ticks(2).unwrap();
    });
    assert!(faster <= limit, "{faster}");
    // Says nothing for a while and then everything at once.
    let silent = far(|game, tick| {
        let is_silent = tick % 20 < 15;
        let delay = if is_silent { 15 - tick % 20 } else { 0 } + 2;
        game.network.set_conditions(Conditions {
            delay,
            ..Conditions::default()
        });
    });
    assert!(silent <= limit, "{silent}");
    // Sends numbers that are far too large, or none.
    let large = far(|game, tick| {
        game.pilot().input.way = [[1e30, f32::NAN], [f32::INFINITY, 1e9]][tick as usize % 2];
    });
    assert!(large <= limit, "{large}");
}

#[test]
fn damaged_and_impossible_inputs_break_nothing() {
    let mut game = Game::new(20, Conditions::default());
    let start = game.on_server().0;
    let now = game.server.world().resource::<TickTime>().tick as u32;
    let mut state = 5_u32;
    let mut noise = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 24) as u8
    };
    // All sent by the second client, who moves nothing, and then by the first.
    for client in [1, 0] {
        for i in 0..2_000_u32 {
            // What a real one begins with: confirmations, the type, and a tick.
            let mut bytes = vec![0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
            let tick = [now, u32::MAX, 0, now + i][i as usize % 4];
            bytes.extend(tick.to_le_bytes());
            bytes.push(noise() % 12);
            bytes.extend((0..noise() % 60).map(|_| noise()));
            if i % 5 == 0 {
                bytes.truncate(noise() as usize % bytes.len());
            }
            let link = game.clients[client].world().resource::<ClientLink>();
            let _ = link.send_datagram(bytes.into());
            if i % 10 == 0 {
                game.server.run_ticks(1).unwrap();
                game.network.step();
            }
        }
    }
    let (at, _) = game.on_server();
    // 400 ticks have passed, of which at most each was a step.
    assert!(
        at.is_finite() && (at - start).length() <= 400.0 * SPEED / 20.0 + 1.0,
        "{at}"
    );
    let world = game.server.world_mut();
    let left = world.query::<&Player>().iter(world).count();
    assert!(left < 2, "those that send garbage are gone");
}

#[test]
fn the_wheel_can_change_hands() {
    let mut game = Game::new(20, bad(20));
    game.pilot().input.way = [1.0, 0.0];
    game.steps(40);
    let is_driven = |game: &mut Game, client: usize| {
        let world = game.clients[client].world_mut();
        world.query::<&Driven>().iter(world).count() == 1
    };
    assert!(is_driven(&mut game, 0) && !is_driven(&mut game, 1));
    game.give_to(1);
    game.steps(40);
    assert!(!is_driven(&mut game, 0) && is_driven(&mut game, 1));
    let before = game.on_server().0;
    game.steps(20);
    let after = game.on_server().0;
    assert_eq!(before, after, "the first cannot move it any more");
    assert!((game.shown(0) - after).length() < 0.02, "but still sees it");
    // And for nobody.
    game.server
        .world_mut()
        .entity_mut(game.hero)
        .remove::<DrivenBy>();
    game.steps(40);
    assert!(!is_driven(&mut game, 0) && !is_driven(&mut game, 1));
    // The server moves it itself, and both see that.
    let mut hero = game.server.world_mut().entity_mut(game.hero);
    hero.insert(Transform::at(Vec3::new(30.0, 0.0, 9.0)));
    game.steps(80);
    for client in [0, 1] {
        assert!((game.shown(client) - Vec3::new(30.0, 0.0, 9.0)).length() < 0.02);
    }
}

#[test]
fn a_client_keeps_in_step_with_a_server_that_runs_at_another_speed() {
    // The clock of this machine is 2% too slow, so its inputs would come later and later.
    let mut game = Game::new(20, bad(20));
    let tick = Duration::from_millis(50);
    game.pilot().input.way = [1.0, 0.0];
    let mut last = game.shown(0).x;
    let mut stops = 0;
    for i in 0..2_400 {
        game.server.run_ticks(1).unwrap();
        game.network.step();
        game.clients[0].frame(tick.mul_f32(0.98));
        let x = game.shown(0).x;
        assert!(x - last < 0.25 * 2.6, "from {last} to {x}");
        stops += u32::from(i > 200 && x - last < 0.01);
        last = x;
    }
    // Now and then a frame has no tick, because time is slower.
    assert!(stops < 60, "{stops}");
    let pace = game.clients[0].world().resource::<TickPace>().0;
    assert!((1.0..=1.05).contains(&pace), "{pace}");
    let lead = game.pilot().lead();
    assert!((4..14).contains(&lead), "{lead}");
    let walked = game.on_server().0.x;
    assert!(
        walked > 2_400.0 * 0.25 * 0.98,
        "few inputs were late: {walked}"
    );
}
