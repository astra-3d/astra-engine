//! What Regolith meshes cost, compared with levels and with all triangles.
//!
//! ```sh
//! cargo bench -p ae-render --bench regolith
//! ```
//!
//! Draws a field of a scanned boulder of 109,114 triangles at 2560 x 1440. Milliseconds on the
//! GPU, the middle of 40 frames. `AE_BENCH_MODEL=file.glb` takes another model, and
//! `AE_BENCH_ALL=1` also draws what is hidden. `AE_BENCH_PICTURES=folder` saves what each looks like.

use std::time::Instant;

use ae_app::{App, Render};
use ae_ecs::prelude::*;
use ae_render::{
    Camera, Detail, Gpu, MeshInstance, Model, OPAQUE_PASS, Picture, REGOLITH_PASS, REST_PASS,
    RegolithStats, RenderGraph, Scene, SceneGem, Screen, wgpu,
};
use ae_world::Transform;
use ae_world::glam::{Quat, Vec3};

const SIZE: [u32; 2] = [2560, 1440];

fn middle(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times.get(times.len() / 2).copied().unwrap_or(0.0)
}

fn main() {
    let gpu = Gpu::headless().expect("a GPU");
    println!("{}", gpu.summary());
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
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
        view_formats: &[Picture::FORMAT.remove_srgb_suffix()],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&Default::default());
    let boulder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ae-editor/examples/project/models/boulder.glb"
    );
    let file = std::env::var("AE_BENCH_MODEL").unwrap_or_else(|_| boulder.into());
    let model = Model::read(file).expect("the model");
    let pictures = std::env::var("AE_BENCH_PICTURES").ok();
    println!("  count  how        ready s   choose    draw     rest     cpu   million triangles");
    for (side, details) in [
        (1_u16, &[Detail::Full, Detail::Made, Detail::Regolith][..]),
        (10, &[Detail::Full, Detail::Made, Detail::Regolith]),
        (32, &[Detail::Made, Detail::Regolith]),
        (100, &[Detail::Made, Detail::Regolith]),
    ] {
        for &detail in details {
            let mut app = App::new();
            app.add_gem(SceneGem);
            Picture::set_up(&mut app, &gpu);
            let mut scene = app.world_mut().resource_mut::<Scene>();
            scene.draw_hidden(std::env::var_os("AE_BENCH_ALL").is_some());
            let before = Instant::now();
            let mesh = scene.add_model(model.clone().with_detail(detail));
            let ready = before.elapsed().as_secs_f64();
            let mesh = mesh.expect("it can be drawn");
            let (middle_of, radius) = scene.bounds(mesh);
            let scale = 1.0 / radius;
            let world = app.world_mut();
            for i in 0..side * side {
                let [x, z] = [i % side, i / side].map(f32::from);
                let place = Vec3::new(x - f32::from(side) * 0.5 + 0.5, 0.0, -z) * 2.2;
                let turn = Quat::from_rotation_y(x * 1.7 + z * 2.9);
                let transform = Transform {
                    translation: place - turn * middle_of * scale,
                    rotation: turn,
                    scale: Vec3::splat(scale),
                };
                world.spawn((MeshInstance(mesh), transform));
            }
            let eye = Transform::at(Vec3::new(0.0, 1.6, 3.2)).looking_at(Vec3::new(0.0, 0.3, 0.0));
            world.spawn((Camera::default(), eye));
            if let Some(folder) = &pictures {
                let first = Picture::take(&mut app, SIZE);
                let name = format!("{folder}/{side}-{detail:?}-first.png");
                first.save(name).expect("a file");
                for _ in 0..60 {
                    Picture::take(&mut app, SIZE);
                }
                let name = format!("{folder}/{side}-{detail:?}.png");
                Picture::take(&mut app, SIZE).save(name).expect("a file");
            }
            app.world_mut().insert_resource(Screen::of(SIZE));
            let graph = &mut app.world_mut().resource_mut::<RenderGraph>();
            graph.time_passes(&gpu);
            let mut times = [const { Vec::new() }; 4];
            for frame in 0..50 {
                let before = Instant::now();
                app.world_mut().run_schedule(Render);
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                let world = app.world_mut();
                let passes = world.resource_scope(|world, mut graph: Mut<RenderGraph>| {
                    let recorded = graph.record(world, &gpu, &mut encoder, &view, SIZE);
                    recorded.expect("the passes fit together");
                    gpu.queue.submit([encoder.finish()]);
                    times[2].push(before.elapsed().as_secs_f64() * 1000.0);
                    graph.times(&gpu)
                });
                // The first ones make room.
                if frame < 10 {
                    continue;
                }
                for (name, [from, to]) in passes {
                    match name {
                        REGOLITH_PASS => times[0].push(to - from),
                        OPAQUE_PASS => times[1].push(to - from),
                        REST_PASS => times[3].push(to - from),
                        _ => {}
                    }
                }
            }
            let [choose, draw, cpu, rest] = times.each_mut().map(|t| middle(t));
            let stats = *app.world().resource::<RegolithStats>();
            let count = side * side;
            print!("  {count:>5}  {:<9} {ready:>8.2}", format!("{detail:?}"));
            print!(" {choose:>8.2} {draw:>8.2} {rest:>8.2} {cpu:>7.2}");
            if detail == Detail::Regolith {
                print!(
                    "   {:.1} in files, {:.2} in {} cells, {:.2} drawn, {} hidden, off by {:.2} pixels, {} MB",
                    stats.whole as f64 / 1e6,
                    f64::from(stats.listed) / 1e6,
                    stats.cells,
                    f64::from(stats.triangles) / 1e6,
                    stats.hidden,
                    stats.pixels,
                    (stats.mesh_bytes + stats.frame_bytes) >> 20
                );
            }
            println!();
        }
    }
}
