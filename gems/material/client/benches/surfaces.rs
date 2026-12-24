//! What holes, wind and depth cost the GPU.
//!
//! ```sh
//! cargo bench -p ae-gem-material-client --bench surfaces
//! ```
//!
//! 10,000 ferns in the wind, 10,000 boxes of glass that lie one behind the other, and a wall that fills the picture, at 2560 x 1440. Each has the
//! material of the example project and, to compare, plainer ones. Milliseconds, the middle of 60
//! frames.

use std::time::Instant;

use ae_gem_material_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    Gpu, MaterialId, Model, OPAQUE_PASS, Picture, RenderGraph, SEE_THROUGH_PASS, SceneGem, Screen,
    WaitsForKinds, wgpu,
};
use astra_engine_client::scene::{SceneFile, SceneFileGem, show};

const SIZE: [u32; 2] = [2560, 1440];
const PROJECT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../crates/ae-editor/examples/project"
);

fn middle(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times.get(times.len() / 2).copied().unwrap_or(0.0)
}

/// The graph of a file without the links to these inputs of its surface.
fn without(file: &str, inputs: &[&str]) -> Graph {
    let text = std::fs::read_to_string(format!("{PROJECT}/{file}")).expect("the file");
    let mut graph = Graph::from_json(&text).expect("a graph");
    let links = &mut graph.links;
    links.retain(|link| !inputs.contains(&link.to.1.as_str()));
    graph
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
    let folder = tempfile::tempdir().expect("a folder");
    let textures = folder.path().join("textures");
    std::fs::create_dir(&textures).expect("a folder");
    for file in std::fs::read_dir(format!("{PROJECT}/textures")).expect("textures") {
        let file = file.expect("a file");
        std::fs::copy(file.path(), textures.join(file.file_name())).expect("a copy");
    }
    let fern = Model::read(format!("{PROJECT}/models/fern.glb")).expect("the model");
    println!("  {:<34} {:>6} {:>7}", "what", "cpu", "draw");
    for (what, is_wall, file, left_out) in [
        (
            "ferns without holes",
            false,
            "materials/fern.amaterial",
            &["moved"][..],
        ),
        (
            "ferns with holes",
            false,
            "materials/fern.amaterial",
            &["moved"][..],
        ),
        (
            "ferns with holes, in the wind",
            false,
            "materials/fern.amaterial",
            &[],
        ),
        (
            "wall with colour",
            true,
            "materials/bricks.amaterial",
            &["normal", "texture"],
        ),
        (
            "10,000 boxes of glass",
            false,
            "materials/glass.amaterial",
            &[],
        ),
        ("wall of glass", true, "materials/glass.amaterial", &[]),
        (
            "wall of cobbles with leaves",
            true,
            "materials/cobbles.amaterial",
            &[],
        ),
        (
            "wall with rain on cobbles",
            true,
            "materials/puddles.amaterial",
            &[],
        ),
        (
            "wall with layers for paint",
            true,
            "materials/painted-cobbles.amaterial",
            &[],
        ),
        (
            "the same, painted all over",
            true,
            "materials/painted-cobbles.amaterial",
            &[],
        ),
        (
            "wall with bumps and depth",
            true,
            "materials/bricks.amaterial",
            &[],
        ),
    ] {
        let mut graph = without(
            file,
            if is_wall {
                &left_out[..left_out.len().min(1)]
            } else {
                left_out
            },
        );
        if is_wall && !left_out.is_empty() {
            // Without depth: the coordinates go straight to the colour.
            let deep: Vec<u64> = (graph.nodes.iter())
                .filter(|node| node.kind == "parallax")
                .map(|node| node.id)
                .collect();
            graph.links.retain(|link| !deep.contains(&link.from.0));
        }
        if what.contains("without holes") {
            graph.set(8, "holes", "no".into());
        }
        for used in [
            "materials/cobbles.amaterial",
            "materials/moss.amaterial",
            "materials/snow.amaterial",
            "nodes/raindrops.wgsl",
        ] {
            let to = folder.path().join(used);
            std::fs::create_dir_all(to.parent().expect("a folder")).expect("a folder");
            std::fs::copy(format!("{PROJECT}/{used}"), to).expect("a file of the example");
        }
        std::fs::write(folder.path().join("bench.amaterial"), graph.to_json()).expect("a file");
        let mut app = App::new();
        app.add_gem(SceneFileGem::default());
        if !app.world().contains_resource::<Scene>() {
            app.add_gem(SceneGem);
        }
        app.add_gem(MaterialGem);
        Picture::set_up(&mut app, &gpu);
        app.insert_resource(WaitsForKinds);
        app.run_ticks(0).expect("it begins");
        let world = app.world_mut();
        show(world, &SceneFile::default(), folder.path());
        let mut scene = world.resource_mut::<Scene>();
        let wears = Wears {
            file: "bench.amaterial".into(),
            parts: Vec::new(),
        };
        if is_wall {
            let mesh = Mesh::cuboid(Vec3::new(8.0, 5.0, 0.2), MaterialId::default());
            let mesh = scene.add_mesh(&mesh).expect("a wall");
            let place = Transform::at(Vec3::new(0.0, 1.6, 0.0));
            let wall = world.spawn((MeshInstance(mesh), wears, place)).id();
            if what.contains("painted all over") {
                let mut paint = Paint::new(0.05);
                let mut at = |x: f32, y: f32, kind| {
                    let brush = Brush {
                        radius: 1.0,
                        kind,
                        strength: 0.7,
                        ..Brush::default()
                    };
                    let [a, b, c, d] = [[-4.0, -2.5], [4.0, -2.5], [4.0, 2.5], [-4.0, 2.5]]
                        .map(|[x, y]| Vec3::new(x, y, 0.1));
                    paint.dab(Vec3::new(x, y, 0.1), &brush, &[[a, b, c], [a, c, d]]);
                };
                for i in 0..160_u8 {
                    let [x, y] = [i % 16, i / 16].map(f32::from);
                    at(x * 0.5 - 3.75, y * 0.5 - 2.25, usize::from(i % 4));
                }
                println!("  {} kB of paint", paint.size() / 1000);
                world.entity_mut(wall).insert(paint);
            }
        } else {
            let mesh = if what.ends_with("glass") {
                let one = Mesh::cuboid(Vec3::splat(0.4), MaterialId::default());
                scene.add_mesh(&one).expect("a box")
            } else {
                scene.add_model(fern.clone()).expect("a fern")
            };
            for i in 0..10_000_u16 {
                let [x, z] = [i % 100, i / 100].map(f32::from);
                let turn = Quat::from_rotation_y(f32::from(i) * 2.4);
                let place = Transform {
                    rotation: turn,
                    ..Transform::at(Vec3::new(x - 49.5, 0.0, 2.0 - z) * 0.6)
                };
                world.spawn((MeshInstance(mesh), wears.clone(), place));
            }
        }
        let eye = Vec3::new(0.0, 1.6, 3.0);
        let look = Vec3::new(0.0, if is_wall { 1.6 } else { 0.4 }, 0.0);
        world.spawn((Camera::default(), Transform::at(eye).looking_at(look)));
        world.insert_resource(Screen::of(SIZE));
        world.resource_mut::<RenderGraph>().time_passes(&gpu);
        let mut times = [const { Vec::new() }; 2];
        for frame in 0..80 {
            let world = app.world_mut();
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
            if frame < 20 {
                times[0].clear();
                continue;
            }
            let [mut solid, mut clear] = [0.0; 2];
            for (name, [from, to]) in passes {
                match name {
                    OPAQUE_PASS => solid = to - from,
                    SEE_THROUGH_PASS => clear = to - from,
                    _ => {}
                }
            }
            times[1].push(solid + clear);
        }
        let mistake = app
            .world()
            .resource::<Materials>()
            .mistake("bench.amaterial");
        assert_eq!(mistake, None);
        let [cpu, draw] = times.each_mut().map(|t| middle(t));
        println!("  {what:<34} {cpu:>6.2} {draw:>7.2}");
    }
}
