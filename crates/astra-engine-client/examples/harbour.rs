//! A harbour at night with hundreds of lamps. Some hang on boats, some walk through the
//! streets, and the light of a lighthouse goes around.
//!
//! ```sh
//! cargo run --release -p astra-engine-client --example harbour
//! cargo run --release -p astra-engine-client --example harbour -- --hour 18.3 --lamps 1200
//! cargo run --release -p astra-engine-client --example harbour -- --from street --screenshot street.png
//! cargo run --release -p astra-engine-client --example harbour -- --times
//! ```
//!
//! The keys 1 to 6 set how many lamps there are: 0, 100, 300, 600, 1,200 and 4,000. The left
//! and right arrows change the time of day. Drag with the right mouse button to look around. W,
//! A, S, D, Q and E fly, and Shift makes it fast. Escape closes the window.
//!
//! `--from` is `quay`, `street`, `hill` or `above`. `--times` says how long the GPU needs.

use ae_gem_atmosphere_client::{AtmosphereGem, sun_direction};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{LocalLights, Picture, SceneGem};

const COUNTS: [(KeyCode, usize); 6] = [
    (KeyCode::Digit1, 0),
    (KeyCode::Digit2, 100),
    (KeyCode::Digit3, 300),
    (KeyCode::Digit4, 600),
    (KeyCode::Digit5, 1_200),
    (KeyCode::Digit6, 4_000),
];

/// Numbers from 0 to 1 that look irregular.
fn noise(i: usize, n: u32) -> f32 {
    let x = (i as u32 ^ n.wrapping_mul(0x9E37_79B9)).wrapping_mul(0x85EB_CA6B);
    f32::from(((x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35) >> 16) as u16) / 65_535.0
}

#[derive(Resource, Clone, Copy)]
struct Hour(f32);

/// How many lamps there should be.
#[derive(Resource, Clone, Copy, PartialEq)]
struct Wanted(usize);

/// The number of a lamp that comes and goes with [`Wanted`].
#[derive(Component)]
struct Lamp(usize);

#[derive(Component)]
struct Lighthouse;

/// Goes to and fro along the x axis.
#[derive(Component)]
struct Wanders {
    middle: Vec3,
    far: f32,
    seconds: f32,
    start: f32,
    /// How much it goes up and down, as a boat.
    waves: f32,
}

/// Where the camera looks, in radians: around, and up.
#[derive(Component)]
struct Looking {
    around: f32,
    up: f32,
}

/// The shapes that are used again and again.
#[derive(Resource)]
struct Shapes {
    post: MeshInstance,
    boat: MeshInstance,
    head: MeshInstance,
}

