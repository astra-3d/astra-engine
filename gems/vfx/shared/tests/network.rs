//! Test actual replication including its visibility rules and packet loss.
#![cfg(feature = "network")]
mod support;
use ae_gem_net::{Conditions, PlayerId};
use ae_gem_replication::{Known, Player, Viewpoint};
use ae_gem_vfx::{
    network::{self, start},
    *,
};
use astra_engine::prelude::*;
use support::*;

fn only(client: &App) -> (Handle, Start, u64) {
    let pool = client.world().resource::<Playback>();
    let mut all = pool.requests();
    let (handle, start, priority) = all.next().unwrap();
    assert_eq!(priority, RULE.priority);
    assert!(all.next().is_none());
    let (now, seed) = pool.server_sample(handle).unwrap();
    assert_eq!(seed, 1234);
    (handle, start, now)
}

#[test]
fn a_late_join_uses_server_time_and_retains_identity_through_loss() {
    let mut game = Game::new(true);
    let target = origin() + Vec3::X * 4.;
    let params = Parameters::new(&[
        ("colour", Value::Rgb([0.7, 0.2, 1.])),
        ("size", Value::Number(2.)),
        ("strength", Value::Number(1.2)),
        ("target", Value::Point(target)),
    ])
    .unwrap();
    let entity = start(
        game.server.world_mut(),
        Some(PlayerId(1)),
        ID,
        origin(),
        1234,
        params,
    )
    .unwrap();
    game.server.run_ticks(250).unwrap();
    game.link.set_conditions(Conditions {
        delay: 3,
        jitter: 4,
        loss: 0.25,
    });
    game.join();
    for _ in 0..40 {
        game.step();
    }
    let (handle, request, mut previous) = only(&game.client);
    assert_eq!(request.tick, 1);
    assert!(previous > 250);
    assert_eq!(request.id, ID);
    assert!((request.at - origin()).length() < 0.02);
    let pool = game.client.world().resource::<Playback>();
    assert_eq!(pool.controls(handle).unwrap().parameters, params);
    for _ in 0..80 {
        game.step();
        let (current, _, now) = only(&game.client);
        assert_eq!(current, handle);
        assert!(now >= previous);
        assert!(now >= u64::from(game.client.world().resource::<Known>().server_tick()));
        assert!(now <= game.server.world().resource::<TickTime>().tick);
        previous = now;
    }
    assert!(game.server.world_mut().despawn(entity));
    for _ in 0..40 {
        game.step();
    }
    assert!(game.client.world().resource::<Playback>().is_empty());
}

#[test]
fn interest_and_silence_remove_only_remote_handles() {
    let mut game = Game::new(true);
    game.join();
    start(
        game.server.world_mut(),
        None,
        ID,
        origin(),
        1234,
        Parameters::default(),
    )
    .unwrap();
    for _ in 0..10 {
        game.step();
    }
    let (old, request, _) = only(&game.client);
    let world = game.server.world_mut();
    let player = world
        .query_filtered::<Entity, With<Player>>()
        .single(world)
        .unwrap();
    world.get_mut::<Viewpoint>(player).unwrap().position = origin() + Vec3::X * 500.;
    for _ in 0..10 {
        game.step();
    }
    assert!(game.client.world().resource::<Playback>().is_empty());
    game.server
        .world_mut()
        .get_mut::<Viewpoint>(player)
        .unwrap()
        .position = origin();
    for _ in 0..10 {
        game.step();
    }
    let (new, same, now) = only(&game.client);
    assert_ne!(old, new);
    assert_eq!(same, request);
    assert!(now > 20);
    let local = game
        .client
        .world_mut()
        .resource_mut::<Playback>()
        .spawn(request, 1)
        .unwrap();
    assert!(
        game.client
            .world()
            .resource::<Playback>()
            .server_sample(local)
            .is_none()
    );
    game.client.run_ticks(30).unwrap();
    let pool = game.client.world().resource::<Playback>();
    assert_eq!(pool.requests().count(), 1);
    assert!(pool.controls(local).is_some());
    assert!(pool.controls(new).is_none());
}

#[test]
fn rate_limit_survives_early_stop_and_recovers_in_game_time() {
    let mut game = Game::new(true);
    let server = game.server.world_mut();
    let spawn =
        |w: &mut World, p| start(w, Some(PlayerId(p)), ID, origin(), 1, Parameters::default());
    let first = spawn(server, 1).unwrap();
    for _ in 1..16 {
        spawn(server, 1).unwrap();
    }
    assert!(spawn(server, 1).is_none());
    spawn(server, 2).unwrap();
    assert!(server.despawn(first));
    game.server.run_ticks(1).unwrap();
    assert!(spawn(game.server.world_mut(), 1).is_none());
    game.server.run_ticks(2).unwrap();
    spawn(game.server.world_mut(), 1).unwrap();
    game.server.run_ticks(60).unwrap();
    assert!(spawn(game.server.world_mut(), 1).is_none());
}

#[test]
fn invalid_records_do_not_spend_slots_and_a_full_region_expires_together() {
    let mut game = Game::new(true);
    let server = game.server.world_mut();
    let play = |w: &mut World, id, at| start(w, None, id, at, 0, Parameters::default());
    assert!(play(server, EffectId(100), origin()).is_none());
    assert!(play(server, ID, origin() + Vec3::Y * 131072.).is_none());
    assert!(
        play(
            server,
            ID,
            Position {
                local: Vec3::NAN,
                ..origin()
            }
        )
        .is_none()
    );
    let far = Parameters::new(&[("target", Value::Point(origin() + Vec3::X * 5000.))]).unwrap();
    assert!(start(server, None, ID, origin(), 1, far).is_none());
    for _ in 0..network::MAX_ACTIVE {
        play(server, EffectId(18), origin()).unwrap();
    }
    assert!(play(server, ID, origin()).is_none());
    play(server, EffectId(19), origin()).unwrap();
    assert!(play(server, ID, origin()).is_none());
    game.server.run_ticks(6).unwrap();
    assert!(play(game.server.world_mut(), ID, origin()).is_some());
    assert!(!network::install(&mut App::new(), &[RULE, RULE]));
    assert!(!network::install(
        &mut App::new(),
        &[network::Rule {
            ticks: u32::MAX,
            ..RULE
        }]
    ));
}

#[test]
fn an_evicted_start_cannot_restart_or_cancel_a_replacement() {
    let mut game = Game::new(true);
    game.join();
    let entity = start(
        game.server.world_mut(),
        None,
        ID,
        origin(),
        1234,
        Parameters::default(),
    )
    .unwrap();
    for _ in 0..8 {
        game.step();
    }
    let (h, request, _) = only(&game.client);
    let mut pool = game.client.world_mut().resource_mut::<Playback>();
    assert!(!pool.configure(h, Controls::default()));
    assert!(pool.cancel(h));
    let replacement = pool.spawn(request, 1).unwrap();
    assert_eq!(replacement.slot(), h.slot());
    assert_eq!(pool.server_sample(replacement), None);
    for _ in 0..8 {
        game.step();
    }
    assert_eq!(
        game.client
            .world()
            .resource::<Playback>()
            .requests()
            .count(),
        1
    );
    assert!(game.server.world_mut().despawn(entity));
    for _ in 0..8 {
        game.step();
    }
    assert!(
        game.client
            .world()
            .resource::<Playback>()
            .controls(replacement)
            .is_some()
    );
}
