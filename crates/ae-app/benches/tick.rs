//! What a tick costs, and what the choices behind it cost.
//!
//! ```sh
//! cargo bench -p ae-app
//! ```
//!
//! Prints the median time per tick. Eight small systems touch different components, which
//! is the best case for running systems on threads.

use std::hint::black_box;
use std::time::{Duration, Instant};

use ae_app::*;
use ae_ecs::prelude::*;
use ae_ecs::schedule::MultiThreadedExecutor;
use ae_ecs::tasks::ComputeTaskPool;

#[derive(Component)]
struct Value<const N: usize>(f32);

fn work<const N: usize>(mut query: Query<&mut Value<N>>) {
    for mut value in &mut query {
        value.0 = black_box(value.0 * 1.000_1 + 0.5);
    }
}

struct WorkGem {
    entities: usize,
}

impl Gem for WorkGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }
    fn build(&self, app: &mut App) {
        app.world_mut().spawn_batch((0..self.entities).map(|_| {
            (
                (Value::<0>(0.), Value::<1>(0.), Value::<2>(0.)),
                (Value::<3>(0.), Value::<4>(0.), Value::<5>(0.)),
                (Value::<6>(0.), Value::<7>(0.)),
            )
        }));
        app.add_systems(
            FixedUpdate,
            (
                (work::<0>, work::<1>, work::<2>, work::<3>),
                (work::<4>, work::<5>, work::<6>, work::<7>),
            ),
        );
    }
}

fn app(entities: usize, timed: bool, threads: bool) -> App {
    let mut app = App::new();
    app.add_gem(WorkGem { entities }).time_gems(timed);
    app.build().expect("the gems fit together");
    if threads {
        let mut schedules = app.world_mut().resource_mut::<Schedules>();
        schedules
            .entry(FixedUpdate)
            .set_executor(MultiThreadedExecutor::new());
    }
    app.run_ticks(50).expect("the gems fit together");
    app
}

/// The median over samples that together take about half a second.
fn median(mut tick: impl FnMut()) -> Duration {
    let end = Instant::now() + Duration::from_millis(500);
    let mut samples = Vec::new();
    while Instant::now() < end {
        let start = Instant::now();
        for _ in 0..10 {
            tick();
        }
        samples.push(start.elapsed() / 10);
    }
    samples.sort_unstable();
    samples[samples.len() / 2]
}

fn main() {
    println!("one world, 8 systems (us per tick)");
    println!("  entities   in turn   in turn, timed   on threads");
    for entities in [10, 1_000, 10_000, 100_000] {
        let [plain, timed, threads] =
            [(false, false), (true, false), (false, true)].map(|(timed, threads)| {
                let mut app = app(entities, timed, threads);
                median(|| {
                    app.run_ticks(1).expect("already built");
                })
                .as_secs_f64()
                    * 1e6
            });
        println!("  {entities:>8}   {plain:>7.2}   {timed:>14.2}   {threads:>10.2}");
    }

    println!("many worlds (us per tick of all)");
    println!("  worlds x entities   in turn   worlds on threads");
    for (worlds, entities) in [(64_usize, 160), (256, 40), (16, 5_000)] {
        let mut apps: Vec<App> = (0..worlds).map(|_| app(entities, false, false)).collect();
        let in_turn = median(|| {
            for app in &mut apps {
                app.run_ticks(1).expect("already built");
            }
        });
        let pool = ComputeTaskPool::get();
        let chunk = worlds.div_ceil(pool.thread_num() * 2);
        let parallel = median(|| {
            pool.scope(|scope| {
                for apps in apps.chunks_mut(chunk) {
                    scope.spawn(async move {
                        for app in apps {
                            app.run_ticks(1).expect("already built");
                        }
                    });
                }
            });
        });
        let [in_turn, parallel] = [in_turn, parallel].map(|d| d.as_secs_f64() * 1e6);
        println!("  {worlds:>6} x {entities:<8}   {in_turn:>7.2}   {parallel:>17.2}");
    }
}
