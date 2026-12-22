//! Simulated players who go from world to world, over real connections.
//!
//! ```sh
//! cargo run --release -p stroll-server
//! cargo run --release -p stroll-bots -- --players 300 --seconds 60
//! ```
//!
//! One third walks over the border between the regions of the town, one third fetches gold
//! from the rooms, and the others walk around. Each one fails if it loses gold, its character
//! or its connection.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use ae_gem_net::{ClientConfig, ClientLink, Congestion};
use ae_gem_replication::{ClientSettings, Known, Pilot};
use astra_engine::prelude::*;
use stroll_shared::{
    BORDER, CERTIFICATE, Gold, Place, SERVER_NAME, Shown, Walker, app, argument, protocol,
};

/// Players do not clash with people, who have small numbers.
const FIRST: u64 = 1_000;

struct Bot {
    app: App,
    number: u64,
    last_tick: u32,
    /// Ticks in which nothing came, now and at most.
    waited: u32,
    longest_wait: u32,
    /// Ticks without a character, now and at most.
    alone: u32,
    longest_alone: u32,
    place: Option<Place>,
    /// On which side of the border it was.
    is_east: bool,
    gold: u32,
    /// Ticks since it saw gold in a room.
    searched: u32,
    moves: u32,
    borders: u32,
    lost_gold: u32,
    corrections: Vec<f32>,
}

impl Bot {
    fn new(app: App, number: u64) -> Self {
        Self {
            app,
            number,
            last_tick: 0,
            waited: 0,
            longest_wait: 0,
            alone: 0,
            longest_alone: 0,
            place: None,
            is_east: false,
            gold: 0,
            searched: 0,
            moves: 0,
            borders: 0,
            lost_gold: 0,
            corrections: Vec::new(),
        }
    }

