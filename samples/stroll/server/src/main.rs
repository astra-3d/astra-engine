//! The server of the stroll.
//!
//! ```sh
//! cargo run --release -p stroll-server
//! ```
//!
//! It writes its certificate to `stroll-certificate.der`, which clients need. With
//! `--status 127.0.0.1:9100`, programs can ask at `/health` and `/metrics` how it is doing.

use std::net::SocketAddr;

use ae_gem_net::{Certificate, Congestion, Host, HostConfig, PlayerId, StopSignal};
use ae_gem_status::StatusPage;
use astra_engine::prelude::*;
use stroll_shared::{CERTIFICATE, SERVER_NAME, argument, protocol, worlds};

fn main() -> Result<AppExit, Box<dyn std::error::Error>> {
    log::init();
    let address: SocketAddr = argument("--address", "127.0.0.1:7778".parse()?)?;
    let certificate = Certificate::self_signed(SERVER_NAME)?;
    std::fs::write(CERTIFICATE, certificate.der())?;
    let mut config = HostConfig::new(address, certificate, protocol());
    // Only for this sample: anyone can say that they are anyone. A real game gets the token
    // from the service where players sign in, and checks it here.
    config.check = Box::new(|token| {
        let number = token.try_into().map(u64::from_le_bytes);
        number
            .map(PlayerId)
            .map_err(|_| "the token has to be the number of a player".into())
    });
    if std::env::args().any(|argument| argument == "--bbr") {
        config.congestion = Congestion::Bbr;
    }
    let (host, link) = Host::start(config)?;
    log::info!(address = %host.address(), "waiting for players");
    let stop = StopSignal::listen()?;
    let status = argument("--status", String::new())?;
    let status = match status.is_empty() {
        true => None,
        false => Some(StatusPage::listen(status.parse()?)?),
    };
    // The town only closes when the server stops, and rooms come and go.
    worlds(link, status).run(|worlds| {
        if stop.is_asked() {
            worlds.close_all("the server has stopped");
        }
    });
    drop(host);
    Ok(AppExit::Success)
}
