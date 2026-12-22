//! Two players in one world, without a network.

use ae_gem_net::{ClientLink, Conditions, PlayerId, Rehearsal};
use ae_gem_replication::{ClientSettings, NetId, ToServer};
use astra_engine::prelude::*;
use skirmish_shared::*;

struct Game {
    network: Rehearsal,
    server: App,
    clients: Vec<App>,
}

impl Game {
    fn new(players: u64) -> Self {
        // The goal of the milestone: 100 ms and 2% loss.
        let (mut network, link) = Rehearsal::new(Conditions {
            delay: 2,
            jitter: 0,
            loss: 0.02,
        });
        let mut server = app();
        server
            .add_gem(RulesGem { wanderers: 50 })
            .insert_resource(link);
        let clients = (1..=players).map(|player| {
            let mut client = app();
            client.insert_resource(network.connect(PlayerId(player)));
            client.insert_resource(ClientSettings { smooth: false });
            client
        });
        let clients = clients.collect();
        let mut game = Self {
            network,
            server,
            clients,
        };
        game.steps(40);
        game
    }

    fn steps(&mut self, count: usize) {
        for _ in 0..count {
            self.server.run_ticks(1).unwrap();
            self.network.step();
            for client in &mut self.clients {
                client.run_ticks(1).unwrap();
            }
        }
    }
}

fn units(app: &mut App, owner: u64) -> Vec<(NetId, Position)> {
    let world = app.world_mut();
    let mut units = world.query::<(&NetId, &Unit, &Sector, &Transform)>();
    let units = units
        .iter(world)
        .filter(|(_, unit, ..)| unit.owner == owner);
    let mut units: Vec<_> = units
        .map(|(id, _, sector, transform)| (*id, Position::new(*sector, transform.translation)))
        .collect();
    units.sort_unstable_by_key(|(id, _)| *id);
    units
}

fn send<T: serde::Serialize + 'static>(app: &mut App, command: &T) {
    app.world_mut().resource_mut::<ToServer>().send(command);
}

#[test]
fn players_meet_and_command_only_their_own_units() {
    let mut game = Game::new(2);
    let homes = [1, 2].map(|player| units(&mut game.clients[player - 1], player as u64));
    assert!(homes.iter().all(|units| units.len() == 5));

    // The second looks at the first, and wants to move the units of both.
    let (at, target) = (homes[0][0].1, homes[0][0].1 + Vec3::new(20.0, 0.0, 0.0));
    send(&mut game.clients[1], &Look { at: at.into() });
    game.steps(20);
    let seen = units(&mut game.clients[1], 1);
    assert_eq!(seen.len(), 5, "the second sees the first");
    let to = target.into();
    let all = [&seen, &homes[1]].into_iter().flatten();
    let all = all.map(|(id, _)| *id).collect();
    // Its own are out of sight now, and those of the first are not its own.
    send(&mut game.clients[1], &March { units: all, to });
    game.steps(20);
    for (now, before) in units(&mut game.clients[0], 1).iter().zip(&homes[0]) {
        assert_eq!(now, before, "they stand still");
    }

    let own = homes[0].iter().map(|(id, _)| *id).collect();
    send(&mut game.clients[0], &March { units: own, to });
    game.steps(200);
    for client in &mut game.clients {
        for (id, at) in units(client, 1) {
            assert!((at - target).length() < 6.0, "{id:?} is there for both");
        }
    }

    // The first leaves, and the units go too.
    game.clients[0].world_mut().remove_resource::<ClientLink>();
    game.steps(20);
    assert!(units(&mut game.server, 1).is_empty());
    assert!(units(&mut game.clients[1], 1).is_empty());
    assert_eq!(units(&mut game.server, 2).len(), 5);
}

#[test]
fn places_outside_of_the_world_are_ignored() {
    let mut game = Game::new(1);
    let before = units(&mut game.server, 1);
    for local in [
        Vec3::new(f32::NAN, 0.0, 0.0),
        Vec3::new(f32::INFINITY, 0.0, 0.0),
        Vec3::new(3_000.0, 0.0, 0.0),
    ] {
        let at = Position {
            sector: Sector::ORIGIN,
            local,
        };
        let units = before.iter().map(|(id, _)| *id).collect();
        send(
            &mut game.clients[0],
            &March {
                units,
                to: at.into(),
            },
        );
        send(&mut game.clients[0], &Look { at: at.into() });
    }
    game.steps(20);
    assert_eq!(units(&mut game.server, 1), before);
    assert_eq!(units(&mut game.clients[0], 1).len(), 5, "still seen");
}
