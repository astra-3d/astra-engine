//! What brushes cost the CPU, also when thousands of things are painted in every picture.
//!
//! ```sh
//! cargo bench -p ae-gem-material-client --bench paint
//! ```
//!
//! Cells are 5 cm wide. Milliseconds, the middle of 100 times.

use std::time::Instant;

use ae_gem_material_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{MaterialId, Picture, Primitive, SceneGem, Vertex};
use astra_engine_client::scene::{SceneFile, SceneFileGem, show};

fn middle(mut times: Vec<f64>) -> f64 {
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

/// 4 m wide, of 65,536 triangles.
fn ball(material: MaterialId) -> Mesh {
    const AROUND: u16 = 256;
    const UP: u16 = 128;
    let mut mesh = Mesh::default();
    let mut indices = Vec::new();
    for i in 0..=UP {
        for j in 0..=AROUND {
            let [up, around] = [
                f32::from(i) / f32::from(UP),
                f32::from(j) / f32::from(AROUND),
            ];
            let (y, x) = ((up - 0.5) * std::f32::consts::PI).sin_cos();
            let (s, c) = (around * std::f32::consts::TAU).sin_cos();
            let normal = Vec3::new(c * x, y, s * x);
            mesh.vertices.push(Vertex {
                position: (normal * 2.0).into(),
                normal: normal.into(),
                uv: [around, up],
            });
            if i < UP && j < AROUND {
                let a = u32::from(i) * u32::from(AROUND + 1) + u32::from(j);
                let b = a + u32::from(AROUND) + 1;
                indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    mesh.primitives = vec![Primitive { indices, material }];
    mesh
}

fn main() {
    let gpu = Gpu::headless().expect("a GPU");
    println!("{}", gpu.summary());
    let folder = tempfile::tempdir().expect("a folder");
    let mut graph = Graph::default();
    let [surface, own] = ["surface", "paint"].map(|kind| graph.add(kind));
    graph.link((own, "first"), (surface, "color"));
    std::fs::write(folder.path().join("a.amaterial"), graph.to_json()).expect("a file");
    let mut app = App::new();
    app.add_gem(SceneFileGem::default());
    if !app.world().contains_resource::<Scene>() {
        app.add_gem(SceneGem);
    }
    app.add_gem(MaterialGem);
    Picture::set_up(&mut app, &gpu);
    app.run_ticks(0).expect("it begins");
    let world = app.world_mut();
    show(world, &SceneFile::default(), folder.path());
    let add = |world: &mut World, mesh: &Mesh, at| {
        let mesh = world.resource_mut::<Scene>().add_mesh(mesh);
        let wears = Wears {
            file: "a.amaterial".into(),
            parts: Vec::new(),
        };
        let mesh = MeshInstance(mesh.expect("a mesh"));
        world.spawn((mesh, wears, Transform::at(at))).id()
    };
    let white = MaterialId::default();
    let ground = Mesh::cuboid(Vec3::new(200.0, 1.0, 200.0), white);
    let ground = add(world, &ground, Vec3::ZERO);
    let ball = add(world, &ball(white), Vec3::Y * 5.0);
    let place = |x, y, z| Position::new(Sector::ORIGIN, Vec3::new(x, y, z));
    for (what, thing, radius) in [
        ("ground, 0.1 m", ground, 0.1),
        ("ground, 0.5 m", ground, 0.5),
        ("ground, 3 m", ground, 3.0),
        ("65,000 triangles, 0.5 m", ball, 0.5),
    ] {
        let brush = Brush {
            radius,
            ..Brush::default()
        };
        world.entity_mut(thing).insert(Paint::new(0.05));
        world.run_schedule(Render);
        let [mut dabs, mut sends] = [const { Vec::new() }; 2];
        for i in 0..100_u8 {
            let along = f32::from(i) * radius * 0.25;
            let at = if thing == ground {
                place(along, 0.5, 0.0)
            } else {
                let (s, c) = (along * 0.5).sin_cos();
                place(c * 2.0, 5.0, s * 2.0)
            };
            let before = Instant::now();
            assert!(paint(world, thing, at, &brush), "{what}");
            dabs.push(before.elapsed().as_secs_f64() * 1e3);
            let before = Instant::now();
            world.run_schedule(Render);
            sends.push(before.elapsed().as_secs_f64() * 1e3);
        }
        let own = world.get::<Paint>(thing).expect("it was painted");
        let before = Instant::now();
        let file = own.to_bytes().len();
        let saved = before.elapsed().as_secs_f64() * 1e3;
        let [dab, send] = [dabs, sends].map(middle);
        let size = own.size() / 1000;
        println!(
            "{what:<26} touch {dab:.3}, picture {send:.3}, {size} kB, saved in {saved:.1} as {} kB",
            file / 1000
        );
    }
    // Thousands that are hit in every picture.
    let one = Mesh::cuboid(Vec3::ONE, white);
    let mesh = world.resource_mut::<Scene>().add_mesh(&one).expect("a box");
    let all: Vec<Entity> = (0..10_000_u16)
        .map(|i| {
            let [x, z] = [i % 100, i / 100].map(f32::from);
            let wears = Wears {
                file: "a.amaterial".into(),
                parts: Vec::new(),
            };
            let place = Transform::at(Vec3::new(x * 2.0, 0.0, z * 2.0));
            world
                .spawn((MeshInstance(mesh), wears, place, Paint::new(0.05)))
                .id()
        })
        .collect();
    let brush = Brush {
        radius: 0.1,
        strength: 0.05,
        ..Brush::default()
    };
    let before = Instant::now();
    for (i, thing) in (0_u16..).zip(&all) {
        let [x, z] = [i % 100, i / 100].map(f32::from);
        paint(world, *thing, place(x * 2.0, 0.5, z * 2.0), &brush);
    }
    world.run_schedule(Render);
    println!(
        "10,000 get their first paint: {:.1}",
        before.elapsed().as_secs_f64() * 1e3
    );
    for count in [0, 100, 1_000, 10_000] {
        let [mut dabs, mut sends] = [const { Vec::new() }; 2];
        for frame in 0..31_u8 {
            let before = Instant::now();
            for (i, thing) in (0_u16..).zip(&all[..count]) {
                let [x, z] = [i % 100, i / 100].map(f32::from);
                let x = x * 2.0 + f32::from(frame % 8) * 0.04;
                paint(world, *thing, place(x, 0.5, z * 2.0), &brush);
            }
            dabs.push(before.elapsed().as_secs_f64() * 1e3);
            let before = Instant::now();
            world.run_schedule(Render);
            sends.push(before.elapsed().as_secs_f64() * 1e3);
        }
        let [dab, send] = [dabs, sends].map(middle);
        println!("{count:>6} touched in each picture: touch {dab:.3}, picture {send:.3}");
    }
}
