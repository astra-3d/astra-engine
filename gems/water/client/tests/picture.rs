//! What the sea looks like. With `AE_PICTURES=folder`, the pictures are written there.

use std::time::Duration;

use ae_gem_atmosphere_client::*;
use ae_gem_water_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Look, Picture, SceneGem, Tone};

const SIZE: [u32; 2] = [480, 270];

/// A sea with this wind, seen from this height, looking down by `down` degrees.
struct Shot {
    wind: f32,
    hour: f32,
    height: f32,
    around: f32,
    down: f32,
    fov: f32,
}

const SHOTS: [Shot; 8] = [
    // Glitter, with pixels as small as on a screen with 1080 rows. It is far from even in larger
    // ones.
    shot(10.0, 17.8, 1.8, 85.0, 5.0).close(),
    shot(3.0, 17.0, 6.0, 75.0, 7.0).close(),
    shot(10.0, 17.8, 1.8, 85.0, 25.0).close(),
    shot(22.0, 15.0, 15.0, 50.0, 6.0),
    shot(10.0, 14.0, 30.0, 20.0, 15.0),
    shot(10.0, 16.0, 500.0, 60.0, 20.0),
    shot(22.0, 16.0, 3_000.0, 60.0, 25.0),
    shot(10.0, 14.0, 20_000.0, 40.0, 30.0),
];

const fn shot(wind: f32, hour: f32, height: f32, around: f32, down: f32) -> Shot {
    Shot {
        wind,
        hour,
        height,
        around,
        down,
        fov: 45.0,
    }
}

impl Shot {
    /// A quarter of the angle.
    const fn close(self) -> Self {
        Self { fov: 11.25, ..self }
    }
}

fn app(gpu: &Gpu, shot: &Shot, sector: Sector) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem)
        .add_gem(AtmosphereGem)
        .add_gem(WaterGem)
        .add_gem(WaterViewGem);
    Picture::set_up(&mut app, gpu);
    let world = app.world_mut();
    world.resource_mut::<Sun>().direction = sun_direction(shot.hour, 45.0, 10.0);
    world.resource_mut::<Sea>().wind = [shot.wind * 0.8, shot.wind * 0.6];
    world.resource_mut::<SeaTime>().0 = Duration::from_secs(100);
    let turn = Quat::from_rotation_y(shot.around.to_radians())
        * Quat::from_rotation_x(-shot.down.to_radians());
    let place = Transform {
        rotation: turn,
        ..Transform::at(Vec3::new(20.0, shot.height, -70.0))
    };
    let camera = Camera {
        fov_y: shot.fov.to_radians(),
        ..Camera::default()
    };
    world.spawn((camera, sector, place));
    app.run_ticks(1).unwrap();
    app
}

fn save(picture: &Picture, name: &str) {
    if let Ok(folder) = std::env::var("AE_PICTURES") {
        picture.save(format!("{folder}/{name}.png")).unwrap();
    }
}

/// What `tone.wgsl` makes of light, as numbers up to 255.
fn shown(light: [f32; 3]) -> [f32; 3] {
    const START: f32 = 0.76;
    let least = light[0].min(light[1]).min(light[2]);
    let offset = if least < 0.08 {
        least - 6.25 * least * least
    } else {
        0.04
    };
    let mut color = light.map(|c| c - offset);
    let peak = color[0].max(color[1]).max(color[2]);
    if peak >= START {
        let room = 1.0 - START;
        let pressed = 1.0 - room * room / (peak + room - START);
        let white = 1.0 - 1.0 / (0.15 * (peak - pressed) + 1.0);
        color = color.map(|c| {
            let c = c * pressed / peak;
            c + (pressed - c) * white
        });
    }
    color.map(|c| {
        let c = c.clamp(0.0, 1.0);
        255.0
            * if c <= 0.003_130_8 {
                c * 12.92
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            }
    })
}

