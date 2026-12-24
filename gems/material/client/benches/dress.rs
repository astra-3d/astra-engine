//! What materials on thousands of things cost the CPU.
//!
//! ```sh
//! cargo bench -p ae-gem-material-client
//! ```
//!
//! 10,000 things with 100 files, and then so many of them with values of their own that change in
//! every picture, with sending it all to the GPU. Milliseconds, the middle of 100 times.

use std::time::Instant;

use ae_gem_material_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{MaterialId, Picture, SceneGem};
use astra_engine_client::scene::{SceneFile, SceneFileGem, show};

fn main() {
    let folder = std::env::temp_dir().join(format!("astra-dress-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let mut graph = Graph::default();
    let surface = graph.add("surface");
    let glow = graph.add("own-color");
    graph.set(glow, "name", "Glow".into());
    graph.link((glow, "out"), (surface, "light"));
    std::fs::write(folder.join("glow.amaterial"), graph.to_json()).expect("a file");
    for i in 0..100 {
        let look = Look {
            from: "glow.amaterial".into(),
            values: [("Glow".to_owned(), Value::Number(i as f32 / 100.0))].into(),
        };
        let text = serde_json::to_string(&look).expect("nothing can fail");
        std::fs::write(folder.join(format!("{i}.amaterial")), text).expect("a file");
    }
    let mut app = App::new();
    app.add_gem(SceneFileGem::default());
    if !app.world().contains_resource::<Scene>() {
        app.add_gem(SceneGem);
    }
    app.add_gem(MaterialGem);
    Picture::set_up(&mut app, &Gpu::headless().expect("a GPU"));
    app.run_ticks(0).expect("it begins");
    let world = app.world_mut();
    show(world, &SceneFile::default(), &folder);
    let mesh = Mesh::cuboid(Vec3::ONE, MaterialId::default());
    let mesh = world.resource_mut::<Scene>().add_mesh(&mesh);
    let mesh = mesh.expect("a box");
    let all: Vec<Entity> = (0..10_000)
        .map(|i| {
            let wears = Wears {
                file: format!("{}.amaterial", i % 100),
                parts: Vec::new(),
            };
            world.spawn((MeshInstance(mesh), wears)).id()
        })
        .collect();
    let before = Instant::now();
    world.run_schedule(Render);
    println!("first       {:.3}", before.elapsed().as_secs_f64() * 1e3);
    for count in [0, 1_000, 10_000] {
        let mut times: Vec<f64> = (0..101)
            .map(|frame| {
                for entity in &all[..count] {
                    let value = Value::Number(frame as f32);
                    if let Some(mut own) = world.get_mut::<OwnValues>(*entity) {
                        *own.0.get_mut("Glow").expect("it is there") = value;
                    } else {
                        let own = OwnValues([("Glow".to_owned(), value)].into());
                        world.entity_mut(*entity).insert(own);
                    }
                }
                let before = Instant::now();
                world.run_schedule(Render);
                before.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!(
            "{count:>6} change {:.3}, worst {:.3}",
            times[50], times[100]
        );
    }
    std::fs::remove_dir_all(folder).expect("it is ours");
}
