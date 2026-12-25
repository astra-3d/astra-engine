//! Balls from smooth to rough, of metal and of plastic, under the sky.
//!
//! ```sh
//! cargo run --release -p ae-gem-atmosphere-client --example mirrors -- mirrors.png 15
//! ```
//!
//! The number is the hour of the day.

use ae_gem_atmosphere_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{MaterialId, Picture, Primitive, SceneGem, Vertex};

/// One metre wide.
fn ball(material: MaterialId) -> Mesh {
    const ROUND: u32 = 96;
    const HIGH: u32 = 48;
    let mut mesh = Mesh::default();
    let mut indices = Vec::new();
    for y in 0..=HIGH {
        for x in 0..=ROUND {
            let [u, v] = [x as f32 / ROUND as f32, y as f32 / HIGH as f32];
            let (sin_v, cos_v) = (v * std::f32::consts::PI).sin_cos();
            let (sin_u, cos_u) = (u * std::f32::consts::TAU).sin_cos();
            let normal = Vec3::new(sin_v * cos_u, cos_v, -sin_v * sin_u);
            mesh.vertices.push(Vertex {
                position: (normal * 0.5).into(),
                normal: normal.into(),
                uv: [u, v],
            });
            if x < ROUND && y < HIGH {
                let first = y * (ROUND + 1) + x;
                let below = first + ROUND + 1;
                indices.extend([first, below, first + 1, first + 1, below, below + 1]);
            }
        }
    }
    mesh.primitives.push(Primitive { indices, material });
    mesh
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let file = args.next().unwrap_or("mirrors.png".into());
    let hour = args.next().map_or(Ok(15.0), |hour| hour.parse())?;
    let gpu = Gpu::headless()?;
    let mut app = App::new();
    app.add_gem(SceneGem).add_gem(AtmosphereGem);
    Picture::set_up(&mut app, &gpu);
    app.world_mut().resource_mut::<Sun>().direction = sun_direction(hour, 45.0, 10.0);
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let mut things = Vec::new();
    let ground = scene.add_material(Material {
        base_color: [0.22, 0.2, 0.17, 1.0],
        roughness: 0.9,
        ..Material::default()
    });
    let ground = scene.add_mesh(&Mesh::cuboid(Vec3::new(400.0, 0.1, 400.0), ground))?;
    things.push((MeshInstance(ground), Transform::at(Vec3::Y * -0.05)));
    for (row, (color, metallic)) in [
        ([1.0, 0.71, 0.29, 1.0], 1.0),
        ([0.9, 0.9, 0.92, 1.0], 1.0),
        ([0.5, 0.03, 0.02, 1.0], 0.0),
    ]
    .into_iter()
    .enumerate()
    {
        for i in 0..7_u8 {
            let material = scene.add_material(Material {
                base_color: color,
                roughness: (f32::from(i) / 6.0).max(0.03),
                metallic,
                ..Material::default()
            });
            let ball = scene.add_mesh(&ball(material))?;
            let place = Vec3::new(f32::from(i) * 1.15 - 3.45, 3.0 - row as f32 * 1.15, 0.0);
            things.push((MeshInstance(ball), Transform::at(place)));
        }
    }
    let world = app.world_mut();
    world.spawn_batch(things);
    let eye = Transform::at(Vec3::new(0.0, 2.0, 6.5)).looking_at(Vec3::Y * 1.8);
    world.spawn((Camera::default(), eye));
    Picture::take(&mut app, [1600, 900]).save(&file)?;
    println!("{file}");
    Ok(())
}
