//! Clients and a server on this machine.

use std::time::{Duration, Instant};

use ae_gem_net::*;

const PROTOCOL: Protocol = Protocol {
    version: 3,
    types: 77,
};

fn config() -> HostConfig {
    let certificate = Certificate::self_signed("localhost").unwrap();
    let mut config = HostConfig::new("127.0.0.1:0".parse().unwrap(), certificate, PROTOCOL);
    // The token is the number of the player.
    config.check = Box::new(|token| match token {
        [player] => Ok(PlayerId(u64::from(*player))),
        _ => Err("unknown token".into()),
    });
    config
}

struct Server {
    host: Host,
    link: ServerLink,
    certificate: Vec<u8>,
}

impl Server {
    fn start(config: HostConfig) -> Self {
        let certificate = config.certificate.der().to_vec();
        let (host, link) = Host::start(config).unwrap();
        Self {
            host,
            link,
            certificate,
        }
    }

    fn client(&self, player: u8) -> ClientConfig {
        ClientConfig {
            address: self.host.address(),
            name: "localhost".into(),
            certificate: self.certificate.clone(),
            protocol: PROTOCOL,
            token: vec![player],
            congestion: Congestion::default(),
        }
    }

    fn event(&mut self) -> ServerEvent {
        wait(|| self.link.receive())
    }

    fn joined(&mut self) -> (ClientId, PlayerId) {
        match self.event() {
            ServerEvent::Joined(client, player, _) => (client, player),
            other => panic!("{other:?}"),
        }
    }
}

