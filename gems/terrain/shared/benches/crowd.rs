//! What a tick costs with thousands of characters that run over hills, and how much of it is
//! finding the land below them.

use std::io::Result;
use std::time::Instant;

use ae_gem_physics::{Character, Collider, PhysicsGem, Shape, Walk};
use ae_gem_terrain::*;
use astra_engine::prelude::*;

struct Hills;

impl Ground for Hills {
    fn height(&self, x: f64, z: f64) -> f32 {
        ((x / 60.0).sin() * 8.0 + (z / 45.0).cos() * 6.0) as f32
    }
    fn layers(&self, _: f64, _: f64) -> [f32; 8] {
        [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    }
}
impl Source for Hills {
    type Ground<'a> = Self;
    fn ground(&self, _: [f64; 2], _: f64) -> Result<Self> {
        Ok(Self)
    }
}

/// The median and the 99th percentile, in milliseconds.
fn ticks(app: &mut App, count: usize) -> [f64; 2] {
    let mut times: Vec<f64> = (0..count)
        .map(|_| {
            let start = Instant::now();
            app.run_ticks(1).unwrap();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    [times[count / 2], times[count * 99 / 100]]
}

fn main() {
    let folder = tempfile::tempdir().unwrap();
    let area = Area {
        first: Sector::new(-1, -1),
        size: [2, 2],
    };
    let land = cook(&Hills, area, Scale::for_range(-20.0, 20.0), folder.path()).unwrap();
    for has_physics in [false, true] {
        for count in [1000_u16, 5000, 10_000] {
            let mut app = App::new();
            app.add_gem(WorldGem)
                .add_gem(SolidLandGem::new(land.clone()))
                .set_tick_rate(TickRate::new(60).unwrap());
            if has_physics {
                app.add_gem(PhysicsGem);
            }
            let form = Collider::new(Shape::Capsule {
                radius: 0.4,
                height: 1.8,
            });
            for i in 0..count {
                // Like the seeds of a sunflower, 1.5 m apart, and everyone walks outwards.
                let (sin, cos) = (f32::from(i) * 2.399_963).sin_cos();
                let far = f32::from(i).sqrt() * 1.5;
                let place = Vec3::new(cos * far, 0.0, sin * far);
                let y = Hills.height(f64::from(place.x) + 1536.0, f64::from(place.z) + 1536.0);
                let place = Transform::at(place.with_y(y + 1.0));
                let walk = Walk::to(Vec3::new(cos, 0.0, sin) * 4.0);
                let all = (Character::default(), form.clone(), walk, place);
                app.world_mut().spawn(all);
            }
            if !has_physics {
                // Nobody moves them, so they are marked as if somebody had.
                app.add_systems(FixedUpdate, |mut all: Query<&mut Transform>| {
                    all.iter_mut().for_each(|mut t| t.set_changed());
                });
            }
            let start = Instant::now();
            app.run_ticks(1).unwrap();
            let first = start.elapsed().as_secs_f64() * 1000.0;
            app.run_ticks(60).unwrap();
            let [median, worst] = ticks(&mut app, 200);
            let what = if has_physics {
                "walk"
            } else {
                "only look for land"
            };
            println!(
                "{count} {what}: {median:.2} ms, 99 % below {worst:.2} ms, the first {first:.1} ms"
            );
        }
    }
}
