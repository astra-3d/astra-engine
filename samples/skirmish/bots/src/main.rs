//! Simulated players, to see how many a server can take.
//!
//! ```sh
//! cargo run --release -p skirmish-server -- --wanderers 10000
//! cargo run --release -p skirmish-bots -- --players 500 --seconds 60
//! ```
//!
//! Each one has a connection and a world of its own, without a picture, and sends its units
//! around. At the end it says what they got, and fails if one of them lost its connection.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use ae_gem_net::{ClientConfig, ClientLink, Congestion, Traffic};
use ae_gem_replication::{ClientSettings, Known, NetId, ToServer};
use astra_engine::prelude::*;
use skirmish_shared::{CERTIFICATE, March, SERVER_NAME, Unit, app, argument, protocol};

/// Players do not clash with people, who have small numbers.
const FIRST: u64 = 1_000;

struct Bot {
    app: App,
    number: u64,
    /// What it had when the measurement began, and the tick of the server.
    before: Option<Traffic>,
    last_tick: u32,
    /// The most ticks in which nothing came.
    longest_wait: u32,
    waited: u32,
    round_trips: Vec<Duration>,
    seen: usize,
}

impl Bot {
    fn step(&mut self, tick: u64, is_measuring: bool) {
        self.app.run_ticks(1).expect("the application has started");
        let world = self.app.world_mut();
        let newest = world.resource::<Known>().server_tick();
        self.waited = if newest > self.last_tick {
            0
        } else {
            self.waited + 1
        };
        self.last_tick = newest;
        if is_measuring {
            self.longest_wait = self.longest_wait.max(self.waited);
            let link = world.resource::<ClientLink>();
            self.before = self.before.or(link.received());
            // Once per second is enough.
            if tick.is_multiple_of(20) {
                self.round_trips.extend(link.round_trip());
            }
        }
        // Each at another time, every five seconds.
        if !(tick + self.number).is_multiple_of(100) {
            return;
        }
        let mut units = world.query::<(&NetId, &Unit, &Sector, &Transform)>();
        let mut own = Vec::new();
        let mut at = Position::default();
        self.seen = 0;
        for (id, unit, sector, transform) in units.iter(world) {
            self.seen += 1;
            if unit.owner == self.number {
                own.push(*id);
                at = Position::new(*sector, transform.translation);
            }
        }
        let turn = (self.number * 31 + tick) as f32;
        let to = at + Vec3::new(turn.cos(), 0.0, turn.sin()) * 25.0;
        let march = March {
            units: own,
            to: to.into(),
        };
        world.resource_mut::<ToServer>().send(&march);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    log::init();
    let address: SocketAddr = argument("--address", "127.0.0.1:7777".parse()?)?;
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
        bots.push(Bot {
            app,
            number,
            before: None,
            last_tick: 0,
            longest_wait: 0,
            waited: 0,
            round_trips: Vec::new(),
            seen: 0,
        });
        // Not all in the same moment.
        std::thread::sleep(Duration::from_millis(4));
    }

    let threads = std::thread::available_parallelism()?.get();
    let per_thread = bots.len().div_ceil(threads).max(1);
    let tick = TickRate::default().period();
    // Time to join and to see everything, which does not count.
    let warm_up = 200;
    let ticks = warm_up + (Duration::from_secs(seconds).as_nanos() / tick.as_nanos()) as u64;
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

    let measured = (tick * (ticks - warm_up) as u32).as_secs_f32();
    let mut rates = Vec::new();
    let mut waits = Vec::new();
    let mut round_trips = Vec::new();
    let mut lost = 0;
    for bot in &mut bots {
        let link = bot.app.world().resource::<ClientLink>();
        // Two seconds without a word.
        if bot.waited > 40 || bot.last_tick == 0 {
            lost += 1;
            continue;
        }
        if let (Some(before), Some(after)) = (bot.before, link.received()) {
            // 28 bytes for IP and UDP.
            let bytes = after.bytes - before.bytes + 28 * (after.count - before.count);
            rates.push(bytes as f32 / 1_024.0 / measured);
        }
        waits.push(bot.longest_wait as f32 * tick.as_secs_f32() * 1_000.0);
        let trips = bot
            .round_trips
            .iter()
            .map(|trip| trip.as_secs_f32() * 1_000.0);
        round_trips.extend(trips);
    }
    let seen = bots.iter().map(|bot| bot.seen).sum::<usize>() / bots.len().max(1);
    println!("{players} players for {seconds} s, {lost} lost their connection");
    println!("each sees about {seen} units");
    line("received, KB/s", rates);
    line("round trip, ms", round_trips);
    line("longest silence, ms", waits);
    let late = late.unwrap_or(0);
    println!("the bots themselves were late in {late} of {ticks} ticks");
    if lost > 0 {
        return Err(format!("{lost} players lost their connection").into());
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
    println!("{what:<20} median {median:>6.1}, 99% {most:>6.1}, most {longest:>6.1}");
}
