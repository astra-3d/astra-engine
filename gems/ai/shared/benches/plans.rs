//! What it costs in a tick when thousands decide with a plan, as single scripts and as a crowd.

use std::time::Instant;

use ae_gem_ai::plan::Thinks;
use ae_gem_ai::plan_one::ThinksOne;
use ae_gem_ai::{AiGem, Does, plan, plan_one, rise};
use ae_gem_navigation::NavigationGem;
use ae_gem_physics::PhysicsGem;
use astra_engine::prelude::*;
use astra_engine::scene::{Part, SceneFile, SceneFileGem, show};

macro_rules! creature {
    ($name:ident, $module:ident, $me:ident, $thinks:ident, $time:ident) => {
        script! {
            /// Eats, flees, or walks about.
            struct $name {
                hunger: f32,
                fear: f32,
                meals: u32,
                mind: $module::Mind<$name>,
            }
        }

        impl $thinks for $name {
            fn plan() -> $module::Plan<Self> {
                use $module::*;
                first([
                    all([
                        when(|s: &mut Self, _: &mut $me<'_>| s.fear > 0.95),
                        run("flee", |s: &mut Self, me: &mut $me<'_>| {
                            me.walk(Vec3::X * 0.05);
                            s.fear -= 0.02;
                            Does::from(s.fear < 0.5)
                        }),
                    ]),
                    best([
                        option(
                            "eat",
                            |s: &mut Self, _: &mut $me<'_>| rise(s.hunger, 0.2, 1.0),
                            all([
                                at_most(2.0, wait(0.5)),
                                act("bite", |s: &mut Self, _: &mut $me<'_>| {
                                    s.hunger = 0.0;
                                    s.meals += 1;
                                }),
                            ]),
                        ),
                        option(
                            "wander",
                            |_: &mut Self, _: &mut $me<'_>| 0.3,
                            run("walk", |_: &mut Self, me: &mut $me<'_>| {
                                me.walk(Vec3::Z * 0.01);
                                Does::Busy
                            }),
                        ),
                    ]),
                ])
            }

            fn mind(&mut self) -> &mut $module::Mind<Self> {
                &mut self.mind
            }
        }

        impl Script for $name {
            fn $time(&mut self, me: &mut $me<'_>) {
                self.hunger += me.random() * 0.02;
                self.fear = (self.fear + me.random() * 0.01).min(1.0);
                self.think(me);
            }
        }
    };
}

creature!(Single, plan, Me, Thinks, fixed_update);
creature!(Many, plan_one, One, ThinksOne, crowd_update);

fn run<S: Script>(count: u32) {
    let mut app = App::new();
    app.add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_gem(AiGem)
        .add_gem(SceneFileGem::default())
        .add_script::<S>();
    app.run_ticks(0).unwrap();
    let mut scene = SceneFile::default();
    for _ in 0..count {
        scene.add("One", None, vec![Part::new(S::NAME)]);
    }
    show(app.world_mut(), &scene, std::path::Path::new(""));
    app.run_ticks(60).unwrap();
    let mut times: Vec<f64> = (0..300)
        .map(|_| {
            let start = Instant::now();
            app.run_ticks(1).unwrap();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!(
        "{count} plans, {}: whole tick {:.2} ms, 99 % below {:.2}",
        S::NAME,
        times[150],
        times[297]
    );
}

fn main() {
    for count in [1_000, 10_000] {
        run::<Single>(count);
        run::<Many>(count);
    }
}
