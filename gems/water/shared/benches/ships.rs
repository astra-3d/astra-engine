//! 200 ships that ask for the water at 8 places each, as a server does in every tick: over a
//! deep sea without and with the question how deep it is, near a coast, and in the surf.

use std::hint::black_box;
use std::time::{Duration, Instant};

use ae_gem_water::{Bed, Bodies, Moment, Sea, Surface, Waters, Waves};
use astra_engine::prelude::*;

/// How long 1,600 questions take, in milliseconds: lower quartile, median, 99th percentile.
fn measure(ask: impl Fn(Position, Moment) -> Option<Surface>) -> [f64; 3] {
    let mut times: Vec<f64> = (0..500_u32)
        .map(|tick| {
            let moment = Moment::after(Duration::from_millis(50) * tick);
            let start = Instant::now();
            for i in 0..1_600_u16 {
                let local = Vec3::new(f32::from(i) * 0.6 - 500.0, 0.0, f32::from(i % 40));
                let place = Position::new(Sector::new(i32::from(i / 8), 3), local);
                black_box(ask(black_box(place), moment));
            }
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    [times[125], times[250], times[495]]
}

fn main() {
    let bodies = Bodies::default();
    let deep = Bed::default();
    let bumps = |place: Position| -20.0 + (place.local.x * 0.02).sin() * 15.0;
    let shallow = Bed::cook(Sector::new(0, 2), [201, 3], 0.0, bumps).unwrap();
    // All ships are in the surf: 0 to 4 m deep, with the shore along x.
    let slope = |place: Position| (place.local.z - 60.0) * 0.04;
    let beach = Bed::cook(Sector::new(0, 2), [201, 3], 0.0, slope).unwrap();
    for speed in [3.0, 10.0, 22.0] {
        let sea = Sea {
            wind: [speed, 0.0],
            ..Sea::default()
        };
        let start = Instant::now();
        let waves = Waves::of(&sea);
        let made = start.elapsed();
        println!(
            "wind {speed:2} m/s, {} waves of {:.1} m; new wind {:.0} µs",
            waves.list().len(),
            waves.significant_height(),
            made.as_secs_f64() * 1e6,
        );
        let on = |bed| Waters {
            waves: &waves,
            bed,
            bodies: &bodies,
        };
        let through = |bed| {
            let waters = on(bed);
            measure(move |place, moment| {
                waters.at(place, moment).map(|water| Surface {
                    height: water.height,
                    normal: water.normal,
                })
            })
        };
        for (name, [low, middle, high]) in [
            (
                "only waves",
                measure(|place, moment| Some(waves.surface(place, moment))),
            ),
            ("all water, deep", through(&deep)),
            ("all water, 5 to 35 m deep", through(&shallow)),
            ("all water, in the surf", through(&beach)),
        ] {
            println!(
                "  {name:26} lower quartile {low:.3} ms, median {middle:.3}, \
                 99th percentile {high:.3}"
            );
        }
    }
}
