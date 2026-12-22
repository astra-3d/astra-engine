//! Shows a glTF model that turns around.
//!
//! ```sh
//! cargo run --release -p astra-engine-client --example model -- path/to/model.glb
//! cargo run --release -p astra-engine-client --example model -- model.glb --screenshot model.png
//! ```

use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};

#[derive(Resource)]
struct Loaded(Option<Model>);

#[derive(Component)]
struct Turning;

/// Puts the model at the origin and the camera where it sees all of it.
fn place(mut commands: Commands, mut scene: ResMut<Scene>, mut loaded: ResMut<Loaded>) -> Result {
    let model = loaded.0.take().ok_or("the model is placed once")?;
    let places = || model.mesh().vertices.iter().map(|v| Vec3::from(v.position));
    let low = places().fold(Vec3::INFINITY, Vec3::min);
    let high = places().fold(Vec3::NEG_INFINITY, Vec3::max);
    let (center, size) = (low.midpoint(high), low.distance(high));
    let mesh = scene.add_model(model)?;
    commands.spawn((MeshInstance(mesh), Transform::IDENTITY, Turning));
    commands.spawn((
        Camera {
            near: size * 0.01,
            ..Camera::default()
        },
        Transform::at(center + Vec3::new(0.5, 0.4, 1.0) * size).looking_at(center),
    ));
    Ok(())
}

fn turn(time: Res<FrameTime>, mut models: Query<&mut Transform, With<Turning>>) {
    for mut transform in &mut models {
        transform.rotation *= Quat::from_rotation_y(0.5 * time.delta.as_secs_f32());
    }
}

fn main() -> Result<AppExit, Box<dyn std::error::Error>> {
    log::init();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = arguments.first() else {
        return Err("name a .gltf or .glb file".into());
    };
    let mut app = App::new();
    app.insert_resource(Loaded(Some(Model::read(path)?)))
        .add_systems(Startup, place);
    let screenshot = arguments.iter().skip_while(|a| *a != "--screenshot").nth(1);
    let Some(path) = screenshot else {
        app.add_gem(ClientGem::default()).add_systems(Update, turn);
        return Ok(app.run());
    };
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, &Gpu::headless()?);
    app.run_ticks(1)?;
    Picture::take(&mut app, [1280, 720]).save(path)?;
    Ok(AppExit::Success)
}
