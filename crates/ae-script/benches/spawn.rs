//! How long it takes to make objects from a file and to take them away again, such as shots.
//!
//! ```sh
//! cargo bench -p ae-script --bench spawn
//! ```

use std::path::Path;
use std::time::Instant;

use ae_app::App;
use ae_ecs::prelude::*;
use ae_scene::{Part, SHAPE, SceneFile, SceneFileGem, TAGS, Value, show};
use ae_script::{AddScript, Me, Pattern, Script, script};
use ae_world::Transform;
use ae_world::glam::Vec3;

script! {
    /// Flies.
    struct Shot {
        speed: f32 = 9.0,
    }
}
impl Script for Shot {
    fn start(&mut self, me: &mut Me) {
        me.walk(Vec3::X * self.speed);
    }
}

fn main() {
    let folder = std::env::temp_dir().join(format!("astra-spawn-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut file = SceneFile::default();
    let list = vec![Value::Text("shot".into())];
    let tags = Part::new(TAGS).with("tags", Value::List { list });
    let shot = file.add(
        "Shot",
        None,
        vec![Part::new(SHAPE), Part::new("Shot"), tags],
    );
    file.add("Shine", Some(shot), vec![Part::new("light")]);
    file.write(folder.join("shot.aobject")).unwrap();

    let mut app = App::new();
    app.add_gem(SceneFileGem::default()).add_script::<Shot>();
    app.run_ticks(0).unwrap();
    show(app.world_mut(), &SceneFile::default(), &folder);
    let gun = app.world_mut().spawn(Transform::IDENTITY).id();
    let pattern = Pattern("shot.aobject".into());
    for count in [100, 1_000, 10_000] {
        let mut times = [vec![], vec![], vec![]];
        for _ in 0..20 {
            let mut clock = Instant::now();
            let mut lap = |i: usize| {
                times[i].push(clock.elapsed().as_secs_f64() * 1e6 / f64::from(count));
                clock = Instant::now();
            };
            let mut me = Me::of(app.world_mut(), gun);
            let all: Vec<Entity> = (0..count)
                .map(|_| me.spawn_pattern(&pattern, Vec3::ZERO).unwrap())
                .collect();
            lap(0);
            app.run_ticks(1).unwrap();
            lap(1);
            let mut me = Me::of(app.world_mut(), gun);
            for shot in all {
                me.other(shot).destroy();
            }
            app.run_ticks(1).unwrap();
            lap(2);
        }
        let [made, begun, gone] = times.map(|mut all| {
            all.sort_by(f64::total_cmp);
            all[10]
        });
        println!(
            "{count:>6} at once: made {made:.2} µs, begun {begun:.2} µs, gone {gone:.2} µs each"
        );
    }
    show(app.world_mut(), &SceneFile::default(), Path::new(""));
    _ = std::fs::remove_dir_all(folder);
}
