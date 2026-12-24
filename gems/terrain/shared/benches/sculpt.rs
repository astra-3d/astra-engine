//! What touches of a brush cost, on land of 64 × 64 km: `cargo bench -p ae-gem-terrain --bench
//! sculpt`.

use std::time::Instant;

use ae_gem_terrain::*;
use astra_engine::prelude::*;

fn main() -> std::io::Result<()> {
    let folder = tempfile::tempdir()?;
    let area = Area {
        first: Sector::new(-32, -32),
        size: [64, 64],
    };
    let scale = Scale::for_range(-200.0, 800.0);
    let mut sculptor = Sculptor::new(Land::create(folder.path().join("land"), scale, area)?);
    println!(
        "radius   raise    smooth   noise    slide    rain     paint    (ms, median of a touch)"
    );
    for radius in [10.0, 50.0, 100.0, 250.0, 500.0, 1_000.0_f32] {
        let brush = LandBrush {
            radius,
            ..LandBrush::default()
        };
        let mut row = format!("{radius:>5} m");
        let noise = Tool::Noise {
            size: 100.0,
            height: 5.0,
            seed: 1,
        };
        let rain = Tool::Rain {
            drops: 0.5,
            seed: 1,
        };
        for tool in [
            Tool::Raise(3.0),
            Tool::Smooth,
            noise,
            Tool::Slide(0.6),
            rain,
            Tool::Paint(1),
        ] {
            let count = if radius > 300.0 { 7 } else { 31 };
            let mut times: Vec<f64> = (0..count)
                .map(|i| {
                    let step = i as f32 * radius * 0.25;
                    let at = Position::new(Sector::ORIGIN, Vec3::new(step, 0.0, step * 0.3));
                    let start = Instant::now();
                    sculptor
                        .touch(at, &brush, tool)
                        .expect("land that is there");
                    start.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            times.sort_by(f64::total_cmp);
            row += &format!(" {:>8.2}", times[count / 2]);
            sculptor.finish();
        }
        println!("{row}");
    }
    let start = Instant::now();
    sculptor.step(true);
    println!("taken back in {:?}", start.elapsed());
    let start = Instant::now();
    sculptor.land().save()?;
    println!("saved in {:?}", start.elapsed());
    Ok(())
}
