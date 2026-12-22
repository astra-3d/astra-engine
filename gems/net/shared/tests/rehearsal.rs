//! The pretended network behaves like a bad one.

use ae_gem_net::*;

fn run(conditions: Conditions) -> (Vec<u8>, Vec<u8>) {
    let (mut network, mut server) = Rehearsal::new(conditions);
    let mut client = network.connect(PlayerId(5));
    let Some(ServerEvent::Joined(id, PlayerId(5))) = server.receive() else {
        panic!("nobody joined");
    };
    assert_eq!(client.receive(), Some(ClientEvent::Joined(PlayerId(5))));
    let (mut messages, mut datagrams) = (Vec::new(), Vec::new());
    for i in 0..300_u32 {
        if i < 200 {
            server.send(id, vec![i as u8].into()).unwrap();
            server.send_datagram(id, vec![i as u8].into()).unwrap();
        }
        network.step();
        while let Some(event) = client.receive() {
            match event {
                ClientEvent::Message(m) => messages.push(m[0]),
                ClientEvent::Datagram(d) => datagrams.push(d[0]),
                other => panic!("{other:?}"),
            }
        }
        if i < conditions.delay {
            assert!(messages.is_empty() && datagrams.is_empty());
        }
    }
    drop(client);
    network.step();
    assert!(matches!(server.receive(), Some(ServerEvent::Left(left, _)) if left == id));
    (messages, datagrams)
}

#[test]
fn messages_survive_what_datagrams_do_not() {
    let all: Vec<u8> = (0..200).collect();
    assert_eq!(run(Conditions::default()), (all.clone(), all.clone()));
    let bad = Conditions {
        delay: 3,
        jitter: 2,
        loss: 0.2,
    };
    let (messages, datagrams) = run(bad);
    assert_eq!(messages, all);
    assert!((130..190).contains(&datagrams.len()), "{}", datagrams.len());
    assert!(!datagrams.is_sorted(), "some overtake others");
    assert_eq!(run(bad), (messages, datagrams), "the same every time");
}