    fn step(&mut self, tick: u64, is_measuring: bool) {
        self.app.run_ticks(1).expect("the application has started");
        let world = self.app.world_mut();
        // Another world can count from another number.
        let newest = world.resource::<Known>().server_tick();
        self.waited = if newest == self.last_tick {
            self.waited + 1
        } else {
            0
        };
        self.last_tick = newest;
        let place = world.query::<&Place>().iter(world).next().copied();
        let pilot = world.resource::<Pilot<Walker>>();
        let (own, correction) = (pilot.entity(), pilot.last_correction());
        let at = pilot.body().position - Position::default();
        self.alone = if own.is_some() { 0 } else { self.alone + 1 };
        if is_measuring {
            self.longest_wait = self.longest_wait.max(self.waited);
            self.longest_alone = self.longest_alone.max(self.alone);
            self.corrections.push(correction);
        }
        let Some(place) = place.filter(|_| own.is_some()) else {
            return;
        };
        if self.place.is_some_and(|old| old != place) {
            self.moves += 1;
            self.searched = 0;
        }
        self.place = Some(place);
        if place == Place::Town && (at.x - BORDER).abs() > 9.0 {
            let is_east = at.x > BORDER;
            self.borders += u32::from(is_east != self.is_east);
            self.is_east = is_east;
        }
        if let Some(shown) = own.and_then(|own| world.get::<Shown>(own)) {
            self.lost_gold += self.gold.saturating_sub(shown.0);
            self.gold = shown.0;
        }

        let turn = (self.number * 31 + tick / 120) as f32;
        let to = match (self.number % 3, place) {
            (0, Place::Town) => {
                // Between the rows of pillars, 100 m to and fro.
                let lane = (self.number / 3 % 6) as f32 * 14.0 - 35.0;
                let side = if (tick / 1_200 + self.number).is_multiple_of(2) {
                    50.0
                } else {
                    -50.0
                };
                Vec3::new(side, 0.0, lane)
            }
            (1, Place::Room) => {
                let mut gold = world.query_filtered::<&Transform, With<Gold>>();
                let gold = gold.iter(world).map(|gold| gold.translation);
                match gold.min_by(|a, b| a.distance(at).total_cmp(&b.distance(at))) {
                    Some(gold) => {
                        self.searched = 0;
                        gold
                    }
                    None => {
                        self.searched += 1;
                        // First away from the gate, in case someone else was quicker.
                        let is_done = self.searched > 30;
                        if is_done { place.gate() } else { Vec3::ZERO }
                    }
                }
            }
            (1, Place::Town) => place.gate(),
            _ => at + Vec3::new(turn.cos(), 0.0, turn.sin()),
        };
        let way = (to - at).normalize_or_zero();
        let mut pilot = world.resource_mut::<Pilot<Walker>>();
        pilot.input.walk(way.x, way.z);
        pilot.input.jump = (tick + self.number * 7).is_multiple_of(200);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    log::init();
    let address: SocketAddr = argument("--address", "127.0.0.1:7778".parse()?)?;
    let players: u64 = argument("--players", 100)?;
    let seconds: u64 = argument("--seconds", 60)?;
    let certificate = std::fs::read(argument("--certificate", CERTIFICATE.to_owned())?)
        .map_err(|error| format!("the certificate of the server cannot be read: {error}"))?;
    let congestion = match std::env::args().any(|argument| argument == "--bbr") {
        true => Congestion::Bbr,
        false => Congestion::default(),
    };
    let protocol = protocol();
    let mut bots = Vec::new();
    for number in FIRST..FIRST + players {
        let link = ClientLink::connect(ClientConfig {
            address,
            name: SERVER_NAME.into(),
            certificate: certificate.clone(),
            protocol,
            token: number.to_le_bytes().to_vec(),
            congestion,
        })?;
        let mut app = app();
        app.insert_resource(link)
            .insert_resource(ClientSettings { smooth: false });
        bots.push(Bot::new(app, number));
        // Not all in the same moment.
        std::thread::sleep(Duration::from_millis(4));
    }

    let threads = std::thread::available_parallelism()?.get();
    let per_thread = bots.len().div_ceil(threads).max(1);
    let tick = app().world().resource::<TickTime>().delta;
    let per_second = (1.0 / tick.as_secs_f64()).round() as u64;
    // Time to join, which does not count.
    let warm_up = 10 * per_second;
    let ticks = warm_up + seconds * per_second;
    let start = Instant::now();
    let late = std::thread::scope(|scope| {
        let threads: Vec<_> = bots
            .chunks_mut(per_thread)
            .map(|bots| {
                scope.spawn(move || {
                    let mut late = 0;
                    for i in 0..ticks {
                        bots.iter_mut().for_each(|bot| bot.step(i, i >= warm_up));
                        let next = tick * (i as u32 + 1);
                        late += u64::from(start.elapsed() > next + tick);
                        std::thread::sleep(next.saturating_sub(start.elapsed()));
                    }
                    late
                })
            })
            .collect();
        let late = threads.into_iter().map(|thread| thread.join());
        late.map(|late| late.expect("no bot panics")).max()
    });

    let ms = |ticks: u32| ticks as f32 * tick.as_secs_f32() * 1_000.0;
    // Two seconds without a word, or without a character. Also those who never got in.
    let is_lost = |bot: &&Bot| ms(bot.waited.max(bot.alone)) > 2_000.0;
    let lost = bots.iter().filter(is_lost).count();
    let sum = |of: fn(&Bot) -> u32| bots.iter().map(of).sum::<u32>();
    let lost_gold = sum(|bot| bot.lost_gold);
    println!("{players} players for {seconds} s, {lost} lost their connection or character");
    println!(
        "went through the gate {} times and over the border {} times",
        sum(|bot| bot.moves),
        sum(|bot| bot.borders)
    );
    println!("have {} gold and lost {lost_gold}", sum(|bot| bot.gold));
    let all = |of: &dyn Fn(&Bot) -> f32| bots.iter().map(of).collect::<Vec<_>>();
    line("longest silence, ms", all(&|bot| ms(bot.longest_wait)));
    line("without character, ms", all(&|bot| ms(bot.longest_alone)));
    let corrections = bots.iter().flat_map(|bot| &bot.corrections);
    line("correction, cm", corrections.map(|m| m * 100.0).collect());
    let late = late.unwrap_or(0);
    println!("the bots themselves were late in {late} of {ticks} ticks");
    if lost > 0 || lost_gold > 0 {
        return Err("someone has lost something".into());
    }
    Ok(())
}

fn line(what: &str, mut values: Vec<f32>) {
    values.sort_unstable_by(f32::total_cmp);
    let Some(last) = values.len().checked_sub(1) else {
        return;
    };
    let at = |part: f32| values[(last as f32 * part) as usize];
    let (median, most, longest) = (at(0.5), at(0.99), at(1.0));
    println!("{what:<22} median {median:>6.1}, 99% {most:>6.1}, most {longest:>6.1}");
}
