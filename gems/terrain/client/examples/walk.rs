//! A walk over hills with 2,000 others, and boxes that roll down.
//!
//! ```sh
//! cargo run --release -p ae-gem-terrain-client --features physics --example walk
//! cargo run --release -p ae-gem-terrain-client --features physics --example walk -- --screenshot view.png
//! ```
//!
//! W, A, S and D walk, Shift runs, the space bar jumps, and moving the mouse with a held button
//! looks around.

use std::io::Result;

use ae_gem_atmosphere_client::{Atmosphere, AtmosphereGem};
use ae_gem_physics::{Body, Character, Collider, Footing, PhysicsGem, Shape, Simulate, Walk};
use ae_gem_terrain_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};

struct Hills;

impl Ground for Hills {
    fn height(&self, x: f64, z: f64) -> f32 {
        let wave = |a: f64, b: f64, length: f64| ((x * a + z * b) / length).sin();
        let large = wave(1.0, 0.3, 95.0) * wave(-0.4, 1.0, 120.0) * 22.0;
        let small = wave(0.7, 0.7, 23.0) * wave(-0.8, 0.5, 31.0) * 3.0;
        (large + small + wave(0.2, 1.0, 9.0) * 0.4) as f32
    }

    fn layers(&self, x: f64, z: f64) -> [f32; 8] {
        let height = self.height(x, z);
        let slope = |other: f32| (other - height) / 2.0;
        let steep = slope(self.height(x + 2.0, z)).hypot(slope(self.height(x, z + 2.0)));
        let rock = ((steep - 0.55) / 0.25).clamp(0.0, 1.0);
        let sand = ((-12.0 - height) / 4.0).clamp(0.0, 1.0) * (1.0 - rock);
        [1.0 - rock - sand, rock, sand, 0.0, 0.0, 0.0, 0.0, 0.0]
    }
}

impl Source for Hills {
    type Ground<'a> = Self;

    fn ground(&self, _: [f64; 2], _: f64) -> Result<Self> {
        Ok(Self)
    }
}

/// Where the land begins, in metres from the middle of the world.
const CORNER: f64 = -1536.0;

fn on_ground(x: f32, z: f32, above: f32) -> Transform {
    let height = Hills.height(f64::from(x) - CORNER, f64::from(z) - CORNER);
    Transform::at(Vec3::new(x, height + above, z))
}

/// The one with the keys.
#[derive(Component)]
struct Player;

/// Walks somewhere, and after a while somewhere else.
#[derive(Component)]
struct Wanderer(f32);

/// How the camera is turned around the player, in radians.
#[derive(Resource)]
struct Look {
    around: f32,
    down: f32,
}

fn set_up(
    mut commands: Commands,
    mut scene: ResMut<Scene>,
    mut sun: ResMut<Sun>,
    mut air: ResMut<Atmosphere>,
) {
    sun.direction = Vec3::new(0.7, 0.45, 0.35);
    air.haze = 30.0;
    let mut thing = |size: Vec3, [r, g, b]: [f32; 3]| {
        let material = scene.add_material(Material {
            base_color: [r, g, b, 1.0],
            ..Material::default()
        });
        let mesh = scene.add_mesh(&Mesh::cuboid(size, material));
        MeshInstance(mesh.expect("a box is a mesh"))
    };
    let person = Vec3::new(0.6, 1.8, 0.4);
    let form = Collider::new(Shape::Capsule {
        radius: 0.35,
        height: 1.8,
    });
    let player = thing(person, [0.9, 0.55, 0.05]);
    let start = on_ground(0.0, 0.0, 1.0);
    let walker = (Character::default(), form.clone(), Smooth::default());
    commands.spawn((Player, walker.clone(), player, start));
    let looks = [[0.35, 0.05, 0.05], [0.05, 0.12, 0.35], [0.3, 0.3, 0.32]];
    let looks = looks.map(|color| thing(person, color));
    for i in 0..2000_u16 {
        let (sin, cos) = (f32::from(i) * 2.399_963).sin_cos();
        let far = 6.0 + f32::from(i).sqrt() * 2.5;
        let place = on_ground(cos * far, sin * far, 1.0);
        let look = looks[usize::from(i % 3)];
        commands.spawn((Wanderer(f32::from(i)), walker.clone(), look, place));
    }
    let side = Vec3::splat(1.2);
    let crates = thing(side, [0.45, 0.25, 0.1]);
    for i in 0..60_u8 {
        let (x, z) = (
            f32::from(i % 10) * 9.0 - 40.0,
            f32::from(i / 10) * 9.0 - 60.0,
        );
        let body = Body {
            mass: 40.0,
            ..Body::default()
        };
        let form = Collider::new(Shape::Box(side));
        commands.spawn((body, form, Smooth::default(), crates, on_ground(x, z, 5.0)));
    }
    // It moves in ticks like the player, or the player would tremble in the picture.
    commands.spawn((Camera::default(), Smooth::default(), start));
}