fn build(mut commands: Commands, mut scene: ResMut<Scene>) {
    let mut mesh = |color: [f32; 3], roughness, size| {
        let [r, g, b] = color;
        let material = scene.add_material(Material {
            base_color: [r, g, b, 1.0],
            roughness,
            ..Material::default()
        });
        let mesh = Mesh::cuboid(size, material);
        MeshInstance(scene.add_mesh(&mesh).expect("a box is a valid mesh"))
    };
    // The land begins at z = 0, and in front of it is water.
    let land = mesh([0.20, 0.19, 0.17], 0.8, Vec3::new(6_000.0, 4.0, 3_000.0));
    let water = mesh(
        [0.01, 0.02, 0.025],
        0.18,
        Vec3::new(20_000.0, 1.0, 10_000.0),
    );
    let jetty = mesh([0.24, 0.17, 0.11], 0.9, Vec3::new(5.0, 3.0, 60.0));
    let walls = [
        mesh([0.55, 0.50, 0.42], 0.9, Vec3::ONE),
        mesh([0.42, 0.22, 0.16], 0.9, Vec3::ONE),
        mesh([0.36, 0.40, 0.42], 0.9, Vec3::ONE),
    ];
    let tower = mesh([0.7, 0.68, 0.64], 0.8, Vec3::new(5.0, 30.0, 5.0));
    commands.insert_resource(Shapes {
        post: mesh([0.10, 0.10, 0.10], 0.5, Vec3::new(0.14, 5.0, 0.14)),
        head: mesh([0.9, 0.9, 0.9], 0.6, Vec3::new(0.7, 0.12, 0.7)),
        boat: mesh([0.30, 0.16, 0.10], 0.6, Vec3::new(7.0, 1.6, 2.4)),
    });
    commands.spawn((land, Transform::at(Vec3::new(0.0, -2.0, -1_500.0))));
    commands.spawn((water, Transform::at(Vec3::new(0.0, -2.0, 5_000.0))));
    for i in 0..12 {
        let x = (i as f32 - 5.5) * 45.0;
        commands.spawn((jetty, Transform::at(Vec3::new(x, -1.2, 30.0))));
    }
    // Streets of houses that go up from the quay.
    for i in 0..1_600 {
        let (column, row) = ((i % 40) as f32 - 19.5, (i / 40) as f32);
        let high = 5.0 + 6.0 * noise(i, 1);
        let size = Vec3::new(11.0 + 5.0 * noise(i, 2), high, 9.0 + 3.0 * noise(i, 3));
        let place = Vec3::new(column * 24.0, high / 2.0, -22.0 - row * 22.0);
        let transform = Transform {
            scale: size,
            rotation: Quat::from_rotation_y((noise(i, 4) - 0.5) * 0.2),
            ..Transform::at(place)
        };
        commands.spawn((walls[i % 3], transform));
    }
    commands.spawn((tower, Transform::at(Vec3::new(310.0, 13.0, 40.0))));
    let beam = SpotLight {
        color: [1.0, 0.95, 0.8],
        strength: 9_000.0,
        range: 700.0,
        radius: 0.8,
        inner: 3_f32.to_radians(),
        outer: 6_f32.to_radians(),
    };
    let top = Transform::at(Vec3::new(310.0, 30.0, 40.0));
    commands.spawn((beam, top, Lighthouse, Smooth::default()));
}

/// One lamp of the harbour: on a boat, in the hand of somebody, or on a post in the streets.
fn add_lamp(commands: &mut Commands, shapes: &Shapes, i: usize) {
    let warm = [1.0, 0.68 + 0.2 * noise(i, 10), 0.36 + 0.3 * noise(i, 11)];
    // Lamps near the quay first, and then more and more around them.
    let far = (i as f32 / 300.0).max(1.0).sqrt();
    let x = (noise(i, 12) - 0.5) * 600.0 * far;
    match i % 10 {
        0 => {
            let middle = Vec3::new(x, -0.9, 12.0 + 90.0 * noise(i, 13));
            let wanders = Wanders {
                middle,
                far: 25.0,
                seconds: 60.0 + 60.0 * noise(i, 14),
                start: noise(i, 15),
                waves: 0.15,
            };
            let place = Transform::at(middle);
            let boat = (shapes.boat, place, Smooth::default(), Lamp(i));
            commands.spawn((boat, wanders));
            let light = PointLight {
                color: if i.is_multiple_of(20) {
                    [1.0, 0.12, 0.06]
                } else {
                    [0.15, 1.0, 0.35]
                },
                strength: 2.0,
                range: 16.0,
                radius: 0.08,
            };
            let wanders = Wanders {
                middle: middle + Vec3::Y * 2.6,
                far: 25.0,
                seconds: 60.0 + 60.0 * noise(i, 14),
                start: noise(i, 15),
                waves: 0.15,
            };
            commands.spawn((light, wanders, place, Smooth::default(), Lamp(i)));
        }
        1 => {
            let row = (noise(i, 13) * 14.0 * far) as i32;
            let middle = Vec3::new(x, 1.3, -11.0 - row as f32 * 22.0);
            let wanders = Wanders {
                middle,
                far: 30.0,
                seconds: 50.0 + 50.0 * noise(i, 14),
                start: noise(i, 15),
                waves: 0.03,
            };
            let light = PointLight {
                color: warm,
                strength: 0.4,
                range: 9.0,
                radius: 0.06,
            };
            let place = Transform::at(middle);
            commands.spawn((light, wanders, place, Smooth::default(), Lamp(i)));
        }
        kind => {
            // In the streets between the rows of houses, on the quay and on the jetties.
            let row = if kind == 3 {
                0
            } else {
                (noise(i, 13) * 15.0 * far) as i32
            };
            let mut foot = Vec3::new(x, 0.0, -11.0 - row as f32 * 22.0 + 3.0 * noise(i, 16));
            if kind == 2 {
                let jetty = (noise(i, 17) * 12.0) as i32 as f32 - 5.5;
                foot = Vec3::new(jetty * 45.0 + 2.0, 0.3, 8.0 + 50.0 * noise(i, 18));
            }
            let lamp = Transform::at(foot + Vec3::Y * 4.6);
            commands.spawn((shapes.post, Transform::at(foot + Vec3::Y * 2.5), Lamp(i)));
            commands.spawn((shapes.head, Transform::at(foot + Vec3::Y * 5.0), Lamp(i)));
            if kind < 6 {
                let light = SpotLight {
                    color: warm,
                    strength: 5.0,
                    range: 20.0,
                    radius: 0.15,
                    inner: 35_f32.to_radians(),
                    outer: 65_f32.to_radians(),
                };
                let down = lamp.looking_at(foot + Vec3::new(0.3, 0.0, 0.2));
                commands.spawn((light, down, Lamp(i)));
            } else {
                let light = PointLight {
                    color: warm,
                    strength: 3.0,
                    range: 22.0,
                    radius: 0.15,
                };
                commands.spawn((light, lamp, Lamp(i)));
            }
        }
    }
}

