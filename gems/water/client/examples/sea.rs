//! The open sea, from calm to a hurricane.
//!
//! ```sh
//! cargo run --release -p ae-gem-water-client --example sea
//! cargo run --release -p ae-gem-water-client --example sea -- --wind 22 --hour 17.5
//! cargo run --release -p ae-gem-water-client --example sea -- --island
//! ```
//!
//! Keys 1 to 5 change wind and weather, which takes ten seconds: calm, a breeze, fresh wind, a
//! storm and a hurricane. The arrow keys left and right change the time of the day. Drag with
//! the right mouse button to look around. W, A, S, D, Q and E fly, also under water, and Shift
//! makes it fast. B goes on board of the red boat and off it. There, W, A, S and D steer it.

mod land;

use ae_gem_atmosphere_client::*;
use ae_gem_clouds_client::*;
use ae_gem_terrain_client::*;
use ae_gem_water_client::*;
use astra_engine_client::prelude::*;

/// Wind in metres per second, and the clouds with it.
const WEATHERS: [(f32, Clouds); 5] = [
    (2.5, Clouds::CLEAR),
    (7.0, Clouds::CUMULUS),
    (12.0, Clouds::BROKEN),
    (22.0, Clouds::NIMBOSTRATUS),
    (33.0, Clouds::CUMULONIMBUS),
];

/// The weather that was, the one that comes, and how far it is.
#[derive(Resource)]
struct Change {
    from: (f32, Clouds),
    to: (f32, Clouds),
    part: f32,
}

#[derive(Resource)]
struct Hour(f32);

/// The boat to steer, and whether the camera is on board.
#[derive(Resource)]
struct Mine {
    boat: Entity,
    is_on_board: bool,
    was_pressed: bool,
}

/// How far waves run up the beach makes it wet.
fn wet_sand(waves: Res<Waves>, wet: Option<ResMut<WetGround>>) {
    if let Some(mut wet) = wet {
        let now = WetGround {
            level: waves.level(),
            reach: 0.25 + (waves.significant_height() * 0.2).min(0.8),
        };
        if *wet != now {
            *wet = now;
        }
    }
}

fn steer(
    time: Res<FrameTime>,
    input: Res<Input>,
    mut mine: ResMut<Mine>,
    mut boats: Query<(&Hull, &Sector, &Transform, &Smooth, &mut Drift), Without<Camera>>,
    mut cameras: Query<(&mut Sector, &mut Transform, &mut Looking), With<Camera>>,
) {
    let pressed = input.key(KeyCode::KeyB);
    if pressed && !mine.was_pressed {
        mine.is_on_board = !mine.is_on_board;
    }
    mine.was_pressed = pressed;
    let Ok((hull, &sector, &place, smooth, mut drift)) = boats.get_mut(mine.boat) else {
        return;
    };
    (drift.push, drift.turn) = (Vec3::ZERO, Vec3::ZERO);
    if !mine.is_on_board {
        return;
    }
    let along =
        |more, less| f32::from(u8::from(input.key(more))) - f32::from(u8::from(input.key(less)));
    let ahead = place.rotation * Vec3::NEG_Z;
    let ahead = Vec3::new(ahead.x, 0.0, ahead.z).normalize_or_zero();
    drift.push = ahead * along(KeyCode::KeyW, KeyCode::KeyS) * hull.mass() * 2.5;
    drift.turn = Vec3::Y * along(KeyCode::KeyA, KeyCode::KeyD) * hull.inertia.y * 0.8;
    let (sector, place) = smooth.seen((sector, place), time.fraction);
    let (mut at, mut camera, mut looking) = cameras.single_mut().expect("one camera");
    if input.button(MouseButton::Right) {
        let [x, y] = input.motion();
        looking.around -= x * 0.004;
        looking.up = (looking.up - y * 0.004).clamp(-1.5, 1.5);
    }
    camera.rotation = Quat::from_rotation_y(looking.around) * Quat::from_rotation_x(looking.up);
    let behind = Quat::from_rotation_y(looking.around) * Vec3::new(0.0, 2.6, 8.0);
    let now = Position::new(sector, place.translation) + behind;
    *at = now.sector;
    camera.translation = now.local;
}

/// Where the camera looks, in radians: around, and up.
#[derive(Component)]
struct Looking {
    around: f32,
    up: f32,
}

fn along(speed: f32) -> [f32; 2] {
    [speed * 0.8, speed * 0.6]
}

fn change(
    time: Res<FrameTime>,
    input: Res<Input>,
    mut change: ResMut<Change>,
    mut clouds: ResMut<Clouds>,
    mut sea: ResMut<Sea>,
    mut hour: ResMut<Hour>,
    mut sun: ResMut<Sun>,
) {
    let seconds = time.delta.as_secs_f32();
    let keys = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
    ];
    for (key, weather) in keys.into_iter().zip(WEATHERS) {
        if input.key(key) && change.to != weather {
            let speed = Vec2::from(sea.wind).length();
            *change = Change {
                from: (speed, *clouds),
                to: weather,
                part: 0.0,
            };
        }
    }
    if change.part < 1.0 {
        change.part = (change.part + seconds / 10.0).min(1.0);
        *clouds = change.from.1.blend(&change.to.1, change.part);
        sea.wind = along(change.from.0 + (change.to.0 - change.from.0) * change.part);
    }
    let turn = f32::from(u8::from(input.key(KeyCode::ArrowRight)))
        - f32::from(u8::from(input.key(KeyCode::ArrowLeft)));
    if turn != 0.0 {
        hour.0 = (hour.0 + turn * seconds).rem_euclid(24.0);
        sun.direction = sun_direction(hour.0, 45.0, 10.0);
    }
}