/// The picture with each pixel as the average of the light of 16.
///
/// Glitter is much brighter than a screen can be. A camera adds up light first and is too bright
/// after that, so the bright parts come from a second picture that is darker.
fn exact(app: &mut App) -> Vec<[f32; 3]> {
    const DARKER: f32 = 1.0 / 512.0;
    let time = app.world().resource::<SeaTime>().0;
    let before = *app.world().resource::<Look>();
    let mut plain = |part: f32| {
        app.world_mut().resource_mut::<SeaTime>().0 = time;
        *app.world_mut().resource_mut::<Look>() = Look {
            exposure: before.exposure * part,
            tone: Tone::Plain,
            ..before
        };
        Picture::take(app, SIZE.map(|side| side * 4))
    };
    let (normal, dark) = (plain(1.0), plain(DARKER));
    *app.world_mut().resource_mut::<Look>() = before;
    let light = |byte: u8| {
        let part = f32::from(byte) / 255.0;
        if part <= 0.04045 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    };
    let light: [f32; 256] = std::array::from_fn(|i| light(i as u8));
    let pixels = (0..SIZE[1]).flat_map(|y| (0..SIZE[0]).map(move |x| (x, y)));
    pixels
        .map(|(x, y)| {
            let mut sum = [0.0; 3];
            for i in 0..16 {
                let (x, y) = (x * 4 + i % 4, y * 4 + i / 4);
                let (normal, dark) = (normal.at(x, y), dark.at(x, y));
                for c in 0..3 {
                    let bright = light[usize::from(dark[c])] / DARKER;
                    let found = light[usize::from(normal[c])];
                    sum[c] += if normal[c] == 255 {
                        bright.max(1.0)
                    } else {
                        found
                    } / 16.0;
                }
            }
            shown(sum)
        })
        .collect()
}

/// Mean differences: of the whole picture, and of its worst tile of 16 x 16 pixels.
fn differences(a: &[[f32; 3]], b: &[[f32; 3]]) -> [f32; 2] {
    let tiles = SIZE.map(|side| side.div_ceil(16) as usize);
    let mut sums = vec![(0.0_f32, 0.0_f32); tiles[0] * tiles[1]];
    for (i, (a, b)) in a.iter().zip(b).enumerate() {
        let (x, y) = (i % SIZE[0] as usize, i / SIZE[0] as usize);
        let tile = &mut sums[y / 16 * tiles[0] + x / 16];
        let most = (0..3).map(|c| (a[c] - b[c]).abs()).fold(0.0, f32::max);
        *tile = (tile.0 + most, tile.1 + 1.0);
    }
    let all = sums.iter().map(|tile| tile.0).sum::<f32>() / a.len() as f32;
    [all, sums.iter().map(|(s, n)| s / n).fold(0.0, f32::max)]
}

fn as_floats(picture: &Picture) -> Vec<[f32; 3]> {
    let pixels = picture.pixels.iter();
    pixels
        .map(|&[r, g, b, _]| [r, g, b].map(f32::from))
        .collect()
}

/// Waves smaller than a pixel must not show up as single bright or dark ones, which would
/// flicker as soon as anything moves. A picture with 16 times the pixels knows the truth.
#[test]
fn every_pixel_shows_the_average_of_what_is_in_it() {
    let Some(gpu) = Gpu::for_test() else { return };
    for (i, shot) in SHOTS.iter().enumerate() {
        let mut app = app(&gpu, shot, Sector::ORIGIN);
        let picture = Picture::take(&mut app, SIZE);
        save(&picture, &format!("sea-{i}"));
        let [all, worst] = differences(&as_floats(&picture), &exact(&mut app));
        println!("{i}: {all:.2} in all, {worst:.2} in the worst tile");
        // What is left is at the edges of crests, which need anti-aliasing.
        assert!(all < 10.0 && worst < 30.0, "{i}: {all} {worst}");
    }
}

/// What changes from frame to frame is what really changes. The camera turns by a third of a
/// pixel per frame, and the waves run.
#[test]
fn a_moving_sea_does_not_flicker() {
    let Some(gpu) = Gpu::for_test() else { return };
    for (i, shot) in SHOTS.iter().enumerate() {
        let mut app = app(&gpu, shot, Sector::ORIGIN);
        let mut last: Option<[Vec<[f32; 3]>; 2]> = None;
        let mut most = [0.0_f32; 2];
        for _ in 0..6 {
            // Taking a picture lets the time of the last frame pass again. Both pictures have to
            // show the same moment, so none may pass.
            app.frame(Duration::ZERO);
            let world = app.world_mut();
            world.resource_mut::<SeaTime>().0 += Duration::from_millis(16);
            let mut cameras = world.query_filtered::<&mut Transform, With<Camera>>();
            let mut place = cameras.single_mut(world).unwrap();
            place.rotation = Quat::from_rotation_y(0.0004 * shot.fov / 45.0) * place.rotation;
            let now = [as_floats(&Picture::take(&mut app, SIZE)), exact(&mut app)];
            if let Some(last) = &last {
                let zero = vec![[0.0; 3]; now[0].len()];
                let change = |k: usize| -> Vec<[f32; 3]> {
                    let pairs = now[k].iter().zip(&last[k]);
                    pairs.map(|(a, b)| [0, 1, 2].map(|c| a[c] - b[c])).collect()
                };
                let [_, wrong] = differences(&change(0), &change(1));
                let [_, real] = differences(&change(1), &zero);
                most = [most[0].max(wrong), most[1].max(real)];
            }
            last = Some(now);
        }
        println!(
            "{i}: {:.2} too much in the worst tile, {:.2} is real",
            most[0], most[1]
        );
        // Edges of crests and foam still jump from pixel to pixel, which needs anti-aliasing.
        // Glitter and small waves change a lot from frame to frame. What is wrong stays below that.
        assert!(most[0] < 11.0_f32.max(most[1] * 0.9), "{i}: {most:?}");
    }
}