fn wait<T>(mut next: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(value) = next() {
            return value;
        }
        assert!(Instant::now() < end, "nothing happened");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn event(link: &mut ClientLink) -> ClientEvent {
    wait(|| link.receive())
}

fn closed(link: &mut ClientLink) -> String {
    loop {
        if let ClientEvent::Closed(reason) = event(link) {
            return reason;
        }
    }
}

#[test]
fn messages_arrive_in_order_in_both_directions() {
    let mut server = Server::start(config());
    let mut client = ClientLink::connect(server.client(9)).unwrap();
    // Before it is let in.
    client.send(Bytes::from_static(b"early")).unwrap();
    let (id, player) = server.joined();
    assert_eq!(player, PlayerId(9));
    assert_eq!(event(&mut client), ClientEvent::Joined(PlayerId(9)));
    assert!(matches!(server.event(), ServerEvent::Message(from, m) if from == id && m == "early"));

    for i in 0..200_u32 {
        let size = if i % 50 == 0 { 300_000 } else { 4 };
        let mut message = vec![0; size];
        message[..4].copy_from_slice(&i.to_le_bytes());
        server.link.send(id, message.into()).unwrap();
        client.send(i.to_le_bytes().to_vec().into()).unwrap();
    }
    for i in 0..200_u32 {
        let ClientEvent::Message(message) = event(&mut client) else {
            panic!("no message {i}");
        };
        assert_eq!(message[..4], i.to_le_bytes());
        let ServerEvent::Message(_, message) = server.event() else {
            panic!("no message {i}");
        };
        assert_eq!(message, i.to_le_bytes().to_vec());
    }
    assert!(client.round_trip().unwrap() < Duration::from_secs(1));

    drop(client);
    assert!(matches!(server.event(), ServerEvent::Left(left, _) if left == id));
    assert_eq!(
        server.link.send(id, Bytes::from_static(b"late")),
        Err(SendError::Closed)
    );
}

#[test]
fn datagrams_arrive_unless_they_are_too_large() {
    let mut server = Server::start(config());
    let mut client = ClientLink::connect(server.client(1)).unwrap();
    let (id, _) = server.joined();
    event(&mut client);
    let size = server.link.max_datagram(id).unwrap();
    assert!(size >= 1_100, "{size}");
    // On one machine none should get lost, but that is not promised.
    let arrived = wait(|| {
        let _ = server.link.send_datagram(id, &vec![5; size]);
        client.receive()
    });
    assert_eq!(arrived, ClientEvent::Datagram(vec![5; size].into()));
    let from_client = wait(|| {
        let _ = client.send_datagram(b"state");
        server.link.receive()
    });
    assert!(matches!(from_client, ServerEvent::Datagram(_, d) if d == "state"));
    let large: Bytes = vec![0; 70_000].into();
    assert_eq!(
        server.link.send_datagram(id, &large),
        Err(SendError::TooLarge)
    );
    assert_eq!(client.send_datagram(&large), Err(SendError::TooLarge));
}

#[test]
fn others_are_refused_and_told_why() {
    let mut config = config();
    config.limits.clients = 1;
    let mut server = Server::start(config);
    let refused = |config: ClientConfig| closed(&mut ClientLink::connect(config).unwrap());

    let mut old = server.client(1);
    old.protocol.version = 2;
    let reason = refused(old);
    assert!(
        reason.contains("version 3") && reason.contains("version 2"),
        "{reason}"
    );

    let mut other = server.client(1);
    other.protocol.types = 1;
    assert!(refused(other).contains("different types"));

    let mut stranger = server.client(1);
    stranger.token = b"no idea".to_vec();
    assert_eq!(refused(stranger), "unknown token");

    let mut fooled = server.client(1);
    fooled.certificate = Certificate::self_signed("localhost")
        .unwrap()
        .der()
        .to_vec();
    assert!(refused(fooled).contains("certificate"));

    assert!(
        server.link.receive().is_none(),
        "the world has not seen any of them"
    );
    // Those before may take a moment to go.
    let _first = wait(|| {
        let mut link = ClientLink::connect(server.client(1)).unwrap();
        (event(&mut link) == ClientEvent::Joined(PlayerId(1))).then_some(link)
    });
    server.joined();
    assert_eq!(refused(server.client(2)), "the server is full");
}

#[test]
fn a_client_that_misbehaves_is_disconnected_and_others_stay() {
    let mut config = config();
    config.limits.messages_per_second = 20;
    config.limits.message_bytes = 1_000;
    let mut server = Server::start(config);
    let mut good = ClientLink::connect(server.client(1)).unwrap();
    let (good_id, _) = server.joined();
    event(&mut good);

    let mut loud = ClientLink::connect(server.client(2)).unwrap();
    server.joined();
    for _ in 0..200 {
        let _ = loud.send(Bytes::from_static(b"hey"));
    }
    assert_eq!(closed(&mut loud), "too many messages");

    let mut large = ClientLink::connect(server.client(3)).unwrap();
    large.send(vec![0; 1_001].into()).unwrap();
    assert_eq!(closed(&mut large), "a message is too large");

    let mut left = 0;
    while left < 2 {
        if let ServerEvent::Left(id, reason) = server.event() {
            assert_ne!(id, good_id, "{reason}");
            left += 1;
        }
    }
    good.send(Bytes::from_static(b"still here")).unwrap();
    assert!(matches!(server.event(), ServerEvent::Message(id, _) if id == good_id));
}

#[test]
fn both_sides_learn_when_the_other_stops() {
    let mut server = Server::start(config());
    let mut client = ClientLink::connect(server.client(1)).unwrap();
    let (id, _) = server.joined();
    server.link.disconnect(id, "you are banned");
    assert_eq!(closed(&mut client), "you are banned");
    assert!(matches!(server.event(), ServerEvent::Left(..)));

    let mut client = ClientLink::connect(server.client(1)).unwrap();
    server.joined();
    drop(server.host);
    assert_eq!(closed(&mut client), "the server has stopped");
}

#[test]
fn garbage_does_not_stop_the_server() {
    let mut server = Server::start(config());
    let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let mut number = 1_u32;
    for size in 0..1_200 {
        let noise = (0..size).map(|_| {
            number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (number >> 24) as u8
        });
        let noise: Vec<u8> = noise.collect();
        socket.send_to(&noise, server.host.address()).unwrap();
    }
    let _client = ClientLink::connect(server.client(4)).unwrap();
    assert_eq!(server.joined().1, PlayerId(4));
}