fn look_around(input: Res<Input>, mut look: ResMut<Look>) {
    if input.button(MouseButton::Left) || input.button(MouseButton::Right) {
        let [x, y] = input.motion();
        look.around -= x * 0.005;
        look.down = (look.down + y * 0.005).clamp(-0.2, 1.4);
    }
}

fn steer(
    input: Res<Input>,
    look: Res<Look>,
    mut players: Query<(&mut Walk, &mut Transform, &Footing), With<Player>>,
) {
    let held = |key| f32::from(u8::from(input.key(key)));
    let way = Vec3::new(
        held(KeyCode::KeyD) - held(KeyCode::KeyA),
        0.0,
        held(KeyCode::KeyS) - held(KeyCode::KeyW),
    );
    let way = Quat::from_rotation_y(look.around) * way.normalize_or_zero();
    let speed = if input.key(KeyCode::ShiftLeft) {
        9.0
    } else {
        4.0
    };
    for (mut walk, mut transform, footing) in &mut players {
        walk.velocity = way * speed;
        if input.key(KeyCode::Space) && footing.ground().is_some() {
            walk.jump(1.2);
        }
        if way != Vec3::ZERO {
            transform.rotation = Quat::from_rotation_y(way.x.atan2(way.z));
        }
    }
}

fn wander(time: Res<TickTime>, mut all: Query<(&mut Wanderer, &mut Walk, &mut Transform)>) {
    let delta = time.delta.as_secs_f32();
    all.par_iter_mut()
        .for_each(|(mut wanderer, mut walk, mut transform)| {
            wanderer.0 += delta * 0.15;
            let (sin, cos) = (wanderer.0 + (wanderer.0 * 1.7).sin() * 2.0).sin_cos();
            walk.velocity = Vec3::new(sin, 0.0, cos) * 1.8;
            transform.rotation = Quat::from_rotation_y(sin.atan2(cos));
        });
}

type Free = (With<Camera>, Without<Player>);

fn follow(
    look: Res<Look>,
    relief: Res<Relief>,
    players: Query<(&Sector, &Transform), With<Player>>,
    mut cameras: Query<(&mut Sector, &mut Transform), Free>,
) {
    let Ok((sector, player)) = players.single() else {
        return;
    };
    let turn = Quat::from_rotation_y(look.around) * Quat::from_rotation_x(-look.down);
    let head = Position::new(*sector, player.translation + Vec3::Y * 0.8);
    let mut place = head + turn * Vec3::Z * 7.0;
    // Never below the ground.
    if let Some(ground) = relief.height(place) {
        place.local.y = place.local.y.max(ground + 0.4);
    }
    for (mut sector, mut transform) in &mut cameras {
        *sector = place.sector;
        transform.translation = place.local;
        transform.rotation = turn;
    }
}

fn main() -> std::result::Result<AppExit, Box<dyn std::error::Error>> {
    log::init();
    // Deleted at the end.
    let folder = tempfile::tempdir()?;
    let area = Area {
        first: Sector::new(-1, -1),
        size: [3, 3],
    };
    let land = cook(&Hills, area, Scale::for_range(-40.0, 40.0), folder.path())?;
    let mut app = App::new();
    app.add_gem(PhysicsGem)
        .add_gem(SolidLandGem::new(land.clone()))
        .add_gem(TerrainGem::new(land))
        .add_gem(AtmosphereGem)
        .set_tick_rate(TickRate::new(60).expect("60 is a rate"))
        .insert_resource(Look {
            around: 0.6,
            down: 0.25,
        })
        .add_systems(Startup, set_up)
        .add_systems(Update, look_around)
        .add_systems(
            FixedUpdate,
            ((steer, wander).before(Simulate), follow.after(Simulate)),
        );
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.first().is_none_or(|a| a != "--screenshot") {
        app.add_gem(ClientGem::default());
        return Ok(app.run());
    }
    let path = arguments.get(1).ok_or("name the file for the picture")?;
    app.init_resource::<Input>().add_gem(SceneGem);
    Picture::set_up(&mut app, &Gpu::headless()?);
    app.run_ticks(1)?;
    loop {
        app.frame(std::time::Duration::from_millis(16));
        let picture = Picture::take(&mut app, [1280, 720]);
        let world = app.world();
        if world.resource::<Terrain>().is_settled() && world.resource::<TickTime>().tick > 240 {
            picture.save(path)?;
            return Ok(AppExit::Success);
        }
    }
}