fn fly(
    time: Res<FrameTime>,
    input: Res<Input>,
    relief: Option<Res<Relief>>,
    mine: Res<Mine>,
    mut cameras: Query<(&mut Sector, &mut Transform, &mut Looking)>,
) {
    if mine.is_on_board {
        return;
    }
    let (mut sector, mut place, mut looking) = cameras.single_mut().expect("one camera");
    if input.button(MouseButton::Right) {
        let [x, y] = input.motion();
        looking.around -= x * 0.004;
        looking.up = (looking.up - y * 0.004).clamp(-1.5, 1.5);
    }
    place.rotation = Quat::from_rotation_y(looking.around) * Quat::from_rotation_x(looking.up);
    let along =
        |more, less| f32::from(u8::from(input.key(more))) - f32::from(u8::from(input.key(less)));
    let way = Vec3::new(
        along(KeyCode::KeyD, KeyCode::KeyA),
        along(KeyCode::KeyE, KeyCode::KeyQ),
        along(KeyCode::KeyS, KeyCode::KeyW),
    );
    let fast = input.key(KeyCode::ShiftLeft);
    let speed = if fast { 1_000.0 } else { 20.0 };
    let way = place.rotation * way * speed * time.delta.as_secs_f32();
    let mut now = Position::new(*sector, place.translation) + way;
    let ground = relief.and_then(|relief| relief.height(now));
    let lowest = ground.map_or(-200.0, |ground| ground + 0.6);
    now.local.y = now.local.y.max(lowest);
    *sector = now.sector;
    place.translation = now.local;
}

fn launch_boats(world: &mut World, is_island: bool) {
    let sea = if is_island { 1_530.0 } else { -40.0 };
    let mut launch = |[x, y, z]: [f32; 3], heading, color| {
        let place = Position::new(Sector::ORIGIN, Vec3::new(x, y, z));
        land::boat::launch(world, place, heading, color)
    };
    let boat = launch([-28.0, 0.0, sea], 1.2, [0.45, 0.06, 0.04]);
    launch([-42.0, 0.0, sea + 14.0], 2.0, [0.55, 0.52, 0.45]);
    launch([-60.0, 0.0, sea - 6.0], 0.4, [0.05, 0.16, 0.30]);
    if is_island {
        let ([x, z], level, _) = land::LAKE;
        launch([x + 60.0, level, z + 20.0], 0.7, [0.30, 0.18, 0.08]);
    }
    world.insert_resource(Mine {
        boat,
        is_on_board: false,
        was_pressed: false,
    });
}

fn number(name: &str, otherwise: f32) -> Result<f32, std::num::ParseFloatError> {
    let text = std::env::args().skip_while(|a| a != name).nth(1);
    text.map_or(Ok(otherwise), |text| text.parse())
}

fn main() -> Result<AppExit, Box<dyn std::error::Error>> {
    log::init();
    let (wind, hour) = (number("--wind", 7.0)?, number("--hour", 17.0)?);
    let (height, around) = (number("--height", 8.0)?, number("--around", 70.0)?);
    let clouds = WEATHERS
        .into_iter()
        .rfind(|(speed, _)| *speed <= wind)
        .map_or(Clouds::CLEAR, |(_, clouds)| clouds);

    let mut app = App::new();
    // Deleted at the end.
    let folder = tempfile::tempdir()?;
    let is_island = std::env::args().any(|a| a == "--island");
    let mut lake_and_river = None;
    if is_island {
        let land = land::cook_island(folder.path())?;
        app.add_gem(TerrainGem::new(land));
        // How deep the sea is, for waves that come to the beach.
        let first = -(land::SECTORS / 2);
        let size = [land::SECTORS as u32 + 1; 2];
        let mut bed = Bed::cook(Sector::new(first, first), size, 0.0, |place| {
            let way = place - Position::default();
            land::height(f64::from(way.x), f64::from(way.z)) as f32
        })?;
        let (lake, river) = land::waters(&bed)?;
        land::shelter(&mut bed, &river);
        lake_and_river = Some((lake, river));
        app.insert_resource(bed);
    }
    app.add_gem(ClientGem::default())
        .add_gem(AtmosphereGem)
        .add_gem(CloudGem::default())
        .add_gem(WaterGem)
        .add_gem(FloatGem)
        .add_gem(WaterViewGem)
        .insert_resource(clouds)
        .insert_resource(Hour(hour))
        .insert_resource(Change {
            from: (wind, clouds),
            to: (wind, clouds),
            part: 1.0,
        })
        .add_systems(
            Startup,
            move |mut commands: Commands,
                  mut atmosphere: ResMut<Atmosphere>,
                  mut sea: ResMut<Sea>,
                  mut sun: ResMut<Sun>| {
                atmosphere.haze = 2.0;
                sea.wind = along(wind);
                sun.direction = sun_direction(hour, 45.0, 10.0);
                let looking = Looking {
                    around: around.to_radians(),
                    up: -0.05,
                };
                // On the island, over the beach.
                let place = Vec3::new(0.0, height, if is_island { 1_470.0 } else { 0.0 });
                let place = Position::new(Sector::ORIGIN, place);
                commands.spawn((
                    Camera::default(),
                    place.sector,
                    Transform::at(place.local),
                    looking,
                ));
                if let Some((lake, river)) = lake_and_river.take() {
                    commands.spawn(lake);
                    commands.spawn(river);
                }
                commands.queue(move |world: &mut World| launch_boats(world, is_island));
            },
        )
        .add_systems(Update, (change, fly, steer, wet_sand));
    Ok(app.run())
}
