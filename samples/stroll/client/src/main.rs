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
//! The gold gate leads to a room of your own, or of up to four players, and back. Gold that
//! you find there comes along, and is stacked over your head.
//!
//! A red line on the ground of the town shows where one region ends and the next begins. They
//! are two worlds on the server, and apart from the line nobody should notice.
//!
//! W, A, S and D walk, Space jumps, and holding the right mouse button looks around.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use ae_gem_net::{ClientConfig, ClientLink, Conditions, PlayerId, Rehearsal};
use ae_gem_replication::{Driven, Pilot, ReplicationSet};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};
use stroll_shared::{
    BORDER, CERTIFICATE, GATE, Gold, PILLAR, Person, Place, SERVER_NAME, Shown, Walker, app,
    argument, protocol, worlds,
};

/// Runs a server in this program, behind a bad network.
fn rehearse(delay: Duration, loss: f32) -> ClientLink {
    let tick = app().world().resource::<TickTime>().delta;
    let (mut network, link) = Rehearsal::new(Conditions {
        delay: (delay.as_secs_f32() / tick.as_secs_f32()).round() as u32,
        jitter: 1,
        loss,
    });
    network.set_step(tick);
    let client = network.connect(PlayerId(1));
    std::thread::spawn(move || {
        let mut worlds = worlds(link, None);
        let start = Instant::now();
        for i in 1..=u32::MAX {
            worlds.step(tick);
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
struct Looks {
    people: Vec<MeshId>,
    /// Squares of the ground, of the town and of a room.
    grounds: [[MeshId; 2]; 2],
    pillar: MeshId,
    gate: MeshId,
    border: MeshId,
    gold: MeshId,
}

/// Part of the world that is not from the server.
#[derive(Component)]
struct Scenery;

/// A piece of gold over the head of someone.
#[derive(Component)]
struct Carried {
    by: Entity,
    number: u32,
}

const SQUARE: f32 = 4.0;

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
    let tiles = [[0.20, 0.13, 0.10], [0.15, 0.09, 0.07]].map(&mut material);
    let stone = material([0.40, 0.38, 0.35]);
    let yellow = material([1.0, 0.65, 0.05]);
    let red = material([0.60, 0.03, 0.02]);
    let clothes = [
        [0.55, 0.55, 0.60],
        [0.70, 0.06, 0.05],
        [0.05, 0.20, 0.75],
        [0.45, 0.05, 0.60],
        [0.02, 0.50, 0.55],
    ]
    .map(&mut material);
    let mut cuboid =
        |x, y, z, material| scene.add_mesh(&Mesh::cuboid(Vec3::new(x, y, z), material));
    let mut square = |material| cuboid(SQUARE, 1.0, SQUARE, material);
    let grounds = [
        [square(grass[0])?, square(grass[1])?],
        [square(tiles[0])?, square(tiles[1])?],
    ];
    let people = clothes.map(|material| cuboid(0.8, 1.8, 0.5, material));
    commands.insert_resource(Looks {
        people: people.into_iter().collect::<Result<_, _>>()?,
        grounds,
        pillar: cuboid(PILLAR, 6.0, PILLAR, stone)?,
        gate: cuboid(GATE * 2.0, 0.1, GATE * 2.0, yellow)?,
        border: cuboid(0.15, 0.1, Place::Town.edge() * 2.0, red)?,
        gold: cuboid(0.35, 0.35, 0.35, yellow)?,
    });
    // It moves with the ticks, like the character, so both are drawn at the same time.
    commands.spawn((Camera::default(), Transform::IDENTITY, Smooth::default()));
    Ok(())
}

/// The mesh of a person has its middle at the feet, so the ground is lower by this.
const FEET: f32 = 0.9;

/// Builds what is around the player anew in each world.
fn build_the_place(
    mut commands: Commands,
    looks: Res<Looks>,
    new: Query<&Place, Added<Place>>,
    old: Query<Entity, With<Scenery>>,
) {
    let Some(&place) = new.iter().next() else {
        return;
    };
    old.iter().for_each(|old| commands.entity(old).despawn());
    let half = (place.edge() / SQUARE).ceil() as i32;
    let ground = looks.grounds[place as usize];
    for (x, z) in (-half..half).flat_map(|x| (-half..half).map(move |z| (x, z))) {
        let middle = Vec3::new(x as f32 + 0.5, 0.0, z as f32 + 0.5) * SQUARE;
        let square = ground[(x + z).rem_euclid(2) as usize];
        let at = Transform::at(middle - Vec3::Y * (FEET + 0.5));
        commands.spawn((Scenery, MeshInstance(square), at));
    }
    for [x, z] in place.pillars() {
        let at = Transform::at(Vec3::new(x, 3.0 - FEET, z));
        commands.spawn((Scenery, MeshInstance(looks.pillar), at));
    }
    let at = Transform::at(place.gate() - Vec3::Y * (FEET - 0.05));
    commands.spawn((Scenery, MeshInstance(looks.gate), at));
    if place == Place::Town {
        let at = Transform::at(Vec3::new(BORDER, 0.05 - FEET, 0.0));
        commands.spawn((Scenery, MeshInstance(looks.border), at));
    }
}

fn dress(
    mut commands: Commands,
    looks: Res<Looks>,
    people: Query<(Entity, &Person), Added<Person>>,
    gold: Query<Entity, Added<Gold>>,
) {
    for (entity, person) in &people {
        let look = looks.people[person.0 as usize % looks.people.len()];
        let look = (MeshInstance(look), Smooth::default());
        commands.entity(entity).insert(look);
    }
    for entity in &gold {
        commands.entity(entity).insert(MeshInstance(looks.gold));
    }
}

/// Stacks the gold of each player over their head.
fn stack(
    mut commands: Commands,
    looks: Res<Looks>,
    people: Query<(Entity, &Shown, &Sector, &Transform), Without<Carried>>,
    mut carried: Query<(Entity, &Carried, &mut Sector, &mut Transform)>,
) {
    let place = |number: u32, body: &Transform| {
        Transform::at(body.translation + Vec3::Y * (1.3 + number as f32 * 0.4))
    };
    for (entity, piece, mut sector, mut transform) in &mut carried {
        match people.get(piece.by) {
            Ok((_, _, at, body)) => (*sector, *transform) = (*at, place(piece.number, body)),
            Err(_) => commands.entity(entity).despawn(),
        }
    }
    for (by, shown, sector, body) in &people {
        // More would be hard to count.
        let most = shown.0.min(30);
        let there = carried
            .iter()
            .filter(|(_, piece, ..)| piece.by == by)
            .count() as u32;
        for number in there..most {
            let look = (MeshInstance(looks.gold), Smooth::default());
            commands.spawn((Carried { by, number }, look, *sector, place(number, body)));
        }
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
            (build_the_place, dress, stack, follow, report)
                .chain()
                .after(ReplicationSet::Drive),
        );
    let picture: String = argument("--screenshot", String::new())?;
    if picture.is_empty() {
        app.add_gem(ClientGem::default())
            .add_systems(Update, control);
        return Ok(app.run());
    }
    // Without a window: walks for a few seconds, through the gate and to the gold.
    let seconds = argument("--seconds", 6.0)?;
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, &Gpu::headless()?);
    app.run_ticks(1)?;
    let start = Instant::now();
    let mut last = start;
    while start.elapsed() < Duration::from_secs_f32(seconds) {
        let world = app.world_mut();
        let gold = world
            .query_filtered::<&Transform, With<Gold>>()
            .iter(world)
            .next();
        let to = gold.map_or(Place::Town.gate(), |gold| gold.translation);
        let mut pilot = world.resource_mut::<Pilot<Walker>>();
        let way = to - (pilot.body().position - Position::default());
        let way = way.normalize_or_zero();
        pilot.input.walk(way.x, way.z);
        std::thread::sleep(Duration::from_millis(8));
        app.frame(last.elapsed());
        last = Instant::now();
    }
    Picture::take(&mut app, [1280, 720]).save(&picture)?;
    Ok(AppExit::Success)
}