#[test]
fn a_still_picture_stays_as_it_is() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu, &SHOTS[3], Sector::ORIGIN);
    let first = Picture::take(&mut app, SIZE);
    for _ in 0..3 {
        assert!(first == Picture::take(&mut app, SIZE));
    }
}

/// The waves repeat after 64 sectors, so there everything has to look the same.
#[test]
fn the_sea_looks_the_same_far_away() {
    let Some(gpu) = Gpu::for_test() else { return };
    for shot in [&SHOTS[0], &SHOTS[3], &SHOTS[4]] {
        let near = Picture::take(&mut app(&gpu, shot, Sector::ORIGIN), SIZE);
        let there = Sector::new(64 * 15_000, -64 * 15_000);
        let far = Picture::take(&mut app(&gpu, shot, there), SIZE);
        let [all, worst] = differences(&as_floats(&near), &as_floats(&far));
        assert!(all < 0.1 && worst < 1.0, "{all} {worst}");
    }
}

/// Behind the water there is a red ground, which must not show through a gap.
#[test]
fn there_are_no_holes_at_any_height() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu, &shot(22.0, 14.0, 5.0, 30.0, 50.0), Sector::ORIGIN);
    app.world_mut().resource_mut::<Atmosphere>().ground = [5.0, 0.0, 0.0];
    for i in 0..60 {
        app.frame(Duration::from_millis(16));
        let world = app.world_mut();
        let mut cameras = world.query_filtered::<&mut Transform, With<Camera>>();
        let mut place = cameras.single_mut(world).unwrap();
        // From 12 m up to 20 km, and forwards by a kilometre in all.
        place.translation.y = 12.0 * 1.134_f32.powi(i);
        place.translation.z -= 17.0;
        let picture = Picture::take(&mut app, SIZE);
        let red = |p: &&[u8; 4]| p[0] > p[1].saturating_add(30);
        assert_eq!(picture.pixels.iter().filter(red).count(), 0, "step {i}");
    }
}

/// Things that float at the height that the server knows are on the water that is drawn.
#[test]
fn the_water_is_where_its_height_says() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu, &shot(15.0, 14.0, 5.0, 0.0, 90.0), Sector::ORIGIN);
    // Clear water would show what is a little below its surface.
    app.world_mut().resource_mut::<WaterLook>().see_through = false;
    app.run_ticks(1).unwrap();
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let glowing = scene.add_material(Material {
        base_color: [1.0, 0.0, 0.0, 1.0],
        ..Material::default()
    });
    let plate = scene.add_mesh(&Mesh::cuboid(Vec3::new(0.2, 0.001, 0.2), glowing));
    let plate = MeshInstance(plate.unwrap());
    let plate = app.world_mut().spawn((Transform::IDENTITY, plate)).id();
    for i in 0..12 {
        let moment = Duration::from_millis(100_000 + i * 1_700);
        app.world_mut().resource_mut::<SeaTime>().0 = moment;
        let local = Vec3::new(i as f32 * 31.0 - 190.0, 0.0, i as f32 * -23.0);
        let place = Position::new(Sector::ORIGIN, local);
        let waves = app.world().resource::<Waves>();
        let height = waves.surface(place, Moment::after(moment)).height;
        for (off, is_seen) in [(0.03, true), (-0.03, false)] {
            let world = app.world_mut();
            let mut cameras = world.query_filtered::<&mut Transform, With<Camera>>();
            let mut camera = cameras.single_mut(world).unwrap();
            camera.translation = local + Vec3::Y * (height + 5.0);
            let mut plate = world.get_mut::<Transform>(plate).unwrap();
            plate.translation = local + Vec3::Y * (height + off);
            app.run_ticks(1).unwrap();
            let [r, g, _, _] = Picture::take(&mut app, SIZE).at(SIZE[0] / 2, SIZE[1] / 2);
            assert_eq!(
                r > 100 && r > g.saturating_mul(2),
                is_seen,
                "{i}: {off} {r} {g}"
            );
        }
    }
}
