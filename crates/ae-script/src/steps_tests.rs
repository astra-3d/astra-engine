//! Steps over time.

use std::path::Path;
use std::sync::Mutex;

use ae_app::{App, GameSpeed, TickTime, Update};
use ae_ecs::prelude::*;
use ae_scene::{Part, SceneFile, SceneFileGem, Shown, show};

use crate::{AddScript, Me, Saves, Script, Steps, Timer, script};

#[derive(Clone, Debug, PartialEq)]
struct Knock(u32);

script! {
    /// Remembers what it did and when.
    struct Walks {
        did: Vec<(u64, String)>,
        parts: Vec<f32>,
        ready: bool,
    }
}
impl Walks {
    fn note(&mut self, me: &Me, what: &str) {
        let tick = me.peek().resource::<TickTime>().tick;
        self.did.push((tick, what.into()));
    }
}
impl Script for Walks {}

fn app() -> (App, Entity) {
    let mut app = App::new();
    app.add_gem(SceneFileGem::default());
    app.insert_resource(Saves::nowhere());
    app.add_script::<Walks>();
    app.run_ticks(0).unwrap();
    let mut file = SceneFile::default();
    let id = file.add("Walker", None, vec![Part::new("Walks")]);
    show(app.world_mut(), &file, Path::new(""));
    app.run_ticks(1).unwrap();
    let entity = app.world().resource::<Shown>().entity(id).unwrap();
    (app, entity)
}

fn did(app: &mut App, entity: Entity) -> Vec<String> {
    let mut me = Me::of(app.world_mut(), entity);
    let all = me.script::<Walks>().unwrap().did.iter();
    all.map(|(_, what)| what.clone()).collect()
}

fn begin<F: Future<Output = ()> + Send + 'static>(
    app: &mut App,
    entity: Entity,
    steps: impl FnOnce(Steps<Walks>) -> F,
) -> Timer {
    let timer = Me::of(app.world_mut(), entity).steps(steps);
    app.run_ticks(1).unwrap();
    timer
}

fn seconds(app: &mut App, seconds: f64) {
    let tick = app.world().resource::<TickTime>().delta.as_secs_f64();
    app.run_ticks((seconds / tick).round() as u64).unwrap();
}

#[test]
fn steps_wait_and_go_on() {
    let (mut app, entity) = app();
    let timer = begin(&mut app, entity, |it| async move {
        for round in 0..3 {
            let what = it
                .act(move |walks, me| {
                    walks.note(me, &format!("round {round}"));
                    walks.did.len()
                })
                .await;
            assert_eq!(what, round + 1);
            it.wait(1.0).await;
        }
        it.until(|walks, _| walks.ready).await;
        it.act(|walks, me| walks.note(me, "end")).await;
    });
    assert_eq!(did(&mut app, entity), ["round 0"]);
    seconds(&mut app, 5.0);
    assert_eq!(did(&mut app, entity).len(), 3);
    let mut me = Me::of(app.world_mut(), entity);
    assert!(me.is_waiting(timer));
    let walks = me.script::<Walks>().unwrap();
    // As long as a second each, without getting late.
    let (first, last) = (walks.did[0].0, walks.did[2].0);
    walks.ready = true;
    let second = 1.0 / app.world().resource::<TickTime>().delta.as_secs_f64();
    assert_eq!(last - first, (2.0 * second).round() as u64);
    app.run_ticks(1).unwrap();
    assert_eq!(did(&mut app, entity).last().unwrap(), "end");
    assert!(!Me::of(app.world_mut(), entity).is_waiting(timer));
}

#[test]
fn many_short_waits_are_as_long_as_one() {
    let (mut app, entity) = app();
    let tick = app.world().resource::<TickTime>().delta.as_secs_f32();
    begin(&mut app, entity, move |it| async move {
        for _ in 0..100 {
            it.wait(1.5 * tick).await;
        }
        it.act(|walks, me| walks.note(me, "end")).await;
    });
    app.run_ticks(148).unwrap();
    assert!(did(&mut app, entity).is_empty());
    app.run_ticks(3).unwrap();
    assert_eq!(did(&mut app, entity), ["end"]);
}

