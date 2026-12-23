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
//! the right mouse button to look around. W, A, S, D, Q and E fly, and Shift makes it fast.

#[path = "../../../atmosphere/client/examples/day/mountains.rs"]
mod mountains;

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
    (waves, passed): (Res<Waves>, Res<SeaTime>),
    mut cameras: Query<(&mut Sector, &mut Transform, &mut Looking)>,
) {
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
    // Under water comes later.
    let water = waves.surface(now, Moment::after(passed.0)).height;
    let ground = relief.and_then(|relief| relief.height(now));
    let lowest = ground.map_or(water, |ground| ground.max(water));
    now.local.y = now.local.y.max(lowest + 1.5);
    *sector = now.sector;
    place.translation = now.local;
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
    if std::env::args().any(|a| a == "--island") {
        let area = Area {
            first: Sector::new(-8, -8),
            size: [16, 16],
        };
        let mut scale = Scale::for_range(-300.0, 1_700.0);
        // Outside of the land there is deep water, and not a floor as high as the sea.
        scale.empty = -300.0;
        let land = cook(&mountains::Mountains, area, scale, folder.path())?;
        app.add_gem(TerrainGem::new(land));
    }
    app.add_gem(ClientGem::default())
        .add_gem(AtmosphereGem)
        .add_gem(CloudGem::default())
        .add_gem(WaterGem)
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
                commands.spawn((Camera::default(), Transform::at(Vec3::Y * height), looking));
            },
        )
        .add_systems(Update, (change, fly));
    Ok(app.run())
}
