//! 200 ships that ask for the water at 8 places each, as a server does in every tick.

use std::hint::black_box;
use std::time::{Duration, Instant};

use ae_gem_water::{Moment, Sea, Waves};
use astra_engine::prelude::*;

fn main() {
    for speed in [3.0, 10.0, 22.0] {
        let sea = Sea {
            wind: [speed, 0.0],
            ..Sea::default()
        };
        let start = Instant::now();
        let waves = Waves::of(&sea);
        let made = start.elapsed();
        let mut times: Vec<f64> = (0..500_u32)
            .map(|tick| {
                let moment = Moment::after(Duration::from_millis(50) * tick);
                let start = Instant::now();
                for i in 0..1_600_u16 {
                    let local = Vec3::new(f32::from(i) * 0.6 - 500.0, 0.0, f32::from(i % 40));
                    let place = Position::new(Sector::new(i32::from(i / 8), 3), local);
                    black_box(waves.surface(black_box(place), moment));
                }
                start.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!(
            "wind {speed:2} m/s, {} waves of {:.1} m: median {:.3} ms, 99th percentile {:.3} ms; new wind {:.0} µs",
            waves.list().len(),
            waves.significant_height(),
            times[250],
            times[495],
            made.as_secs_f64() * 1e6,
        );
    }
}