fn change_lamps(
    mut commands: Commands,
    wanted: Res<Wanted>,
    shapes: Res<Shapes>,
    lamps: Query<(Entity, &Lamp)>,
    mut there: Local<usize>,
) {
    for i in *there..wanted.0 {
        add_lamp(&mut commands, &shapes, i);
    }
    if wanted.0 < *there {
        for (entity, lamp) in &lamps {
            if lamp.0 >= wanted.0 {
                commands.entity(entity).despawn();
            }
        }
    }
    *there = wanted.0;
}

/// Rules run 20 times a second, and [`Smooth`] shows what is between.
fn wander(time: Res<TickTime>, mut all: Query<(&Wanders, &mut Sector, &mut Transform)>) {
    let seconds = time.tick as f32 * time.delta.as_secs_f32();
    for (wanders, mut sector, mut transform) in &mut all {
        let turn = (seconds / wanders.seconds + wanders.start) * std::f32::consts::TAU;
        let up = (seconds * 1.1 + wanders.start * 40.0).sin() * wanders.waves;
        let way = Vec3::new(turn.sin() * wanders.far, up, 0.0);
        let now = Position::new(Sector::ORIGIN, wanders.middle + way);
        *sector = now.sector;
        transform.translation = now.local;
    }
}

fn turn_the_lighthouse(time: Res<TickTime>, mut beam: Single<&mut Transform, With<Lighthouse>>) {
    let seconds = time.tick as f32 * time.delta.as_secs_f32();
    beam.rotation = Quat::from_rotation_y(-seconds * 0.4) * Quat::from_rotation_x(-0.10);
}

fn choose(
    input: Res<Input>,
    time: Res<FrameTime>,
    mut wanted: ResMut<Wanted>,
    mut hour: ResMut<Hour>,
    mut exit: ResMut<ExitRequest>,
) {
    if input.key_just_pressed(KeyCode::Escape) {
        exit.exit(AppExit::Success);
    }
    for (key, count) in COUNTS {
        if input.key_just_pressed(key) {
            wanted.0 = count;
        }
    }
    let along =
        f32::from(input.key(KeyCode::ArrowRight)) - f32::from(input.key(KeyCode::ArrowLeft));
    hour.0 = (hour.0 + along * 2.0 * time.delta.as_secs_f32()).rem_euclid(24.0);
}

fn move_sun(hour: Res<Hour>, mut sun: ResMut<Sun>) {
    sun.direction = sun_direction(hour.0, 50.0, 0.0);
}

