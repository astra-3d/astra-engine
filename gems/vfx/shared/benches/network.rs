//! One late join and 600 steady ticks. No renderer or socket.
#[path = "../tests/support/mod.rs"]
mod support;

use ae_gem_vfx::{Parameters, Playback, network};
use std::time::Instant;
use support::*;

const N: usize = 600;

fn report(name: &str, mut ns: [u64; N]) {
    ns.sort_unstable();
    let us = |i: usize| ns[i] as f64 / 1000.;
    println!(
        "{name} median {:.2} p99 {:.2} worst {:.2} us",
        us(N / 2),
        us(N * 99 / 100 - 1),
        us(N - 1)
    );
}

fn run(enabled: bool, count: usize) {
    let mut game = Game::new(enabled);
    for i in 0..count {
        network::start(
            game.server.world_mut(),
            None,
            ID,
            origin(),
            i as u32,
            Parameters::default(),
        )
        .unwrap();
    }
    game.server.run_ticks(120).unwrap();
    game.join();
    for _ in 0..180 {
        game.step();
    }
    let live = || {
        game.client
            .world()
            .get_resource::<Playback>()
            .map_or(0, |p| p.requests().count())
    };
    assert_eq!(live(), count);
    let warm = game.link.traffic_to_clients().bytes;
    let mut server = [0; N];
    let mut client = [0; N];
    for i in 0..N {
        let start = Instant::now();
        game.server.run_ticks(1).unwrap();
        server[i] = start.elapsed().as_nanos() as u64;
        game.link.step();
        let start = Instant::now();
        game.client.run_ticks(1).unwrap();
        client[i] = start.elapsed().as_nanos() as u64;
    }
    let traffic = game.link.traffic_to_clients().bytes - warm;
    println!("enabled {enabled} count {count} warm {warm} steady {traffic} bytes");
    report("server", server);
    report("client", client);
}

fn main() {
    for round in 1..=3 {
        println!("round {round}");
        run(false, 0);
        run(true, 0);
        run(true, 1);
        run(true, 100);
        run(true, 1000);
    }
}