#[test]
fn steps_hear_what_is_said_to_them() {
    let (mut app, entity) = app();
    begin(&mut app, entity, |it| async move {
        let late: Option<Knock> = it.hear_within(0.5).await;
        assert_eq!(late, None);
        let first: Knock = it.hear().await;
        let second: Option<Knock> = it.hear_within(1e6).await;
        it.act(move |walks, me| walks.note(me, &format!("{first:?} {second:?}")))
            .await;
    });
    seconds(&mut app, 1.0);
    let mut me = Me::of(app.world_mut(), entity);
    me.send(entity, 5_u8);
    me.send(entity, Knock(1));
    me.send_all(Knock(2));
    me.send(entity, Knock(3));
    app.run_ticks(2).unwrap();
    assert_eq!(did(&mut app, entity), ["Knock(1) Some(Knock(2))"]);
}

#[test]
fn something_goes_on_in_frames_while_the_game_is_paused_or_not() {
    let (mut app, entity) = app();
    begin(&mut app, entity, |it| async move {
        it.over(0.1, |walks, _, part| walks.parts.push(part)).await;
        it.act(|walks, me| walks.note(me, "over")).await;
        it.wait_real(0.001).await;
        it.next_frame().await;
        it.act(|walks, me| walks.note(me, "shown")).await;
    });
    app.world_mut().run_schedule(Update);
    // A server has no frames, and it ends there too.
    seconds(&mut app, 0.2);
    assert_eq!(did(&mut app, entity), ["over"]);
    let mut me = Me::of(app.world_mut(), entity);
    let parts = me.script::<Walks>().unwrap().parts.clone();
    assert!(
        parts.len() >= 2 && parts[0] < 0.5 && parts.is_sorted(),
        "{parts:?}"
    );
    assert_eq!(parts.iter().filter(|p| **p == 1.0).count(), 1);
    app.world_mut().resource_mut::<GameSpeed>().0 = 0.0;
    std::thread::sleep(std::time::Duration::from_millis(2));
    for _ in 0..2 {
        app.world_mut().run_schedule(Update);
    }
    assert_eq!(did(&mut app, entity), ["over", "shown"]);
}

#[test]
fn long_work_is_done_elsewhere() {
    let (mut app, entity) = app();
    begin(&mut app, entity, |it| async move {
        let name = it.act(|_, me| me.name().to_owned()).await;
        let sum = it
            .work(move || (1..=1000).sum::<usize>() + name.len())
            .await;
        it.act(move |walks, me| walks.note(me, &sum.to_string()))
            .await;
    });
    for _ in 0..1000 {
        app.run_ticks(1).unwrap();
        if !did(&mut app, entity).is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(did(&mut app, entity), ["500506"]);
}

#[test]
fn steps_end_with_their_script_and_when_they_are_stopped() {
    let (mut app, entity) = app();
    let alive = std::sync::Arc::new(Mutex::new(()));
    let held = |app: &mut App| {
        let alive = alive.clone();
        begin(app, entity, |it| async move {
            let _alive = alive;
            it.hear::<Knock>().await;
        })
    };
    let count = || std::sync::Arc::strong_count(&alive);
    let timer = held(&mut app);
    held(&mut app);
    held(&mut app);
    assert_eq!(count(), 4);
    let mut me = Me::of(app.world_mut(), entity);
    me.cancel(timer);
    assert!(!me.is_waiting(timer));
    assert_eq!(count(), 3);
    // They can stop themselves.
    begin(&mut app, entity, |it| async move {
        it.act(|_, me| me.cancel_all::<Walks>()).await;
        unreachable!();
    });
    assert_eq!(count(), 1);
    held(&mut app);
    Me::of(app.world_mut(), entity).destroy();
    app.run_ticks(1).unwrap();
    assert_eq!(count(), 1);
}

#[test]
fn a_loop_without_a_wait_does_not_stop_the_game() {
    let (mut app, entity) = app();
    begin(&mut app, entity, |it| async move {
        loop {
            it.act(|walks, _| walks.ready = !walks.ready).await;
        }
    });
    app.run_ticks(2).unwrap();
}
