//! A server that is asked to stop tells its players. Alone in its file, because a signal goes
//! to the whole process.
#![cfg(unix)]

use std::process::Command;
use std::time::{Duration, Instant};

use ae_gem_net::*;
use astra_engine::prelude::*;

fn ask_to_stop() {
    let me = std::process::id().to_string();
    let status = Command::new("kill").args(["-TERM", &me]).status();
    assert!(status.unwrap().success());
}

#[test]
fn a_server_that_is_asked_to_stop_says_goodbye() {
    let signal = StopSignal::listen().unwrap();
    let protocol = Protocol {
        version: 1,
        types: 0,
    };
    let certificate = Certificate::self_signed("here").unwrap();
    let address = "127.0.0.1:0".parse().unwrap();
    let mut config = HostConfig::new(address, certificate.clone(), protocol);
    config.check = Box::new(|_| Ok(PlayerId(1)));
    let (host, link) = Host::start(config).unwrap();
    let mut client = ClientLink::connect(ClientConfig {
        address: host.address(),
        name: "here".into(),
        certificate: certificate.der().to_vec(),
        protocol,
        token: Vec::new(),
        congestion: Congestion::default(),
    })
    .unwrap();

    let mut worlds = Worlds::new(link);
    worlds.kind("room", 1, App::new);
    worlds.open("room").unwrap();
    let start = Instant::now();
    let mut has_asked = false;
    worlds.run(|worlds| {
        if !has_asked && worlds.list().iter().any(|world| world.players == 1) {
            ask_to_stop();
            has_asked = true;
        }
        if signal.is_asked() {
            worlds.close_all("the server is closed for tonight");
        }
        assert!(start.elapsed() < Duration::from_secs(20), "nothing happens");
    });
    drop(worlds);
    drop(host);
    let reason = loop {
        match client.receive() {
            Some(ClientEvent::Closed(reason)) => break reason,
            Some(_) => {}
            None => std::thread::sleep(Duration::from_millis(5)),
        }
        assert!(start.elapsed() < Duration::from_secs(20), "it is not told");
    };
    assert_eq!(reason, "the server is closed for tonight");
}
