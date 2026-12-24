//! How long it takes until a change of a graph is seen, as somebody who edits it waits for it.
//!
//! ```sh
//! cargo bench -p ae-gem-material-client --bench change
//! ```
//!
//! Changes a number between the nodes, one that materials set themselves, and then adds a node each
//! time, which needs a new shader. Milliseconds until the picture with it is sent to the GPU, the
//! middle of 20 times.

use std::path::Path;
use std::time::Instant;

use ae_gem_material_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    Gpu, MaterialId, Picture, RenderGraph, SceneGem, Screen, WaitsForKinds, wgpu,
};
use astra_engine_client::scene::{SceneFile, SceneFileGem, show};

const SIZE: [u32; 2] = [640, 480];
const FILE: &str = "materials/lava.amaterial";

fn main() {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../crates/ae-editor/examples/project"
    );
    let folder = Path::new(folder);
    let text = std::fs::read_to_string(folder.join(FILE)).expect("the example");
    let mut graph = Graph::from_json(&text).expect("a graph");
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
    show(world, &SceneFile::default(), folder);
    let mesh = Mesh::cuboid(Vec3::ONE, MaterialId::default());
    let mesh = world.resource_mut::<Scene>().add_mesh(&mesh);
    let wears = Wears {
        file: FILE.into(),
        parts: Vec::new(),
    };
    world.spawn((
        MeshInstance(mesh.expect("a box")),
        Transform::default(),
        wears,
    ));
    let eye = Transform::at(Vec3::new(0.0, 1.0, 3.0)).looking_at(Vec3::ZERO);
    world.spawn((Camera::default(), eye));
    world.insert_resource(Screen::of(SIZE));
    let noise = graph.nodes.iter().find(|n| n.kind == "noise");
    let noise = noise.expect("one is in it").id;
    let own = graph.nodes.iter().find(|n| n.kind == "own-number");
    let own = own.expect("one is in it").id;
    let picture = |world: &mut World| {
        world.run_schedule(Update);
        world.run_schedule(Render);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        world.resource_scope(|world, mut graph: Mut<RenderGraph>| {
            let recorded = graph.record(world, &gpu, &mut encoder, &view, SIZE);
            recorded.expect("the passes fit together");
        });
        gpu.queue.submit([encoder.finish()]);
    };
    for _ in 0..10 {
        picture(world);
    }
    // Other numbers in each run, as systems keep shaders that they have seen.
    let start = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let start = start.map_or(0.5, |t| t.subsec_micros() as f32 / 1e6);
    let surface = graph.nodes.iter().find(|n| n.kind == "surface");
    let surface = surface.expect("one is in it").id;
    let mut last = own;
    for (what, node, key) in [
        ("number", noise, "size"),
        ("value", own, "value"),
        ("node", 0, ""),
    ] {
        let mut times: Vec<f64> = (0..20)
            .map(|i| {
                if what == "node" {
                    let new = graph.add("add");
                    graph.link((last, "out"), (new, "a"));
                    graph.link((new, "out"), (surface, "opacity"));
                    last = new;
                } else {
                    graph.set(node, key, (start + 1.0 + i as f32 * 0.013).into());
                }
                let contents = Contents::Graph(graph.clone());
                let before = Instant::now();
                world.resource_scope(|world, mut materials: Mut<Materials>| {
                    let mut scene = world.resource_mut::<Scene>();
                    materials.change(&mut scene, FILE, &contents);
                });
                picture(world);
                before.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!("{what} {:.2}, worst {:.2}", times[10], times[19]);
    }
}
