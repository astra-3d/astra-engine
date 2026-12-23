//! Clouds over a plain, from fair weather to a storm.
//!
//! ```sh
//! cargo run --release -p ae-gem-clouds-client --example weather
//! cargo run --release -p ae-gem-clouds-client --example weather -- --weather cumulonimbus --hour 18.5
//! cargo run --release -p ae-gem-clouds-client --example weather -- --height 9000 --up -20 --screenshot clouds.png
//! cargo run --release -p ae-gem-clouds-client --example weather -- --mountains
//! cargo run --release -p ae-gem-clouds-client --example weather -- --times
//! ```
//!
//! Keys 1 to 9, 0, I, O and P change the weather, which takes ten seconds: clear, cumulus,
//! broken, stratocumulus, overcast, cumulonimbus, altocumulus, cirrocumulus, cirrus,
//! cirrostratus, altostratus, stratus and nimbostratus. The arrow keys left and right change
//! the time of the day. Drag with the right mouse button to look around. W, A, S, D, Q and E
//! fly, and Shift makes it fast. `--times` says how long the GPU needs.

#[path = "../../../atmosphere/client/examples/day/mountains.rs"]
mod mountains;

use std::{io, time::Duration};

use ae_gem_atmosphere_client::*;
use ae_gem_clouds_client::*;
use ae_gem_terrain_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};

const WEATHERS: [(&str, Clouds); 13] = [
    ("clear", Clouds::CLEAR),
    ("cumulus", Clouds::CUMULUS),
    ("broken", Clouds::BROKEN),
    ("stratocumulus", Clouds::STRATOCUMULUS),
    ("overcast", Clouds::OVERCAST),
    ("cumulonimbus", Clouds::CUMULONIMBUS),
    ("altocumulus", CLEAR.under(HighClouds::ALTOCUMULUS)),
    ("cirrocumulus", CLEAR.under(HighClouds::CIRROCUMULUS)),
    ("cirrus", CLEAR.under(HighClouds::CIRRUS)),
    ("cirrostratus", CLEAR.under(HighClouds::CIRROSTRATUS)),
    ("altostratus", CLEAR.under(HighClouds::ALTOSTRATUS)),
    ("stratus", Clouds::STRATUS),
    ("nimbostratus", Clouds::NIMBOSTRATUS),
];

const CLEAR: Clouds = Clouds::CLEAR;

/// Level grass as far as one can see.
struct Plain;

impl Ground for Plain {
    fn height(&self, _: f64, _: f64) -> f32 {
        0.0
    }

    fn layers(&self, _: f64, _: f64) -> [f32; 8] {
        [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    }
}

impl Source for Plain {
    type Ground<'a> = Self;

