//! How long players need to get in, through a network that loses packets.
//!
//! ```sh
//! cargo bench -p ae-gem-net --bench join
//! ```
//!
//! 1,000 clients connect over QUIC within ten seconds, and someone in between delays each
//! packet by 100 ms and drops some.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use ae_gem_net::*;
use tokio::net::UdpSocket;

#[path = "../examples/bad-network/middle.rs"]
mod middle;

const CLIENTS: u64 = 1_000;
const DELAY: Duration = Duration::from_millis(100);

fn run(loss: f64, congestion: Congestion) {
    let protocol = Protocol {
        version: 1,
        types: 1,
    };
    let certificate = Certificate::self_signed("join").unwrap();
    let der = certificate.der().to_vec();
    let mut config = HostConfig::new("127.0.0.1:0".parse().unwrap(), certificate, protocol);
    config.congestion = congestion;
    config.check = Box::new(|token| {
        let number = token.try_into().map(u64::from_le_bytes);
        number.map(PlayerId).map_err(|_| "no number".into())
    });
    let (host, mut server) = Host::start(config).unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let front = runtime.block_on(UdpSocket::bind("127.0.0.1:0")).unwrap();
    let address = front.local_addr().unwrap();
    runtime.spawn(middle::stand_between(front, host.address(), (DELAY, loss)));

    let mut waiting = Vec::new();
    let mut times = Vec::new();
    let mut reasons: HashMap<String, u32> = HashMap::new();
    let mut inside = Vec::new();
    let start = Instant::now();
    let mut next = 0;
    while next < CLIENTS || !waiting.is_empty() {
        while server.receive().is_some() {}
        if next < CLIENTS && start.elapsed() > Duration::from_millis(10) * next as u32 {
            let link = ClientLink::connect(ClientConfig {
                address,
                name: "join".into(),
                certificate: der.clone(),
                protocol,
                token: next.to_le_bytes().to_vec(),
                congestion,
            });
            waiting.push((Instant::now(), link.unwrap()));
            next += 1;
        }
        let mut i = 0;
        while i < waiting.len() {
            match waiting[i].1.receive() {
                Some(ClientEvent::Joined(_)) => {
                    let (since, link) = waiting.swap_remove(i);
                    times.push(since.elapsed().as_secs_f32());
                    inside.push(link);
                }
                Some(ClientEvent::Closed(reason)) => {
                    *reasons.entry(reason).or_default() += 1;
                    waiting.swap_remove(i);
                }
                _ => i += 1,
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    times.sort_unstable_by(f32::total_cmp);
    let at = |part: usize| times[(times.len() - 1) * part / 1_000];
    println!(
        "{:>4.0}% loss, {congestion:?}: median {:.2} s, 99% {:.2} s, longest {:.2} s, not let in {reasons:?}",
        loss * 100.0,
        at(500),
        at(990),
        at(1_000),
    );
}

fn main() {
    for loss in [0.02, 0.1] {
        for congestion in [Congestion::Steady, Congestion::Bbr] {
            run(loss, congestion);
        }
    }
}
