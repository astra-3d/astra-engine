//! Plans, one tick after the other.

use ae_gem_navigation::NavigationGem;
use ae_gem_physics::PhysicsGem;
use astra_engine::prelude::*;
use astra_engine::scene::{Part, SceneFile, SceneFileGem, Shown, show};
use astra_engine::script::Notes;

use crate::*;

/// A game with some objects that have a script.
fn game<S: Script>(count: usize) -> (App, Vec<Entity>) {
    let mut app = App::new();
    app.add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_gem(AiGem)
        .add_gem(SceneFileGem::default())
        .add_script::<S>()
        .init_resource::<Notes>();
    app.set_tick_rate(TickRate::new(10).unwrap());
    app.run_ticks(0).unwrap();
    let mut scene = SceneFile::default();
    let ids: Vec<_> = (0..count)
        .map(|_| scene.add("Somebody", None, vec![Part::new(S::NAME)]))
        .collect();
    show(app.world_mut(), &scene, std::path::Path::new(""));
    let shown = app.world().resource::<Shown>();
    let all = ids.iter().map(|id| shown.entity(*id).unwrap()).collect();
    (app, all)
}

/// Runs some ticks and gives what was written down in each.
fn told<S: Script>(
    app: &mut App,
    who: Entity,
    ticks: u32,
    book: impl Fn(&mut S) -> &mut Vec<String>,
) -> String {
    let mut all = Vec::new();
    for _ in 0..ticks {
        app.run_ticks(1).unwrap();
        let mut me = Me::of(app.world_mut(), who);
        let told = std::mem::take(book(me.script::<S>().unwrap()));
        all.push(told.join(" "));
    }
    all.join("|")
}

mod order {
    use super::*;
    use crate::plan::*;

    script! {
        struct Worker {
            ticks: u32,
            told: Vec<String>,
            alarm: bool,
            mind: Mind<Worker>,
        }
    }

    fn say(what: &'static str) -> Plan<Worker> {
        act(what, move |s: &mut Worker, _| s.told.push(what.into()))
    }

    /// Takes some ticks.
    fn work(what: &'static str, ticks: f32) -> Plan<Worker> {
        together([
            run(what, move |s: &mut Worker, _| {
                s.told.push(what.into());
                Does::Done
            }),
            wait(ticks / 10.0 - 0.05),
        ])
        .called(what)
        .on_enter(move |s, _| s.told.push(format!("+{what}")))
        .on_leave(move |s, _| s.told.push(format!("-{what}")))
    }

    impl Thinks for Worker {
        fn plan() -> Plan<Self> {
            first([
                all([when(|s: &mut Self, _| s.alarm), work("run", 2.0)]),
                all([
                    // It fails after its rest has begun, so the next one has its turn.
                    rests(0.45, say("once")),
                    work("dig", 2.0),
                    always(opposite(say("sow"))),
                    say("reap"),
                ]),
                work("sleep", 9.0),
            ])
        }

        fn mind(&mut self) -> &mut Mind<Self> {
            &mut self.mind
        }
    }

    impl Script for Worker {
        fn fixed_update(&mut self, me: &mut Me<'_>) {
            self.ticks += 1;
            self.alarm = self.ticks == 6 || self.ticks == 7;
            self.think(me);
        }
    }

    #[test]
    fn a_plan_goes_on_and_is_interrupted() {
        let (mut app, all) = game::<Worker>(1);
        app.world_mut().resource_mut::<Notes>().watch(all.clone());
        let told = told::<Worker>(&mut app, all[0], 8, |s| &mut s.told);
        let should = "once +dig dig|\
            |-dig sow reap|\
            +sleep sleep|\
            |\
            -sleep +run run|\
            |-run once +dig dig";
        // The alarm ends in the eighth tick, before the running is done.
        assert_eq!(told, should);
        let notes = app.world().resource::<Notes>().of(all[0]);
        assert_eq!(notes, [("does".into(), "dig / wait".into())]);
    }
}

mod scores {
    use super::*;
    use crate::plan_one::*;

    script! {
        struct Hungry {
            hunger: f32,
            fear: f32,
            is_broken: bool,
            told: Vec<String>,
            mind: Mind<Hungry>,
        }
    }

    fn does(what: &'static str) -> Plan<Hungry> {
        run(what, move |s: &mut Hungry, _: &mut One<'_>| {
            if s.is_broken && what == "eat" {
                return Does::Failed;
            }
            s.told.push(what.into());
            Does::Busy
        })
    }

    impl ThinksOne for Hungry {
        fn plan() -> Plan<Self> {
            best([
                option(
                    "eating",
                    |s: &mut Self, _: &mut One<'_>| s.hunger,
                    does("eat"),
                ),
                option(
                    "fleeing",
                    |s: &mut Self, _: &mut One<'_>| s.fear,
                    does("flee"),
                ),
                option("idle", |_: &mut Self, _: &mut One<'_>| 0.1, does("idle")),
            ])
        }

        fn mind(&mut self) -> &mut Mind<Self> {
            &mut self.mind
        }
    }

    impl Script for Hungry {
        fn crowd_update(&mut self, me: &mut One<'_>) {
            self.think(me);
        }
    }

    #[test]
    fn what_matters_most_is_done_without_wavering() {
        let (mut app, all) = game::<Hungry>(200);
        let who = all[7];
        app.world_mut().resource_mut::<Notes>().watch(vec![who]);
        let mut at = |hunger: f32, fear: f32, is_broken: bool| {
            let mut me = Me::of(app.world_mut(), who);
            let script = me.script::<Hungry>().unwrap();
            (script.hunger, script.fear, script.is_broken) = (hunger, fear, is_broken);
            told::<Hungry>(&mut app, who, 1, |s| &mut s.told)
        };
        assert_eq!(at(0.0, 0.0, false), "idle");
        assert_eq!(at(0.5, 0.2, false), "eat");
        // A little more is no reason to change, and much more is.
        assert_eq!(at(0.5, 0.55, false), "eat");
        assert_eq!(at(0.5, 0.7, false), "flee");
        assert_eq!(at(0.9, 0.5, false), "eat");
        assert_eq!(at(0.9, 0.5, true), "flee");
        assert_eq!(at(f32::NAN, -1.0, false), "idle");
        let notes = app.world().resource::<Notes>().of(who);
        assert_eq!(notes[0].1, "idle / idle");
        assert_eq!(notes[1].1, "eating 0.00, fleeing -1.00, idle 0.10");
    }
}
