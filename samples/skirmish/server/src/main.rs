//! The server of the skirmish.
//!
//! ```sh
//! cargo run --release -p skirmish-server
//! cargo run --release -p skirmish-server -- --address 0.0.0.0:7777 --wanderers 10000
//! ```
//!
//! It writes its certificate to `skirmish-certificate.der`, which clients need. Every five
//! seconds it says how it is doing. With `--status 127.0.0.1:9100`, programs can ask for that
//! at `/health` and `/metrics`.

use std::net::SocketAddr;
use std::time::Duration;

use ae_gem_net::{Certificate, Congestion, Host, HostConfig, PlayerId, StopGem};
use ae_gem_replication::Player;
use ae_gem_status::{StatusGem, StatusPage};
use astra_engine::prelude::*;
use skirmish_shared::{CERTIFICATE, RulesGem, SERVER_NAME, app, argument, protocol};

fn main() -> Result<AppExit, Box<dyn std::error::Error>> {
    log::init();
    let address: SocketAddr = argument("--address", "127.0.0.1:7777".parse()?)?;
    let certificate = Certificate::self_signed(SERVER_NAME)?;
    std::fs::write(
        argument("--certificate", CERTIFICATE.to_owned())?,
        certificate.der(),
    )?;

    let mut config = HostConfig::new(address, certificate, protocol());
    // Only for this sample: anyone can say that they are anyone. A real game gets the token
    // from the service where players sign in, and checks it here.
    config.check = Box::new(|token| {
        let number = token.try_into().map(u64::from_le_bytes);
        match number {
            Ok(number @ 1..) => Ok(PlayerId(number)),
            _ => Err("the token has to be the number of a player".into()),
        }
    });
    if std::env::args().any(|argument| argument == "--bbr") {
        config.congestion = Congestion::Bbr;
    }
    let (host, link) = Host::start(config)?;
    log::info!(address = %host.address(), "waiting for players");

    let wanderers = argument("--wanderers", 300)?;
    let mut app = app();
    app.add_gem(RulesGem { wanderers })
        .add_gem(StopGem)
        .insert_resource(link)
        .add_systems(FixedUpdate, report);
    let status = argument("--status", String::new())?;
    if !status.is_empty() {
        let page = StatusPage::listen(status.parse()?)?;
        app.add_gem(StatusGem { page, kind: "land" });
    }
    let exit = app.run();
    drop(host);
    Ok(exit)
}

fn report(
    time: Res<TickTime>,
    stats: Res<TickStats>,
    players: Query<&Player>,
    mut times: Local<Vec<Duration>>,
) {
    times.push(stats.last);
    let every = (5.0 / time.delta.as_secs_f32()) as usize;
    if times.len() < every {
        return;
    }
    times.sort_unstable();
    let ms = |part: f32| times[(times.len() as f32 * part) as usize].as_secs_f32() * 1_000.0;
    let players = players.iter().count();
    let (median, most) = (format!("{:.2}", ms(0.5)), format!("{:.2}", ms(0.99)));
    log::info!(
        players,
        median_ms = median,
        p99_ms = most,
        dropped = stats.dropped,
        "ticks"
    );
    times.clear();
}
