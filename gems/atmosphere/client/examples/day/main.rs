//! A day over mountains, in which an hour takes four seconds.
//!
//! ```sh
//! cargo run --release -p ae-gem-atmosphere-client --example day
//! cargo run --release -p ae-gem-atmosphere-client --example day -- --hour 18.2 --haze 20
//! cargo run --release -p ae-gem-atmosphere-client --example day -- --hour 9 --height 5000 --screenshot day.png
//! cargo run --release -p ae-gem-atmosphere-client --example day -- --times
//! ```
//!
//! With `--hour` time stands still. Drag with the right mouse button to look around. W, A, S,
//! D, Q and E fly, and Shift makes it fast. `--times` says how long the GPU needs.

mod mountains;

use ae_gem_atmosphere_client::*;
use ae_gem_terrain_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};

/// The hour, and how many go by in a second.
#[derive(Resource, Clone, Copy)]
struct Clock {
    hour: f32,
    speed: f32,
}

/// Where the camera looks, in radians: around, and up.
#[derive(Component)]
struct Looking {
    around: f32,
    up: f32,
}

fn pass_time(time: Res<FrameTime>, mut clock: ResMut<Clock>, mut sun: ResMut<Sun>) {
    clock.hour = (clock.hour + clock.speed * time.delta.as_secs_f32()) % 24.0;
    sun.direction = sun_direction(clock.hour, 45.0, 10.0);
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
    let fast = input.key(KeyCode::ShiftLeft);
    let speed = if fast { 2_000.0 } else { 150.0 };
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
    // Deleted at the end.
    let folder = tempfile::tempdir()?;
    let area = Area {
        first: Sector::new(-24, -24),
        size: [48, 48],
    };
    let scale = Scale::for_range(-300.0, 1_700.0);
    let land = cook(&mountains::Mountains, area, scale, folder.path())?;
    let hour = value("--hour").map(|hour| hour.parse()).transpose()?;
    let number = |name, otherwise: f32| value(name).map_or(Ok(otherwise), |text| text.parse());
    let (height, haze) = (number("--height", 900.0)?, number("--haze", 1.0)?);
    let (around, up) = (number("--around", 60.0)?, number("--up", -6.0)?);

    let mut app = App::new();
    app.add_gem(TerrainGem::new(land))
        .add_gem(AtmosphereGem)
        .insert_resource(Clock {
            hour: hour.unwrap_or(5.0),
            speed: if hour.is_some() { 0.0 } else { 0.25 },
        })
        .add_systems(
            Startup,
            move |mut commands: Commands, mut atmosphere: ResMut<Atmosphere>| {
                atmosphere.haze = haze;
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
        )
        .add_systems(Update, pass_time);
    let (path, times) = (
        value("--screenshot"),
        std::env::args().any(|a| a == "--times"),
    );
    if path.is_none() && !times {
        app.add_gem(ClientGem::default()).add_systems(Update, fly);
        return Ok(app.run());
    }

    let gpu = Gpu::headless()?;
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, &gpu);
    app.run_ticks(1)?;
    let mut take = |size| {
        app.frame(std::time::Duration::from_millis(16));
        (
            Picture::take(&mut app, size),
            app.world().resource::<Terrain>().is_settled(),
        )
    };
    let picture = loop {
        let (picture, is_settled) = take([1280, 720]);
        if is_settled {
            break picture;
        }
    };
    if let Some(path) = path {
        picture.save(path)?;
    }
    if times {
        let world = app.world_mut();
        world.resource_mut::<RenderGraph>().time_passes(&gpu);
        for _ in 0..5 {
            Picture::take(&mut app, [2560, 1440]);
            let times = app.world().resource::<RenderGraph>().times(&gpu);
            let times = times
                .iter()
                .map(|(name, [from, to])| format!("{name} {from:.2}-{to:.2}"));
            println!(
                "ms at 2560 x 1440: {}",
                times.collect::<Vec<_>>().join(", ")
            );
        }
    }
    Ok(AppExit::Success)
}
