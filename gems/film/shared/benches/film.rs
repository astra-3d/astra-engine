//! What a film with many actors costs in a tick: `cargo bench -p ae-gem-film`.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use ae_gem_animation::{ANIMATION, AnimationGem, How, Key};
use ae_gem_film::*;
use astra_engine::prelude::*;
use astra_engine::scene::{self, Part, SHAPE, SceneFile, SceneFileGem};

fn main() {
    println!(
        "{:>8} {:>14} {:>14}",
        "actors", "in a film, ms", "without, ms"
    );
    for count in [10, 100, 1000, 5000] {
        let [with, without] = [true, false].map(|has_film| measure(count, has_film));
        println!("{count:>8} {with:>14.3} {without:>14.3}");
    }
}

/// The middle of 240 ticks, in milliseconds.
fn measure(count: usize, has_film: bool) -> f64 {
    let folder =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../crates/ae-editor/examples/project");
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(AnimationGem)
        .add_gem(FilmGem)
        .set_tick_rate(TickRate::new(60).expect("more than none"));
    let mut scene = SceneFile::default();
    let mut reel = Reel {
        seconds: 60.0,
        ..Reel::default()
    };
    for i in 0..count {
        let shape = Part::new(SHAPE)
            .with("form", "Model".into())
            .with("model", "models/mannequin.glb".into());
        let name = format!("Actor {i}");
        let id = scene.add(&name, None, vec![shape, Part::new(ANIMATION)]);
        let from = Vec3::new((i % 100) as f32, 0.0, (i / 100) as f32);
        let place = |at: u8| Key {
            at: f32::from(at) * 5.0,
            to: from + Vec3::X * f32::from(at % 2) * 6.0,
            how: How::Soft,
        };
        let take = |at: u8| Take {
            at: f32::from(at) * 6.0,
            long: 3.0,
            motion: "Dance_Loop".into(),
            repeats: true,
            ..Take::default()
        };
        reel.actors.push(Actor {
            who: Who::new(id, name),
            place: (0..12).map(place).collect(),
            takes: (0..10).map(take).collect(),
            ..Actor::default()
        });
    }
    app.run_ticks(0).expect("it starts");
    scene::show(app.world_mut(), &scene, &folder);
    if has_film {
        app.world_mut().spawn(Film::new(Arc::new(reel)));
    }
    app.run_ticks(30).expect("it goes on");
    let mut times: Vec<f64> = (0..240)
        .map(|_| {
            let start = Instant::now();
            app.run_ticks(1).expect("it goes on");
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}
