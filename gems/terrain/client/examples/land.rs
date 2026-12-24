//! Mountains under the strategic camera. A click on the ground puts a house there, and a
//! click on a house takes it away.
//!
//! ```sh
//! cargo run --release -p ae-gem-terrain-client --example land
//! cargo run --release -p ae-gem-terrain-client --example land -- my/land
//! cargo run --release -p ae-gem-terrain-client --example land -- --screenshot view.png
//! ```
//!
//! With `--plain` it has colours only, and not the material `land.amaterial` of the example project.
//!
//! `my/land` is a folder made by the example `import` of `ae-gem-terrain`.

use std::io::Result;

use ae_gem_material_client::{MaterialGem, Materials};
use ae_gem_strategic_camera_client::{MoveCamera, StrategicCamera, StrategicCameraGem};
use ae_gem_terrain_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picker, Picture, SceneGem, WaitsForKinds};

const PROJECT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../crates/ae-editor/examples/project"
);

/// A number from 0 to 1 for every corner of a grid, and smooth ones between them.
fn noise(x: f64, z: f64) -> f64 {
    let corner = |x: f64, z: f64| {
        let mut n = (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        n = (n ^ (z as i64 as u64)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        n = (n ^ (n >> 29)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (n >> 40) as f64 / (1_u64 << 24) as f64
    };
    let (left, top) = (x.floor(), z.floor());
    let ease = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (across, down) = (ease(x - left), ease(z - top));
    let row = |z| corner(left, z) * (1.0 - across) + corner(left + 1.0, z) * across;
    row(top) * (1.0 - down) + row(top + 1.0) * down
}

struct Mountains;

impl Ground for Mountains {
    fn height(&self, x: f64, z: f64) -> f32 {
        let (mut sum, mut length, mut height) = (0.0, 3_000.0, 900.0);
        // Rough where it is high, and smooth in valleys.
        let mut rough = 1.0;
        for i in 0..11 {
            let away = f64::from(i) * 91.7;
            let ridge = 1.0 - (noise(x / length + away, z / length - away) * 2.0 - 1.0).abs();
            sum += ridge * ridge * height * rough;
            rough = (ridge * ridge * rough * 1.6).min(1.0);
            length *= 0.47;
            height *= 0.45;
        }
        sum as f32 - 250.0
    }

    fn layers(&self, x: f64, z: f64) -> [f32; 8] {
        let height = self.height(x, z);
        let slope = |other: f32| (other - height) / 6.0;
        let steep = slope(self.height(x + 6.0, z)).hypot(slope(self.height(x, z + 6.0)));
        let part = |from: f32, to: f32, v: f32| ((v - from) / (to - from)).clamp(0.0, 1.0);
        let rock = part(0.55, 0.85, steep);
        let snow = part(620.0, 760.0, height) * (1.0 - rock);
        let patches = noise(x / 160.0, z / 160.0) as f32;
        let forest = part(0.5, 0.6, patches) * part(450.0, 350.0, height) * (1.0 - rock);
        [1.0 - rock - snow, rock, 0.0, snow, forest, 0.0, 0.0, 0.0]
    }
}

impl Source for Mountains {
    type Ground<'a> = Self;

    fn ground(&self, _: [f64; 2], _: f64) -> Result<Self> {
        Ok(Self)
    }
}

/// What a click builds.
#[derive(Resource)]
struct House(MeshInstance);

fn set_up(mut commands: Commands, mut scene: ResMut<Scene>) {
    let wall = scene.add_material(Material {
        base_color: [0.65, 0.30, 0.16, 1.0],
        ..Material::default()
    });
    let mesh = scene.add_mesh(&Mesh::cuboid(Vec3::new(12.0, 10.0, 9.0), wall));
    commands.insert_resource(House(MeshInstance(mesh.expect("a box is a mesh"))));
    commands.spawn(StrategicCamera::at(Position::default(), 1_500.0));
}

/// Gives the land its material.
fn dress(
    mut scene: ResMut<Scene>,
    mut materials: ResMut<Materials>,
    mut land: ResMut<LandMaterial>,
) {
    materials.open(PROJECT.as_ref());
    land.0 = Some(materials.shared(&mut scene, "materials/land.amaterial"));
}

fn follow_ground(relief: Res<Relief>, mut cameras: Query<&mut StrategicCamera>) {
    for mut camera in &mut cameras {
        camera.follow_ground(|place| relief.height(place));
    }
}

fn click(
    mut commands: Commands,
    picker: Picker,
    relief: Res<Relief>,
    house: Res<House>,
    input: Res<Input>,
    window: Res<MainWindow>,
) {
    let (true, Some(pointer)) = (
        input.button_just_pressed(MouseButton::Left),
        input.pointer(),
    ) else {
        return;
    };
    let Some((from, direction)) = picker.ray(window.size(), pointer) else {
        return;
    };
    let ground = relief.cast(from, direction, 50_000.0);
    let reach = ground.map_or(50_000.0, |place| (place - from).length());
    if let Some(hit) = picker.cast(from, direction, reach) {
        commands.entity(hit.entity).despawn();
    } else if let Some(place) = ground {
        commands.spawn((
            house.0,
            place.sector,
            Transform::at(place.local + Vec3::Y * 4.0),
        ));
    }
}

fn main() -> std::result::Result<AppExit, Box<dyn std::error::Error>> {
    log::init();
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let count = arguments.len();
    arguments.retain(|a| a != "--plain");
    let is_plain = arguments.len() < count;
    // Deleted at the end.
    let folder = tempfile::tempdir()?;
    let land = match arguments.first() {
        Some(path) if path != "--screenshot" => Land::open(path)?,
        _ => {
            let area = Area {
                first: Sector::new(-6, -6),
                size: [12, 12],
            };
            cook(
                &Mountains,
                area,
                Scale::for_range(-300.0, 1_700.0),
                folder.path(),
            )?
        }
    };
    let mut app = App::new();
    app.add_gem(StrategicCameraGem)
        .add_gem(TerrainGem::new(land))
        .add_gem(MaterialGem)
        .add_systems(Startup, set_up)
        .add_systems(Update, follow_ground.before(MoveCamera));
    if !is_plain {
        app.add_systems(Startup, dress);
    }
    if arguments.first().is_none_or(|a| a != "--screenshot") {
        app.add_gem(ClientGem::default()).add_systems(Update, click);
        return Ok(app.run());
    }
    let path = arguments.get(1).ok_or("name the file for the picture")?;
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, &Gpu::headless()?);
    app.insert_resource(WaitsForKinds);
    app.run_ticks(1)?;
    loop {
        app.frame(std::time::Duration::from_millis(16));
        let picture = Picture::take(&mut app, [1280, 720]);
        let is_there = app.world().resource::<Relief>().height(Position::default());
        if app.world().resource::<Terrain>().is_settled() && is_there.is_some() {
            picture.save(path)?;
            return Ok(AppExit::Success);
        }
    }
}
