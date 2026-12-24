//! What many materials and many kinds of them cost.
//!
//! ```sh
//! cargo bench -p ae-render --bench kinds
//! ```
//!
//! Draws 10,000 boxes with 1,000 materials, and then 1,024 boulders as Regolith meshes, at
//! 2560 x 1440. Milliseconds, the middle of 60 frames. "changing" sets a value of one material in
//! each frame.

use std::time::Instant;

use ae_app::{App, Render};
use ae_ecs::prelude::*;
use ae_render::{
    Camera, Detail, Gpu, Kind, KindId, Material, MaterialId, Mesh, MeshInstance, Model,
    OPAQUE_PASS, Picture, REGOLITH_PASS, RenderGraph, Scene, SceneBuffers, SceneGem, Screen,
    WaitsForKinds, wgpu,
};
use ae_world::Transform;
use ae_world::glam::Vec3;

const SIZE: [u32; 2] = [2560, 1440];

fn middle(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times.get(times.len() / 2).copied().unwrap_or(0.0)
}

/// So many kinds that look like the plain one, each with a shader of its own.
fn materials(scene: &mut Scene, kinds: u32, count: u32) -> Vec<MaterialId> {
    let kinds: Vec<KindId> = (0..kinds)
        .map(|i| {
            let wgsl = format!(
                "fn surface(at: Pixel) -> Surface {{
                    var out: Surface;
                    out.color = own_color(at.material, 0u) * {}.0 / 100.0;
                    out.roughness = own_number(at.material, 3u);
                    out.normal = at.normal;
                    return out;
                }}",
                100 - i % 50
            );
            let name = format!("kind {i}");
            let wgsl = wgsl.into();
            scene
                .add_kind(Kind {
                    name,
                    wgsl,
                    ..Kind::default()
                })
                .expect("room for it")
        })
        .collect();
    (0..count)
        .map(|i| {
            let share = i as f32 / count as f32;
            let kind = kinds.get(i as usize % kinds.len().max(1));
            let id = scene.add_material(Material {
                base_color: [share, 0.5, 1.0 - share, 1.0],
                kind: kind.copied().unwrap_or_default(),
                ..Material::default()
            });
            scene.set_words(id, &[share, 0.5, 1.0 - share, 0.7].map(f32::to_bits));
            id
        })
        .collect()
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
    let model = Model::read(boulder).expect("the model");
    println!("  what       materials   kinds            cpu   choose    draw   sent per frame");
    for (is_regolith, count, kinds, changes) in [
        (false, 1, 0, false),
        (false, 1000, 0, false),
        (false, 1000, 1, false),
        (false, 1000, 16, false),
        (false, 1000, 16, true),
        (false, 1000, 100, false),
        (true, 1, 0, false),
        (true, 16, 1, false),
        (true, 16, 16, false),
    ] {
        let mut app = App::new();
        app.add_gem(SceneGem);
        Picture::set_up(&mut app, &gpu);
        app.insert_resource(WaitsForKinds);
        let mut scene = app.world_mut().resource_mut::<Scene>();
        let materials = materials(&mut scene, kinds, count);
        let first = if is_regolith {
            let model = model.clone().with_detail(Detail::Regolith);
            scene.add_model(model).expect("it can be drawn")
        } else {
            let mesh = Mesh::cuboid(Vec3::ONE, materials[0]);
            scene.add_mesh(&mesh).expect("it can be drawn")
        };
        let meshes: Vec<_> = materials
            .iter()
            .map(|m| scene.dress(first, &[*m]))
            .collect();
        let scale = 1.0 / scene.bounds(first).1;
        let side = if is_regolith { 32_u16 } else { 100 };
        let world = app.world_mut();
        for i in 0..side * side {
            let [x, z] = [i % side, i / side].map(f32::from);
            let place = Vec3::new(x - f32::from(side) * 0.5 + 0.5, 0.0, -z) * 2.2;
            let transform = Transform {
                scale: Vec3::splat(scale),
                ..Transform::at(place)
            };
            let mesh = meshes[usize::from(i) * 7 % meshes.len()];
            world.spawn((MeshInstance(mesh), transform));
        }
        let eye = Transform::at(Vec3::new(0.0, 1.6, 3.2)).looking_at(Vec3::new(0.0, 0.3, 0.0));
        world.spawn((Camera::default(), eye));
        world.insert_resource(Screen::of(SIZE));
        world.resource_mut::<RenderGraph>().time_passes(&gpu);
        let mut times = [const { Vec::new() }; 3];
        let mut sent = 0;
        for frame in 0..70_u16 {
            let world = app.world_mut();
            if changes {
                let words = [f32::from(frame) / 70.0, 0.5, 0.5, 0.7].map(f32::to_bits);
                world
                    .resource_mut::<Scene>()
                    .set_words(materials[500], &words);
            }
            let before = Instant::now();
            world.run_schedule(Render);
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            let passes = world.resource_scope(|world, mut graph: Mut<RenderGraph>| {
                let recorded = graph.record(world, &gpu, &mut encoder, &view, SIZE);
                recorded.expect("the passes fit together");
                gpu.queue.submit([encoder.finish()]);
                times[0].push(before.elapsed().as_secs_f64() * 1000.0);
                graph.times(&gpu)
            });
            let now = world.resource::<SceneBuffers>().bytes_sent();
            if frame < 10 {
                times[0].clear();
                sent = now;
                continue;
            }
            for (name, [from, to]) in passes {
                match name {
                    REGOLITH_PASS => times[1].push(to - from),
                    OPAQUE_PASS => times[2].push(to - from),
                    _ => {}
                }
            }
            if frame == 69 {
                sent = (now - sent) / 59;
            }
        }
        let [cpu, choose, draw] = times.each_mut().map(|t| middle(t));
        let what = if is_regolith { "regolith" } else { "boxes" };
        let how = if changes { "changing" } else { "" };
        println!(
            "  {what:<9} {count:>10} {kinds:>7} {how:<8} {cpu:>6.2} {choose:>8.2} {draw:>7.2} {sent:>10}"
        );
    }
}