fn fly(
    time: Res<FrameTime>,
    input: Res<Input>,
    mut cameras: Query<(&mut Sector, &mut Transform, &mut Looking)>,
) {
    let (mut sector, mut place, mut looking) = cameras.single_mut().expect("one camera");
    if input.button(MouseButton::Right) {
        let [x, y] = input.motion();
        looking.around -= x * 0.004;
        looking.up = (looking.up - y * 0.004).clamp(-1.5, 1.5);
    }
    place.rotation = turned(&looking);
    let along = |more, less| f32::from(input.key(more)) - f32::from(input.key(less));
    let way = Vec3::new(
        along(KeyCode::KeyD, KeyCode::KeyA),
        along(KeyCode::KeyE, KeyCode::KeyQ),
        along(KeyCode::KeyS, KeyCode::KeyW),
    );
    let speed = if input.key(KeyCode::ShiftLeft) {
        400.0
    } else {
        20.0
    };
    let way = place.rotation * way * speed * time.delta.as_secs_f32();
    let mut now = Position::new(*sector, place.translation) + way;
    now.local.y = now.local.y.max(1.0);
    *sector = now.sector;
    place.translation = now.local;
}

fn turned(looking: &Looking) -> Quat {
    Quat::from_rotation_y(looking.around) * Quat::from_rotation_x(looking.up)
}

fn value(name: &str) -> Option<String> {
    std::env::args().skip_while(|a| a != name).nth(1)
}

fn main() -> Result<AppExit, Box<dyn std::error::Error>> {
    log::init();
    let hour = value("--hour").map_or(Ok(22.0), |text| text.parse())?;
    let lamps = value("--lamps").map_or(Ok(600), |text| text.parse())?;
    // The place, and the angles around and up in degrees.
    let (eye, around, up) = match value("--from").as_deref() {
        Some("street") => (Vec3::new(-6.0, 1.8, -10.0), 78.0_f32, 2.0_f32),
        Some("hill") => (Vec3::new(-60.0, 75.0, -420.0), 192.0, -13.0),
        Some("above") => (Vec3::new(0.0, 420.0, -60.0), 0.0, -88.0),
        None | Some("quay") => (Vec3::new(-190.0, 16.0, 34.0), -72.0, -9.0),
        Some(other) => return Err(format!("`{other}` is not a place").into()),
    };
    let mut app = App::new();
    app.add_gem(AtmosphereGem)
        .insert_resource(Hour(hour))
        .insert_resource(Wanted(lamps))
        .add_systems(Startup, build)
        .add_systems(Startup, move |mut commands: Commands| {
            let looking = Looking {
                around: around.to_radians(),
                up: up.to_radians(),
            };
            let place = Transform {
                rotation: turned(&looking),
                ..Transform::at(eye)
            };
            commands.spawn((Camera::default(), place, looking));
        })
        .add_systems(FixedUpdate, (wander, turn_the_lighthouse))
        .add_systems(Update, (change_lamps, move_sun).chain());
    let screenshot = value("--screenshot");
    let times = std::env::args().any(|a| a == "--times");
    if screenshot.is_none() && !times {
        app.add_gem(ClientGem::default())
            .add_systems(Update, choose.before(change_lamps))
            .add_systems(Update, fly);
        return Ok(app.run());
    }

    let gpu = Gpu::headless()?;
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, &gpu);
    app.run_ticks(1)?;
    let tick = std::time::Duration::from_millis(50);
    for _ in 0..90 {
        app.frame(tick);
    }
    if let Some(path) = screenshot {
        Picture::take(&mut app, [1920, 1080]).save(path)?;
    }
    if times {
        app.world_mut()
            .resource_mut::<RenderGraph>()
            .time_passes(&gpu);
        for _ in 0..5 {
            app.frame(tick);
            Picture::take(&mut app, [2560, 1440]);
            let times = app.world().resource::<RenderGraph>().times(&gpu);
            let times = times
                .iter()
                .map(|(name, [start, end])| format!("{name} {:.2}", end - start));
            println!(
                "{} lamps in view, ms at 2560 x 1440: {}",
                app.world().resource::<LocalLights>().count(),
                times.collect::<Vec<_>>().join(", ")
            );
        }
    }
    Ok(AppExit::Success)
}
