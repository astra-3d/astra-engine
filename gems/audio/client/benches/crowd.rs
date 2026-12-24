//! What a frame costs with thousands of things that make sounds.

use std::path::Path;
use std::time::{Duration, Instant};

use ae_gem_audio_client::{AudioClientGem, Mix, Speaker, count};
use astra_engine_client::prelude::*;
use astra_engine_client::render::SceneGem;

fn main() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let file = folder.join("silence.wav");
    let samples = 48_000_u32;
    let mut bytes = b"RIFF".to_vec();
    bytes.extend((36 + samples * 2).to_le_bytes());
    bytes.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x80\xbb\0\0\0\x77\x01\0\x02\0\x10\0data");
    bytes.extend((samples * 2).to_le_bytes());
    bytes.resize(bytes.len() + samples as usize * 2, 0);
    std::fs::write(&file, bytes).unwrap();
    // With loudspeakers it plays silence, so that mixing is a part of it.
    for is_silent in [true, false] {
        for number in [100_u32, 1000, 10_000] {
            let gem = if is_silent {
                AudioClientGem::silent()
            } else {
                AudioClientGem::default()
            };
            let mut app = App::new();
            app.add_gem(SceneGem).add_gem(gem).init_resource::<Input>();
            app.run_ticks(0).unwrap();
            let world = app.world_mut();
            world.spawn((Camera::default(), Transform::default()));
            for i in 0..number {
                let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
                let far = (i as f32).sqrt() * 0.5;
                let place = Transform::at(Vec3::new(cos * far, 0.0, sin * far));
                let speaker = Speaker {
                    file: Some(file.clone().into()),
                    volume: 1.0,
                    speed: 1.0,
                    is_loop: true,
                    starts: true,
                    from: 0.0,
                    mix: Mix::Effects,
                    range: Some([2.0, 200.0]),
                };
                world.spawn((speaker, place));
            }
            world.resource_mut::<FrameTime>().real = Duration::from_millis(16);
            while count(world)[1] == 0 {
                world.run_schedule(Update);
                std::thread::sleep(Duration::from_millis(5));
            }
            let mut times: Vec<f64> = (0..100)
                .map(|i| {
                    // Everything moves for the listener.
                    let mut cameras = world.query_filtered::<&mut Transform, With<Camera>>();
                    for mut camera in cameras.iter_mut(world) {
                        camera.translation.x = i as f32 * 0.1;
                    }
                    let start = Instant::now();
                    world.run_schedule(Update);
                    let time = start.elapsed().as_secs_f64() * 1000.0;
                    std::thread::sleep(Duration::from_millis(5));
                    time
                })
                .collect();
            times.sort_by(f64::total_cmp);
            let [all, heard] = count(world);
            println!(
                "{all:>6} sounds, {heard:>3} heard, {}: {:.3} ms, 99 % below {:.3} ms",
                if is_silent {
                    "no loudspeakers"
                } else {
                    "loudspeakers"
                },
                times[50],
                times[98]
            );
        }
    }
}
