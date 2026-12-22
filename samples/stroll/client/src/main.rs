//! The client of the stroll.
//!
//! ```sh
//! cargo run --release -p stroll-client -- --delay 100 --loss 2
//! ```
//!
//! runs a server of its own behind a pretended network, with that many milliseconds each way
//! and that part of all packets lost. To play with others:
//!
//! ```sh
//! cargo run --release -p stroll-server
//! cargo run --release -p stroll-client -- --player 1
//! cargo run --release -p stroll-client -- --player 2
//! ```
//!
//! W, A, S and D walk, Space jumps, and holding the right mouse button looks around.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use ae_gem_net::{ClientConfig, ClientLink, Conditions, PlayerId, Rehearsal};
use ae_gem_replication::{Driven, Pilot, ReplicationSet};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};
use stroll_shared::{
    CERTIFICATE, EDGE, PILLAR, Person, RulesGem, SERVER_NAME, Walker, app, argument, pillars,
    protocol,
};

/// Runs a server in this program, behind a bad network.
fn rehearse(delay: Duration, loss: f32) -> ClientLink {
    let mut server = app();
    server.add_gem(RulesGem);
    let tick = server.world().resource::<TickTime>().delta;
    let (mut network, link) = Rehearsal::new(Conditions {
        delay: (delay.as_secs_f32() / tick.as_secs_f32()).round() as u32,
        jitter: 1,
        loss,
    });
    network.set_step(tick);
    server.insert_resource(link);
    let client = network.connect(PlayerId(1));
    std::thread::spawn(move || {
        let start = Instant::now();
        for i in 1.. {
            if let Err(errors) = server.run_ticks(1) {
                log::error!(%errors, "the server has stopped");
                return;
            }
            network.step();
            std::thread::sleep((tick * i).saturating_sub(start.elapsed()));
        }
    });
    client
}

fn connect() -> Result<ClientLink, Box<dyn std::error::Error>> {
    let address: SocketAddr = argument("--address", "127.0.0.1:7778".parse()?)?;
    let player: u64 = argument("--player", 1)?;
    let certificate = std::fs::read(CERTIFICATE)
        .map_err(|error| format!("start the server first, in the same folder: {error}"))?;
    Ok(ClientLink::connect(ClientConfig {
        address,
        name: SERVER_NAME.into(),
        certificate,
        protocol: protocol(),
        token: player.to_le_bytes().to_vec(),
        congestion: Default::default(),
    })?)
}

#[derive(Resource)]
struct Looks(Vec<MeshId>);

/// Where the player looks, in radians.
#[derive(Resource)]
struct View {
    yaw: f32,
    pitch: f32,
}

fn set_the_scene(mut commands: Commands, mut scene: ResMut<Scene>) -> Result {
    let mut material = |[r, g, b]: [f32; 3]| {
        scene.add_material(Material {
            base_color: [r, g, b, 1.0],
            ..Material::default()
        })
    };
    let grass = [[0.15, 0.20, 0.08], [0.12, 0.17, 0.065]].map(&mut material);
    let stone = material([0.40, 0.38, 0.35]);
    let clothes = [
        [0.90, 0.60, 0.05],
        [0.70, 0.06, 0.05],
        [0.05, 0.20, 0.75],
        [0.45, 0.05, 0.60],
        [0.02, 0.50, 0.55],
    ]
    .map(&mut material);
    const SQUARE: f32 = 4.0;
    let size = Vec3::new(SQUARE, 1.0, SQUARE);
    let ground = [
        scene.add_mesh(&Mesh::cuboid(size, grass[0]))?,
        scene.add_mesh(&Mesh::cuboid(size, grass[1]))?,
    ];
    let half = (EDGE / SQUARE).ceil() as i32;
    for (x, z) in (-half..half).flat_map(|x| (-half..half).map(move |z| (x, z))) {
        let middle = Vec3::new(x as f32 + 0.5, 0.0, z as f32 + 0.5) * SQUARE;
        let kind = ground[(x + z).rem_euclid(2) as usize];
        // The mesh of a person has its middle at the feet, so the ground is lower.
        commands.spawn((MeshInstance(kind), Transform::at(middle - Vec3::Y * 1.4)));
    }
    let pillar = scene.add_mesh(&Mesh::cuboid(Vec3::new(PILLAR, 6.0, PILLAR), stone))?;
    for [x, z] in pillars() {
        commands.spawn((MeshInstance(pillar), Transform::at(Vec3::new(x, 2.1, z))));
    }
    let person = |material| scene.add_mesh(&Mesh::cuboid(Vec3::new(0.8, 1.8, 0.5), material));
    commands.insert_resource(Looks(
        clothes.into_iter().map(person).collect::<Result<_, _>>()?,
    ));
    // It moves with the ticks, like the character, so both are drawn at the same time.
    commands.spawn((Camera::default(), Transform::IDENTITY, Smooth::default()));
    Ok(())
}

