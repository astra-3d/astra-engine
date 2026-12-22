//! A field of boxes over many sectors, seen by the strategic camera.
//!
//! ```sh
//! cargo run --release -p ae-gem-strategic-camera-client --example strategic
//! cargo run --release -p ae-gem-strategic-camera-client --example strategic -- --screenshot view.png
//! ```

use ae_gem_strategic_camera_client::{StrategicCamera, StrategicCameraGem};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};

fn plant(mut commands: Commands, mut scene: ResMut<Scene>) -> Result {
    let material = |r, g, b| Material {
        base_color: [r, g, b, 1.0],
        ..Material::default()
    };
    let grass = [material(0.15, 0.20, 0.08), material(0.13, 0.18, 0.07)];
    let grass = grass.map(|m| scene.add_material(m));
    let wood = scene.add_material(material(0.45, 0.25, 0.14));
    let ground = [
        scene.add_mesh(&Mesh::cuboid(Vec3::new(1024.0, 1.0, 1024.0), grass[0]))?,
        scene.add_mesh(&Mesh::cuboid(Vec3::new(1024.0, 1.0, 1024.0), grass[1]))?,
    ];
    let house = scene.add_mesh(&Mesh::cuboid(Vec3::new(8.0, 6.0, 10.0), wood))?;
    // The sectors show as squares of two shades.
    for (x, z) in (-8..8).flat_map(|x| (-8..8).map(move |z| (x, z))) {
        let sector = Sector::new(x, z);
        let kind = ground[(x + z).rem_euclid(2) as usize];
        commands.spawn((MeshInstance(kind), sector, Transform::at(Vec3::Y * -0.5)));
        for i in 0..200_i32 {
            let place = |n: i32| ((i * n + x * 37 + z * 91).rem_euclid(1009) - 504) as f32;
            let place = Transform::at(Vec3::new(place(311), 3.0, place(577)));
            commands.spawn((MeshInstance(house), sector, place));
        }
    }
    commands.spawn(StrategicCamera::default());
    Ok(())
}

fn main() -> Result<AppExit, Box<dyn std::error::Error>> {
    log::init();
    let mut app = App::new();
    app.add_gem(StrategicCameraGem).add_systems(Startup, plant);
    let screenshot = std::env::args().skip_while(|a| a != "--screenshot").nth(1);
    let Some(path) = screenshot else {
        app.add_gem(ClientGem::default());
        return Ok(app.run());
    };
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, &Gpu::headless()?);
    app.run_ticks(1)?;
    app.frame(std::time::Duration::ZERO);
    Picture::take(&mut app, [1280, 720]).save(path)?;
    Ok(AppExit::Success)
}
