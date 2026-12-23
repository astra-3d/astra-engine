//! What a frame of a large scene costs.
//!
//! ```sh
//! cargo bench -p ae-render
//! ```
//!
//! Draws to a texture of 2560 x 1440. "CPU" is the time to bring the scene up to date,
//! record the frame and submit it. "until done" is from there until the GPU has finished,
//! which includes waking up the waiting thread. "whole" is both, and moving the boxes.
//! Medians, in milliseconds.
//!
//! Then, how much longer the GPU works on a frame with each kind of [`Edges`] than with none,
//! as the lower quartile and the worst. Kinds take turns from frame to frame.
//!
//! ```sh
//! cargo bench -p ae-render -- edges        # only that
//! ```
//!
//! `AE_BENCH_PICTURE=file.png` saves what 100,000 boxes look like. `comparisons/unity` draws
//! the same scene with Unity.

use std::time::{Duration, Instant};

use ae_app::{App, Render};
use ae_ecs::prelude::*;
use ae_render::{
    Camera, Edges, Gpu, Look, MaterialId, Mesh, MeshInstance, Picker, Picture, RenderGraph, Scene,
    SceneBuffers, SceneGem, wgpu,
};
use ae_world::Transform;
use ae_world::glam::Vec3;

const SIZE: [u32; 2] = [2560, 1440];

fn app(gpu: &Gpu, instances: u32) -> (App, Vec<Entity>) {
    let mut app = App::new();
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, gpu);
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let meshes = [Vec3::new(1.5, 5.0, 1.5), Vec3::splat(2.0)].map(|size| {
        let mesh = Mesh::cuboid(size, MaterialId::default());
        scene.add_mesh(&mesh).expect("a box is a valid mesh")
    });
    let side = f64::from(instances).sqrt() as u32;
    let world = app.world_mut();
    let entities = (0..instances)
        .map(|i| {
            let place = Vec3::new((i % side) as f32, 0.0, (i / side) as f32) * 5.0;
            let mesh = MeshInstance(meshes[i as usize % 2]);
            world.spawn((mesh, Transform::at(place))).id()
        })
        .collect();
    // From a corner of the field across it, so that a part is outside.
    let far = side as f32 * 5.0;
    world.spawn((
        Camera::default(),
        Transform::at(Vec3::new(0.0, 80.0, 0.0)).looking_at(Vec3::new(far, 0.0, far * 0.8)),
    ));
    (app, entities)
}

/// Milliseconds from the first to the last work of the GPU on a frame.
fn frame_time(app: &mut App, gpu: &Gpu, view: &wgpu::TextureView) -> f64 {
    let world = app.world_mut();
    world.run_schedule(Render);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    world.resource_scope(|world, mut graph: Mut<RenderGraph>| {
        graph
            .record(world, gpu, &mut encoder, view, SIZE)
            .expect("the passes fit together");
        gpu.queue.submit([encoder.finish()]);
        let times = graph.times(gpu);
        times.iter().map(|(_, [_, end])| *end).fold(0.0, f64::max)
    })
}

fn edges(gpu: &Gpu, view: &wgpu::TextureView) {
    println!("  instances   edges     quartile   worst   more than Off");
    for instances in [100, 1_000, 100_000] {
        let (mut app, _) = app(gpu, instances);
        let mut graph = app.world_mut().resource_mut::<RenderGraph>();
        if !graph.time_passes(gpu) {
            return println!("  this device cannot measure passes");
        }
        let kinds = [Edges::Off, Edges::Fast, Edges::Smooth];
        let mut times = kinds.map(|_| Vec::new());
        for round in 0..220 {
            for (kind, times) in kinds.into_iter().zip(&mut times) {
                app.world_mut().resource_mut::<Look>().edges = kind;
                let time = frame_time(&mut app, gpu, view);
                // The first frames fill the buffers.
                if round >= 20 {
                    times.push(time);
                }
            }
        }
        let times = times.map(|mut times| {
            times.sort_unstable_by(f64::total_cmp);
            [times[times.len() / 4], times[times.len() - 1]]
        });
        for (kind, [quartile, worst]) in kinds.iter().zip(times) {
            let more = quartile - times[0][0];
            let kind = format!("{kind:?}");
            println!("  {instances:>9}   {kind:<8}   {quartile:>6.2}   {worst:>6.2}   {more:>6.2}");
        }
    }
}

