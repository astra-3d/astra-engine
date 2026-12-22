//! The client of the skirmish.
//!
//! ```sh
//! cargo run --release -p skirmish-server
//! cargo run --release -p skirmish-client -- --player 1
//! cargo run --release -p skirmish-client -- --player 2
//! ```
//!
//! Click on the ground to send all your units there. Click on one of them first to send only
//! that one, and press Escape to have all of them again. W, A, S, D, Q, E, the wheel and the
//! right and middle mouse buttons move the camera. Your units are yellow.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use ae_gem_net::{ClientConfig, ClientLink};
use ae_gem_replication::{NetId, Replicated, ReplicationSet, ToServer};
use ae_gem_strategic_camera_client::{StrategicCamera, StrategicCameraGem};
use astra_engine_client::ecs::system::SystemParam;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};
use skirmish_shared::{CERTIFICATE, EDGE, Look, March, SERVER_NAME, Unit, app, argument, protocol};

/// The number of this player.
#[derive(Resource)]
struct Me(u64);

/// Only this unit gets the next orders, or all.
#[derive(Resource, Default)]
struct Selected(Option<Entity>);

#[derive(Resource)]
struct Looks {
    own: MeshId,
    wanderer: MeshId,
    others: Vec<MeshId>,
}

fn set_the_scene(mut commands: Commands, mut scene: ResMut<Scene>) -> Result {
    let mut material = |base_color| {
        scene.add_material(Material {
            base_color,
            ..Material::default()
        })
    };
    let grass = [[0.15, 0.20, 0.08, 1.0], [0.13, 0.18, 0.07, 1.0]].map(&mut material);
    let own = material([0.90, 0.60, 0.05, 1.0]);
    let wanderer = material([0.35, 0.33, 0.30, 1.0]);
    let others = [
        [0.70, 0.06, 0.05, 1.0],
        [0.05, 0.20, 0.75, 1.0],
        [0.45, 0.05, 0.60, 1.0],
        [0.02, 0.50, 0.55, 1.0],
    ]
    .map(&mut material);

    // Squares of two shades, so that movement can be seen.
    const SQUARE: f32 = 64.0;
    let size = Vec3::new(SQUARE, 1.0, SQUARE);
    let ground = [
        scene.add_mesh(&Mesh::cuboid(size, grass[0]))?,
        scene.add_mesh(&Mesh::cuboid(size, grass[1]))?,
    ];
    let half = (EDGE / SQUARE).ceil() as i32;
    for (x, z) in (-half..half).flat_map(|x| (-half..half).map(move |z| (x, z))) {
        let middle = Vec3::new(x as f32 + 0.5, 0.0, z as f32 + 0.5) * SQUARE - Vec3::Y * 0.5;
        let at = Position::new(Sector::ORIGIN, middle);
        let kind = ground[(x + z).rem_euclid(2) as usize];
        commands.spawn((MeshInstance(kind), at.sector, Transform::at(at.local)));
    }
    let mut body = |material| scene.add_mesh(&Mesh::cuboid(Vec3::new(1.2, 4.0, 2.0), material));
    commands.insert_resource(Looks {
        own: body(own)?,
        wanderer: body(wanderer)?,
        others: others.into_iter().map(body).collect::<Result<_, _>>()?,
    });
    commands.spawn(StrategicCamera::default());
    Ok(())
}

fn dress_units(
    mut commands: Commands,
    looks: Res<Looks>,
    me: Res<Me>,
    new: Query<(Entity, &Unit), Added<Unit>>,
) {
    for (entity, unit) in &new {
        let look = match unit.owner {
            0 => looks.wanderer,
            owner if owner == me.0 => looks.own,
            owner => looks.others[owner as usize % looks.others.len()],
        };
        let look = (MeshInstance(look), Smooth::default());
        commands.entity(entity).insert(look);
    }
}

/// Goes to the units of this player when they appear for the first time.
fn go_home(
    mut is_home: Local<bool>,
    me: Res<Me>,
    units: Query<(&Unit, &Sector, &Transform), With<Replicated>>,
    mut cameras: Query<&mut StrategicCamera>,
) {
    let mut own = units.iter().filter(|(unit, ..)| unit.owner == me.0);
    if !*is_home
        && let Some((_, sector, transform)) = own.next()
        && let Ok(mut camera) = cameras.single_mut()
    {
        *camera = StrategicCamera::at(Position::new(*sector, transform.translation), 120.0);
        *is_home = true;
    }
}

