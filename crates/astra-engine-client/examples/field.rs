//! 100,000 boxes that the GPU culls and draws. Every hundredth one moves.
//!
//! ```sh
//! cargo run --release -p astra-engine-client --example field
//! cargo run --release -p astra-engine-client --example field -- --screenshot field.png
//! ```
//!
//! W, A, S and D move, the wheel changes the height, Escape closes the window.

use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};

#[derive(Component)]
struct Bobbing(f32);

fn plant(mut commands: Commands, mut scene: ResMut<Scene>) {
    let mut mesh = |color: [f32; 3], size| {
        let [r, g, b] = color;
        let material = scene.add_material(Material {
            base_color: [r, g, b, 1.0],
            ..Material::default()
        });
        scene
            .add_mesh(&Mesh::cuboid(size, material))
            .expect("a box is a valid mesh")
    };
    let ground = mesh([0.16, 0.20, 0.10], Vec3::new(4_000.0, 1.0, 4_000.0));
    let kinds = [
        mesh([0.10, 0.32, 0.12], Vec3::new(1.5, 5.0, 1.5)),
        mesh([0.18, 0.40, 0.10], Vec3::new(2.5, 3.0, 2.5)),
        mesh([0.50, 0.30, 0.18], Vec3::new(4.0, 3.0, 5.0)),
    ];
    commands.spawn((MeshInstance(ground), Transform::at(Vec3::Y * -0.5)));
    for i in 0..100_000_u32 {
        // Any fixed scrambling will do; it only has to look irregular.
        let noise = |n: u32| {
            let x = (i ^ n.wrapping_mul(0x9E37_79B9)).wrapping_mul(0x85EB_CA6B);
            f32::from(((x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35) >> 16) as u16) / 65_535.0
        };
        let place = Vec3::new(noise(1) - 0.5, 0.0, noise(2) - 0.5) * 3_000.0;
        let transform = Transform {
            translation: place + Vec3::Y * 2.0,
            rotation: Quat::from_rotation_y(noise(3) * 6.3),
            scale: Vec3::splat(0.7 + 0.6 * noise(4)),
        };
        let kind = if noise(5) < 0.9 { i % 2 } else { 2 };
        let mut entity = commands.spawn((MeshInstance(kinds[kind as usize]), transform));
        if i % 100 == 0 {
            entity.insert(Bobbing(noise(6) * 6.3));
        }
    }
    let eye = Vec3::new(0.0, 120.0, 260.0);
    commands.spawn((
        Camera::default(),
        Transform::at(eye).looking_at(Vec3::new(0.0, 0.0, 40.0)),
    ));
}

fn bob(time: Res<TickTime>, mut boxes: Query<(&Bobbing, &mut Transform)>) {
    let seconds = time.tick as f32 * time.delta.as_secs_f32();
    for (Bobbing(phase), mut transform) in &mut boxes {
        transform.translation.y = 4.0 + 2.0 * (seconds * 2.0 + phase).sin();
    }
}

fn fly(
    input: Res<Input>,
    time: Res<FrameTime>,
    mut camera: Single<&mut Transform, With<Camera>>,
    mut exit: ResMut<ExitRequest>,
) {
    if input.key_just_pressed(KeyCode::Escape) {
        exit.exit(AppExit::Success);
    }
    let axis = |plus, minus| f32::from(input.key(plus)) - f32::from(input.key(minus));
    let mut step = Vec3::new(
        axis(KeyCode::KeyD, KeyCode::KeyA),
        0.0,
        axis(KeyCode::KeyS, KeyCode::KeyW),
    ) * (150.0 * time.delta.as_secs_f32());
    step.y = -input.scroll()[1] * 4.0;
    if step != Vec3::ZERO {
        camera.translation += step;
        camera.translation.y = camera.translation.y.max(5.0);
    }
}

fn main() -> Result<AppExit, Box<dyn std::error::Error>> {
    log::init();
    let mut app = App::new();
    app.add_systems(Startup, plant)
        .add_systems(FixedUpdate, bob);
    let screenshot = std::env::args().skip_while(|a| a != "--screenshot").nth(1);
    let Some(path) = screenshot else {
        app.add_gem(ClientGem::default()).add_systems(Update, fly);
        return Ok(app.run());
    };
    app.add_gem(SceneGem);
    let gpu = Gpu::headless()?;
    Picture::set_up(&mut app, &gpu);
    app.run_ticks(1)?;
    let picture = Picture::take(&mut app, [1280, 720]);
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, picture.size[0], picture.size[1]);
    encoder.set_color(png::ColorType::Rgba);
    // Where nothing was drawn, the picture is transparent; show it as black.
    let pixels = picture
        .pixels
        .iter()
        .flat_map(|&[r, g, b, _]| [r, g, b, 255]);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&pixels.collect::<Vec<u8>>())?;
    Ok(AppExit::Success)
}
