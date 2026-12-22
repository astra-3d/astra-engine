//! Do many worlds in one process keep their time, and does a slow one disturb the others?
//!
//! ```sh
//! cargo bench -p ae-gem-net --bench worlds
//! ```
//!
//! 200 rooms at 20 ticks per second compute for half a millisecond in each tick, which keeps
//! two cores busy. In the second scene, one more world takes 200 ms for each tick. It says how
//! much later than planned the ticks of the rooms begin.

use std::hint::black_box;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ae_gem_net::{Conditions, Rehearsal, Worlds};
use astra_engine::prelude::*;

const ROOMS: usize = 200;
const TICK: Duration = Duration::from_millis(50);
const TIME: Duration = Duration::from_secs(4);

type Results = Arc<Mutex<(Vec<f32>, u64)>>;

#[derive(Resource)]
struct Times {
    begins: Vec<Instant>,
    results: Results,
}

impl Drop for Times {
    fn drop(&mut self) {
        let Some((first, rest)) = self.begins.split_first() else {
            return;
        };
        // The best plan that these ticks could have had.
        let late = |(i, at): (usize, &Instant)| {
            (*at - *first).as_secs_f32() - (i + 1) as f32 * TICK.as_secs_f32()
        };
        let late: Vec<_> = rest.iter().enumerate().map(late).collect();
        let earliest = late.iter().copied().fold(0.0, f32::min);
        let mut results = self.results.lock().unwrap();
        results
            .0
            .extend(late.iter().map(|late| (late - earliest) * 1e3));
        let expected = (TIME.as_secs_f32() / TICK.as_secs_f32()) as u64;
        results.1 += expected.saturating_sub(self.begins.len() as u64 + 1);
    }
}

fn compute(time: Duration) {
    let start = Instant::now();
    while start.elapsed() < time {
        black_box(0);
    }
}

fn room(results: Results) -> App {
    let mut app = App::new();
    app.set_tick_rate(TickRate::new(20).unwrap());
    app.insert_resource(Times {
        begins: Vec::with_capacity(200),
        results,
    });
    app.add_systems(FixedUpdate, |mut times: ResMut<Times>| {
        times.begins.push(Instant::now());
        compute(Duration::from_micros(500));
    });
    app
}

fn measure(threads: usize, has_slow: bool) {
    let results = Results::default();
    let (_network, link) = Rehearsal::new(Conditions::default());
    let mut worlds = Worlds::new(link);
    let for_rooms = results.clone();
    worlds
        .threads(threads)
        .kind("room", 1, move || room(for_rooms.clone()))
        .kind("slow", 1, || {
            let mut app = App::new();
            app.set_tick_rate(TickRate::new(20).unwrap());
            app.add_systems(FixedUpdate, || compute(Duration::from_millis(200)));
            app
        });
    for _ in 0..ROOMS {
        worlds.open("room").unwrap();
    }
    if has_slow {
        worlds.open("slow").unwrap();
    }
    let start = Instant::now();
    worlds.run(|worlds| {
        if start.elapsed() > TIME {
            for world in worlds.list() {
                worlds.close(world.id, "the end");
            }
        }
    });
    drop(worlds);
    let mut results = results.lock().unwrap();
    let missed = results.1;
    let late = &mut results.0;
    late.sort_unstable_by(f32::total_cmp);
    let at = |part: f32| late[((late.len() - 1) as f32 * part) as usize];
    println!(
        "{threads:>2} threads, {:<16} median {:>7.2} ms, 99% {:>7.2} ms, most {:>7.2} ms late, \
         {missed} ticks missing",
        if has_slow {
            "one slow world:"
        } else {
            "all quick:"
        },
        at(0.5),
        at(0.99),
        at(1.0),
    );
}

fn main() {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    println!("{ROOMS} rooms with 0.5 ms per tick, on a machine with {cores} cores");
    for threads in [1, 4, cores] {
        measure(threads, false);
        measure(threads, true);
    }
}