/// Tells the server where the player looks, when that has changed.
fn look(
    mut last: Local<Option<Position>>,
    units: Query<(), With<Unit>>,
    cameras: Query<&StrategicCamera>,
    mut server: ResMut<ToServer>,
) {
    let Ok(camera) = cameras.single() else { return };
    let at = camera.pose().focus;
    // Before anything is seen, the server knows better where that is.
    if units.is_empty() || last.is_some_and(|last| (at - last).length() < 2.0) {
        return;
    }
    server.send(&Look { at: at.into() });
    *last = Some(at);
}

#[derive(SystemParam)]
struct Pointer<'w, 's> {
    input: Res<'w, Input>,
    window: Res<'w, MainWindow>,
    picker: Picker<'w, 's>,
}

fn give_orders(
    pointer: Pointer,
    me: Res<Me>,
    units: Query<(Entity, &NetId, &Unit)>,
    mut selected: ResMut<Selected>,
    mut server: ResMut<ToServer>,
) {
    let Pointer {
        input,
        window,
        picker,
    } = pointer;
    if input.key_just_pressed(KeyCode::Escape) {
        selected.0 = None;
    }
    let is_click = input.button_just_pressed(MouseButton::Left);
    let Some(pixel) = input.pointer().filter(|_| is_click) else {
        return;
    };
    let Some((from, direction)) = picker.ray(window.size(), pixel) else {
        return;
    };
    let own = || units.iter().filter(|(_, _, unit)| unit.owner == me.0);
    if let Some(hit) = picker.cast(from, direction, 20_000.0)
        && own().any(|(entity, ..)| entity == hit.entity)
    {
        selected.0 = Some(hit.entity);
        return;
    }
    // The ground is level, at height 0.
    let height = (from - Position::default()).y;
    if direction.y >= 0.0 {
        return;
    }
    let to = from + direction * (height / -direction.y);
    // It can be gone in the meantime.
    let selected = selected
        .0
        .filter(|&chosen| own().any(|(entity, ..)| entity == chosen));
    let chosen = own().filter(|(entity, ..)| selected.is_none_or(|one| one == *entity));
    let units: Vec<NetId> = chosen.map(|(_, id, _)| *id).collect();
    if !units.is_empty() {
        server.send(&March {
            units,
            to: to.into(),
        });
    }
}

fn main() -> Result<AppExit, Box<dyn std::error::Error>> {
    log::init();
    let address: SocketAddr = argument("--address", "127.0.0.1:7777".parse()?)?;
    let player: u64 = argument("--player", 1)?;
    let certificate = std::fs::read(argument("--certificate", CERTIFICATE.to_owned())?)
        .map_err(|error| format!("start the server first, in the same folder: {error}"))?;
    let link = ClientLink::connect(ClientConfig {
        address,
        name: SERVER_NAME.into(),
        certificate,
        protocol: protocol(),
        token: player.to_le_bytes().to_vec(),
        congestion: Default::default(),
    })?;

    let mut app = app();
    app.add_gem(StrategicCameraGem)
        .insert_resource(link)
        .insert_resource(Me(player))
        .init_resource::<Selected>()
        .add_systems(Startup, set_the_scene)
        .add_systems(
            FixedUpdate,
            (dress_units, go_home, look)
                .chain()
                .after(ReplicationSet::Receive),
        );
    let picture: String = argument("--screenshot", String::new())?;
    if picture.is_empty() {
        app.add_gem(ClientGem::default())
            .add_systems(Update, give_orders);
        return Ok(app.run());
    }
    // Without a window: plays for a few seconds and saves what it sees.
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, &Gpu::headless()?);
    app.run_ticks(1)?;
    let start = Instant::now();
    let mut last = start;
    while start.elapsed() < Duration::from_secs(4) {
        std::thread::sleep(Duration::from_millis(16));
        app.frame(last.elapsed());
        last = Instant::now();
    }
    Picture::take(&mut app, [1280, 720]).save(&picture)?;
    Ok(AppExit::Success)
}
