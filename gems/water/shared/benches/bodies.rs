//! What it costs to find the water with many lakes and rivers, and to let ships float.

use std::hint::black_box;
use std::time::{Duration, Instant};

use ae_gem_water::{
    Bed, Bodies, Drift, Hull, Lake, LakeShape, Moment, River, RiverPoint, Sea, Waters, Waves,
};
use astra_engine::prelude::*;

/// Runs something many times, and gives the lower quartile, the median and the worst, in
/// seconds.
fn times(rounds: u32, mut work: impl FnMut(u32)) -> [f64; 3] {
    let mut times: Vec<f64> = (0..rounds)
        .map(|round| {
            let start = Instant::now();
            work(round);
            start.elapsed().as_secs_f64()
        })
        .collect();
    times.sort_by(f64::total_cmp);
    [
        times[times.len() / 4],
        times[times.len() / 2],
        times[times.len() - 1],
    ]
}

fn moment(tick: u32) -> Moment {
    Moment::after(Duration::from_millis(50) * tick)
}

fn main() {
    // 250 lakes and 250 rivers in 16 × 16 sectors.
    let mut world = World::new();
    let mut bodies = Bodies::default();
    let mut places = Vec::new();
    let start = Instant::now();
    for i in 0..500_u16 {
        let sector = Sector::new(i32::from(i % 16), i32::from(i / 16 % 16));
        let shift = f32::from(i * 37 % 400) - 200.0;
        let name = world.spawn_empty().id();
        if i % 2 == 0 {
            let outline = (0..200_u8).map(|k| {
                let angle = f32::from(k) / 200.0 * std::f32::consts::TAU;
                let radius = 200.0 + 30.0 * (angle * 9.0).sin();
                Vec2::from_angle(angle) * radius + Vec2::splat(shift)
            });
            let shape = LakeShape {
                outline: outline.collect(),
                level: 40.0,
                ..LakeShape::default()
            };
            bodies.insert(name, Lake::new(sector, shape).unwrap());
        } else {
            let points: Vec<RiverPoint> = (0..20_u8)
                .map(f32::from)
                .map(|k| RiverPoint {
                    place: Vec3::new(k * 90.0 - 800.0, 60.0 - k, shift + (k * 0.8).sin() * 60.0),
                    width: 25.0,
                    depth: 3.0,
                    speed: 1.0,
                })
                .collect();
            bodies.insert(name, River::new(sector, &points).unwrap());
        }
        for k in 0..20_u8 {
            let way = Vec3::new(
                f32::from(k) * 48.0 - 460.0,
                0.0,
                shift + f32::from(k % 5) * 9.0,
            );
            places.push(Position::new(sector, way));
        }
    }
    let made = start.elapsed().as_secs_f64() * 1000.0;
    // Not in the order of the map.
    let count = places.len();
    let places: Vec<Position> = (0..count).map(|i| places[i * 7_919 % count]).collect();
    let bed = Bed::dry();
    let waves = Waves::of(&Sea {
        wind: [10.0, 0.0],
        ..Sea::default()
    });
    let waters = Waters {
        waves: &waves,
        bed: &bed,
        bodies: &bodies,
    };
    let wet: Vec<Position> = (places.iter().copied())
        .filter(|place| waters.calm(*place).is_some())
        .collect();
    println!("500 lakes and rivers, made in {made:.0} ms");
    for (name, places) in [("anywhere", &places), ("in water", &wet)] {
        let [low, middle, worst] = times(500, |_| {
            for place in places {
                black_box(waters.calm(black_box(*place)));
            }
        })
        .map(|time| time / places.len() as f64 * 1e9);
        println!(
            "  a place {name}: lower quartile {low:.0} ns, median {middle:.0}, worst {worst:.0}"
        );
    }

    // Islands of a few kilometres, with hills and bays.
    let islands = |place: Position| {
        let way = place - Position::default();
        let wave = |v: f32, length: f32| (v * std::f32::consts::TAU / length).sin();
        let large = wave(way.x, 7_000.0) * wave(way.z, 9_000.0) * 150.0;
        let bays = wave(way.x + way.z * 0.4, 1_300.0) * wave(way.z, 1_700.0) * 25.0;
        large + bays + wave(way.x, 210.0) * wave(way.z, 170.0) * 4.0 - 60.0
    };
    let start = Instant::now();
    let bed = Bed::cook(Sector::new(-8, -8), [16, 16], 0.0, islands).unwrap();
    let cooked = start.elapsed().as_secs_f64() * 1000.0;
    let bytes = bed.to_bytes();
    let start = Instant::now();
    let same = Bed::from_bytes(&bytes).unwrap();
    println!(
        "bed of 256 sectors with islands: cooked in {cooked:.0} ms on all cores, {} pages with \
         {} kB in the file, read in {:.0} ms",
        same.pages().count(),
        bytes.len() / 1000,
        start.elapsed().as_secs_f64() * 1000.0,
    );

    let bodies = Bodies::default();
    let deep = Bed::default();
    let slope = |place: Position| -20.0 + (place.local.x * 0.02).sin() * 15.0;
    let shallow = Bed::cook(Sector::new(0, 2), [26, 3], 0.0, slope).unwrap();
    for (name, bed) in [("deep", &deep), ("5 to 35 m deep", &shallow)] {
        for speed in [10.0, 22.0] {
            let waves = Waves::of(&Sea {
                wind: [speed, 0.0],
                ..Sea::default()
            });
            let waters = Waters {
                waves: &waves,
                bed,
                bodies: &bodies,
            };
            let hull = Hull::block(Vec3::new(12.0, 10.0, 50.0), 4.0).unwrap();
            let points = hull.parts().len();
            let mut ships: Vec<(Position, Quat, Drift)> = (0..200_u16)
                .map(|i| {
                    let local = Vec3::new(f32::from(i % 8) * 120.0 - 450.0, 0.0, 30.0);
                    let sector = Sector::new(i32::from(i / 8), 3);
                    (
                        Position::new(sector, local),
                        Quat::IDENTITY,
                        Drift::default(),
                    )
                })
                .collect();
            let [low, middle, worst] = times(400, |tick| {
                for (place, rotation, drift) in &mut ships {
                    (*place, *rotation) =
                        hull.step(&waters, moment(tick), *place, *rotation, drift, 0.05);
                }
            })
            .map(|time| time * 1000.0);
            println!(
                "200 ships with {points} points float, {speed} m/s, {name}: \
                 lower quartile {low:.3} ms, median {middle:.3}, worst {worst:.3}"
            );
        }
    }
}