    fn ground(&self, _: [f64; 2], _: f64) -> io::Result<Self> {
        Ok(Self)
    }
}

/// The weather that was, the one that comes, and how far it is.
#[derive(Resource)]
struct Change {
    from: Clouds,
    to: Clouds,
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

fn change(
    time: Res<FrameTime>,
    input: Res<Input>,
    mut change: ResMut<Change>,
    mut clouds: ResMut<Clouds>,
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
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
        KeyCode::Digit0,
        KeyCode::KeyI,
        KeyCode::KeyO,
        KeyCode::KeyP,
    ];
    for (key, (_, weather)) in keys.into_iter().zip(WEATHERS) {
        if input.key(key) && change.to != weather {
            *change = Change {
                from: *clouds,
                to: weather,
                part: 0.0,
            };
        }
    }
    if change.part < 1.0 {
        change.part = (change.part + seconds / 10.0).min(1.0);
        *clouds = change.from.blend(&change.to, change.part);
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
    relief: Res<Relief>,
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
    let speed = if input.key(KeyCode::ShiftLeft) {
        2_000.0
    } else {
        150.0
    };
    let way = place.rotation * way * speed * time.delta.as_secs_f32();
    let mut now = Position::new(*sector, place.translation) + way;
    if let Some(ground) = relief.height(now) {
        now.local.y = now.local.y.max(ground + 2.0);
    }
    *sector = now.sector;
    place.translation = now.local;
}

fn value(name: &str) -> Option<String> {
    std::env::args().skip_while(|a| a != name).nth(1)
}

fn main() -> Result<AppExit, Box<dyn std::error::Error>> {
    log::init();
    let number = |name, otherwise: f32| value(name).map_or(Ok(otherwise), |text| text.parse());
    let (hour, haze) = (number("--hour", 10.0)?, number("--haze", 2.0)?);
    let (height, around) = (number("--height", 500.0)?, number("--around", 60.0)?);
    let up = number("--up", 8.0)?;
    let name = value("--weather").unwrap_or_else(|| "broken".to_owned());
    let (_, clouds) = WEATHERS
        .into_iter()
        .find(|(known, _)| *known == name)
        .ok_or("there is no weather with this name")?;
    let quality = match value("--quality").as_deref() {
        Some("low") => CloudQuality::Low,
        Some("film") => CloudQuality::Film,
        _ => CloudQuality::High,
    };

    // Deleted at the end.
    let folder = tempfile::tempdir()?;
    let area = |half: i32| Area {
        first: Sector::new(-half, -half),
        size: [half as u32 * 2; 2],
    };
    let scale = Scale::for_range(-300.0, 1_700.0);
    let land = if std::env::args().any(|a| a == "--mountains") {
        cook(&mountains::Mountains, area(24), scale, folder.path())?
    } else {
        // Where there is no land, the ground is level anyway.
        cook(&Plain, area(1), scale, folder.path())?
    };

    let mut app = App::new();
    app.add_gem(TerrainGem::new(land))
        .add_gem(AtmosphereGem)
        .add_gem(CloudGem { quality })
        .insert_resource(clouds)
        .insert_resource(Change {
            from: clouds,
            to: clouds,
            part: 1.0,
        })
        .insert_resource(Hour(hour))
        .add_systems(
            Startup,
            move |mut commands: Commands,
                  mut atmosphere: ResMut<Atmosphere>,
                  mut sun: ResMut<Sun>| {
                atmosphere.haze = haze;
                sun.direction = sun_direction(hour, 45.0, 10.0);
                let looking = Looking {
                    around: around.to_radians(),
                    up: up.to_radians(),
                };
                let turn =
                    Quat::from_rotation_y(looking.around) * Quat::from_rotation_x(looking.up);
                let place = Transform {
                    rotation: turn,
                    ..Transform::at(Vec3::Y * height)
                };
                commands.spawn((Camera::default(), place, looking));
            },
        );
    let (path, times) = (
        value("--screenshot"),
        std::env::args().any(|a| a == "--times"),
    );
    if path.is_none() && !times {
        app.add_gem(ClientGem::default())
            .add_systems(Update, (change, fly));
        return Ok(app.run());
    }

    let gpu = Gpu::headless()?;
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, &gpu);
    app.run_ticks(1)?;
    let mut take = |size| {
        app.frame(Duration::from_millis(16));
        (
            Picture::take(&mut app, size),
            app.world().resource::<Terrain>().is_settled(),
        )
    };
    while !take([1280, 720]).1 {}
    if let Some(path) = path {
        // Clouds are put together from several frames.
        for _ in 0..15 {
            take([1280, 720]);
        }
        take([1280, 720]).0.save(path)?;
    }
    if times {
        let size = [2560, 1440];
        app.world_mut()
            .resource_mut::<RenderGraph>()
            .time_passes(&gpu);
        let mut all: Vec<(&str, Vec<f64>)> = Vec::new();
        for i in 0..70 {
            app.frame(Duration::from_millis(16));
            Picture::take(&mut app, size);
            if i < 10 {
                continue;
            }
            let times = app.world().resource::<RenderGraph>().times(&gpu);
            let end = times.iter().map(|(_, t)| t[1]).fold(0.0, f64::max);
            let whole = ("all together", [0.0, end]);
            for (name, [from, to]) in times.into_iter().chain([whole]) {
                match all.iter_mut().find(|(known, _)| *known == name) {
                    Some((_, list)) => list.push(to - from),
                    None => all.push((name, vec![to - from])),
                }
            }
        }
        println!(
            "ms at {} x {}, passes can overlap: median, most",
            size[0], size[1]
        );
        for (name, times) in &mut all {
            times.sort_by(f64::total_cmp);
            println!(
                "  {name:<14} {:.2}, {:.2}",
                times[times.len() / 2],
                times[times.len() - 1]
            );
        }
    }
    Ok(AppExit::Success)
}
