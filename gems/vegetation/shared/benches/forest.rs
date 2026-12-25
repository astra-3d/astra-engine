//! What a tick costs with thousands of characters that run through a forest, and how much of it
//! is trees.
//!
//! ```sh
//! cargo bench -p ae-gem-vegetation --features physics --bench forest
//! ```

use std::time::Instant;

use ae_gem_physics::{Character, Collider, PhysicsGem, Shape, Walk};
use ae_gem_terrain::{Area, Land, Scale, SolidLandGem};
use ae_gem_vegetation::{Garden, PlantKind, SolidPlant, SolidPlantsGem};
use astra_engine::prelude::*;

fn main() {
    let folder = tempfile::tempdir().unwrap();
    let area = Area {
        first: Sector::new(-1, -1),
        size: [2, 2],
    };
    let scale = Scale::for_range(-20.0, 20.0);
    let land = Land::create(folder.path().join("land"), scale, area).unwrap();
    for density in [0.0_f32, 1.0, 5.0] {
        for count in [1000_u16, 5000] {
            let kind = PlantKind {
                solid: 0.3,
                density,
                grows: true,
                ..PlantKind::default()
            };
            let path = folder.path().join(format!("{density} {count}"));
            let garden = Garden::create(path, vec![kind]).unwrap();
            let mut app = App::new();
            app.add_gem(PhysicsGem)
                .add_gem(SolidLandGem::new(land.clone()))
                .add_gem(SolidPlantsGem {
                    garden: Some(garden),
                })
                .set_tick_rate(TickRate::new(60).unwrap());
            for i in 0..count {
                // Like the seeds of a sunflower, 3 m apart, and everyone runs outwards.
                let (sin, cos) = (f32::from(i) * 2.399_963).sin_cos();
                let far = f32::from(i).sqrt() * 3.0;
                let form = Collider::new(Shape::Capsule {
                    radius: 0.4,
                    height: 1.8,
                });
                let walk = Walk::to(Vec3::new(cos, 0.0, sin) * 4.0);
                let place = Transform::at(Vec3::new(cos * far, 1.0, sin * far));
                let all = (Character::default(), form, walk, place);
                app.world_mut().spawn(all);
            }
            let start = Instant::now();
            app.run_ticks(1).unwrap();
            let first = start.elapsed().as_secs_f64() * 1e3;
            app.run_ticks(60).unwrap();
            let mut times: Vec<f64> = (0..300)
                .map(|_| {
                    let start = Instant::now();
                    app.run_ticks(1).unwrap();
                    start.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            times.sort_by(f64::total_cmp);
            let world = app.world_mut();
            let trees = world.query::<&SolidPlant>().iter(world).count();
            println!(
                "{count} among {trees} solid trees: {:.2} ms, 99 % below {:.2}, longest {:.2}, \
                 the first {first:.1}",
                times[150], times[297], times[299]
            );
        }
    }
}