fn main() {
    let gpu = Gpu::headless().expect("a GPU to measure");
    println!("{}", gpu.summary());
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SIZE[0],
            height: SIZE[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: Picture::FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = target.create_view(&Default::default());
    if std::env::args().any(|argument| argument == "edges") {
        return edges(&gpu, &view);
    }
    println!(
        "  instances   visible   moving   CPU   until done   whole   covered   sent per frame"
    );
    for instances in [1_000, 10_000, 100_000, 200_000] {
        let (mut app, entities) = app(&gpu, instances);
        for moving in [0, instances as usize / 40] {
            let (mut cpu, mut done, mut whole) = (Vec::new(), Vec::new(), Vec::new());
            let mut sent = 0;
            let end = Instant::now() + Duration::from_secs(2);
            for frame in 0.. {
                let begin = Instant::now();
                for &entity in entities.iter().step_by(40).take(moving) {
                    let mut transform = app
                        .world_mut()
                        .get_mut::<Transform>(entity)
                        .expect("nothing is despawned");
                    transform.translation.y = (frame % 60) as f32 * 0.05;
                }
                let before = app.world().resource::<SceneBuffers>().bytes_sent();
                let start = Instant::now();
                app.world_mut().run_schedule(Render);
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                app.world_mut()
                    .resource_scope(|world, mut graph: Mut<RenderGraph>| {
                        graph
                            .record(world, &gpu, &mut encoder, &view, SIZE)
                            .expect("the passes fit together");
                    });
                gpu.queue.submit([encoder.finish()]);
                let submitted = Instant::now();
                gpu.device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .expect("the GPU finishes");
                // The first frames fill the buffers.
                if frame >= 10 {
                    cpu.push(submitted - start);
                    done.push(submitted.elapsed());
                    whole.push(begin.elapsed());
                    sent = app.world().resource::<SceneBuffers>().bytes_sent() - before;
                }
                if Instant::now() > end {
                    break;
                }
            }
            let counts = app
                .world()
                .resource::<SceneBuffers>()
                .read_instance_counts(&gpu);
            let picture = Picture::take(&mut app, SIZE);
            let filled = picture.pixels.iter().filter(|p| p[3] > 0).count();
            let covered = 100.0 * filled as f64 / picture.pixels.len() as f64;
            if let (100_000, 0, Ok(path)) = (instances, moving, std::env::var("AE_BENCH_PICTURE")) {
                picture.save(path).expect("the picture can be saved");
            }
            let median = |times: &mut Vec<Duration>| {
                times.sort_unstable();
                times[times.len() / 2].as_secs_f64() * 1e3
            };
            println!(
                "  {instances:>9}   {:>7}   {moving:>6}   {:>5.2}   {:>8.2}   {:>5.2}   {covered:>6.2}%   {sent:>9}",
                counts.iter().sum::<u32>(),
                median(&mut cpu),
                median(&mut done),
                median(&mut whole),
            );
            if moving == 0 {
                let pick = |picker: Picker| {
                    let pixels = (1..200_u32).map(|i| [i * 37 % SIZE[0], i * 71 % SIZE[1]]);
                    let times = pixels.map(|pixel| {
                        let start = Instant::now();
                        let ray = picker.ray(SIZE, pixel.map(|p| p as f32));
                        let (from, direction) = ray.expect("there is a camera");
                        std::hint::black_box(picker.cast(from, direction, 1e5));
                        start.elapsed()
                    });
                    times.collect::<Vec<Duration>>()
                };
                let mut picks = app.world_mut().run_system_cached(pick).expect("it runs");
                println!("  what is under the pointer: {:.2} ms", median(&mut picks));
            }
        }
    }
    edges(&gpu, &view);
}