fn dress(mut commands: Commands, looks: Res<Looks>, new: Query<(Entity, &Person), Added<Person>>) {
    for (entity, person) in &new {
        let look = looks.0[person.0 as usize % looks.0.len()];
        let look = (MeshInstance(look), Smooth::default());
        commands.entity(entity).insert(look);
    }
}

fn control(input: Res<Input>, mut view: ResMut<View>, mut pilot: ResMut<Pilot<Walker>>) {
    if input.button(MouseButton::Right) {
        let [x, y] = input.motion();
        view.yaw -= x * 0.004;
        view.pitch = (view.pitch + y * 0.004).clamp(0.05, 1.3);
    }
    let held = |key| f32::from(u8::from(input.key(key)));
    let right = held(KeyCode::KeyD) - held(KeyCode::KeyA);
    let back = held(KeyCode::KeyS) - held(KeyCode::KeyW);
    let way = Quat::from_rotation_y(view.yaw) * Vec3::new(right, 0.0, back);
    let way = way.clamp_length_max(1.0);
    pilot.input.walk(way.x, way.z);
    pilot.input.jump |= input.key_just_pressed(KeyCode::Space);
}

/// The character of this player.
type Own = (With<Driven>, Without<Camera>);

/// Stays behind the character of this player.
fn follow(
    view: Res<View>,
    driven: Query<(&Sector, &Transform), Own>,
    mut cameras: Query<(&mut Sector, &mut Transform), With<Camera>>,
) {
    let (Ok((sector, body)), Ok(mut camera)) = (driven.single(), cameras.single_mut()) else {
        return;
    };
    let turn = Quat::from_rotation_y(view.yaw) * Quat::from_rotation_x(-view.pitch);
    let head = Position::new(*sector, body.translation) + Vec3::Y;
    let at = head + turn * Vec3::Z * 9.0;
    *camera.0 = at.sector;
    *camera.1 = Transform {
        rotation: turn,
        ..Transform::at(at.local)
    };
}

/// Says now and then how prediction does.
fn report(time: Res<TickTime>, pilot: Res<Pilot<Walker>>, mut largest: Local<f32>) {
    *largest = largest.max(pilot.last_correction());
    if time.tick.is_multiple_of(300) && pilot.entity().is_some() {
        let correction_cm = (*largest * 100.0).round();
        log::info!(ticks_ahead = pilot.lead(), correction_cm, "prediction");
        *largest = 0.0;
    }
}

fn main() -> Result<AppExit, Box<dyn std::error::Error>> {
    log::init();
    let delay: f32 = argument("--delay", -1.0)?;
    let loss: f32 = argument("--loss", 0.0)?;
    let link = if delay >= 0.0 {
        let delay = Duration::from_secs_f32(delay.min(1_000.0) / 1_000.0);
        rehearse(delay, (loss / 100.0).clamp(0.0, 0.9))
    } else {
        connect()?
    };
    let mut app = app();
    app.insert_resource(link)
        .insert_resource(View {
            yaw: 0.0,
            pitch: 0.4,
        })
        .add_systems(Startup, set_the_scene)
        .add_systems(
            FixedUpdate,
            (dress, follow, report).chain().after(ReplicationSet::Drive),
        );
    let picture: String = argument("--screenshot", String::new())?;
    if picture.is_empty() {
        app.add_gem(ClientGem::default())
            .add_systems(Update, control);
        return Ok(app.run());
    }
    // Without a window: walks for a few seconds and saves what it sees.
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, &Gpu::headless()?);
    app.run_ticks(1)?;
    let start = Instant::now();
    let mut last = start;
    while start.elapsed() < Duration::from_secs(6) {
        let mut pilot = app.world_mut().resource_mut::<Pilot<Walker>>();
        pilot.input.walk(0.3, -1.0);
        std::thread::sleep(Duration::from_millis(8));
        app.frame(last.elapsed());
        last = Instant::now();
    }
    Picture::take(&mut app, [1280, 720]).save(&picture)?;
    Ok(AppExit::Success)
}
