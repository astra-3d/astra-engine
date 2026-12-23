//! What clouds look like. With `AE_PICTURES=folder`, the pictures are written there.

use std::time::Duration;

use ae_gem_atmosphere_client::*;
use ae_gem_clouds_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Image, ImageKind, Picture, SceneGem};

const SIZE: [u32; 2] = [480, 270];
const FRAME: Duration = Duration::from_millis(16);

/// A camera over a flat white ground.
fn app(gpu: &Gpu, from: Vec3, to: Vec3, clouds: Option<Clouds>) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem).add_gem(AtmosphereGem);
    if let Some(clouds) = clouds {
        app.add_gem(CloudGem::default()).insert_resource(clouds);
    }
    Picture::set_up(&mut app, gpu);
    app.world_mut().resource_mut::<Sun>().direction = sun_direction(11.0, 45.0, 10.0);
    // So that pictures with and without clouds can be compared.
    app.world_mut().resource_mut::<Atmosphere>().adapt = 0.0;
    let place = Transform::at(from).looking_at(to);
    app.world_mut().spawn((Camera::default(), place));
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let white = scene.add_material(Material {
        roughness: 1.0,
        ..Material::default()
    });
    let size = Vec3::new(40_000.0, 1.0, 40_000.0);
    let mesh = MeshInstance(scene.add_mesh(&Mesh::cuboid(size, white)).unwrap());
    let place = Transform::at(Vec3::NEG_Y);
    app.world_mut().spawn((place, mesh));
    app.run_ticks(1).unwrap();
    app
}

fn take(app: &mut App, frames: u32, name: &str) -> Picture {
    for _ in 1..frames {
        app.frame(FRAME);
        Picture::take(app, SIZE);
    }
    app.frame(FRAME);
    let picture = Picture::take(app, SIZE);
    if let Ok(folder) = std::env::var("AE_PICTURES") {
        picture.save(format!("{folder}/{name}.png")).unwrap();
    }
    picture
}

fn move_camera(app: &mut App, change: impl Fn(&mut Transform)) {
    let world = app.world_mut();
    let mut cameras = world.query_filtered::<&mut Transform, With<Camera>>();
    change(&mut cameras.single_mut(world).unwrap());
}

/// The average brightness of some rows, from 0 to 255.
fn rows(picture: &Picture, rows: std::ops::Range<u32>) -> f32 {
    let count = (rows.len() as u32 * SIZE[0] * 3) as f32;
    let pixels = rows.flat_map(|y| (0..SIZE[0]).map(move |x| (x, y)));
    let sum: u32 = pixels
        .flat_map(|(x, y)| picture.at(x, y)[..3].to_vec())
        .map(u32::from)
        .sum();
    sum as f32 / count
}

/// How much two pictures differ on average, and the part of pixels that differ much.
fn difference(a: &Picture, b: &Picture) -> (f32, f32) {
    let of = |(a, b): (&[u8; 4], &[u8; 4])| (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap();
    let all: Vec<u8> = a.pixels.iter().zip(&b.pixels).map(of).collect();
    let count = all.len() as f32;
    let sum: f32 = all.iter().map(|d| f32::from(*d)).sum();
    let much = all.iter().filter(|d| **d > 40).count();
    (sum / count, much as f32 / count)
}

const EYE: Vec3 = Vec3::new(0.0, 100.0, 0.0);
const NORTH: Vec3 = Vec3::new(0.0, 0.25, -1.0);

const NONE: Clouds = Clouds {
    coverage: 0.0,
    high: HighClouds::NONE,
    ..Clouds::CLEAR
};

#[test]
fn without_clouds_the_sky_is_as_before() {
    let Some(gpu) = Gpu::for_test() else { return };
    let without = take(&mut app(&gpu, EYE, EYE + NORTH, None), 2, "no-gem");
    let mut app = app(&gpu, EYE, EYE + NORTH, Some(NONE));
    assert!(take(&mut app, 2, "none").pixels == without.pixels);
    // They come, and leave nothing behind when they go.
    app.insert_resource(Clouds::BROKEN);
    let broken = take(&mut app, 16, "broken");
    let (_, much) = difference(&broken, &without);
    assert!(much > 0.1, "{much}");
    app.insert_resource(NONE);
    assert!(take(&mut app, 2, "gone").pixels == without.pixels);
}

#[test]
fn a_painted_cloud_shades_the_ground_under_it() {
    let Some(gpu) = Gpu::for_test() else { return };
    // From high up straight down, on the ground around the middle.
    let from = Vec3::new(0.0, 1_200.0, 0.0);
    let to = Vec3::new(0.0, 0.0, -100.0);
    let mut app = app(&gpu, from, to, Some(NONE));
    let bright = rows(&take(&mut app, 2, "sunny"), 0..SIZE[1]);
    app.insert_resource(CloudMap {
        image: Image {
            size: [1, 1],
            pixels: vec![[255, 128, 128, 255]],
            kind: ImageKind::Data,
        },
        middle: Position::new(Sector::default(), Vec3::ZERO),
        size: 12_000.0,
    });
    let dark = rows(&take(&mut app, 2, "shaded"), 0..SIZE[1]);
    assert!(dark < bright * 0.75, "{dark} {bright}");
    app.world_mut().remove_resource::<CloudMap>();
    let after = rows(&take(&mut app, 2, "sunny-again"), 0..SIZE[1]);
    assert_eq!(after, bright);
}

#[test]
fn a_flight_looks_like_standing_still() {
    let Some(gpu) = Gpu::for_test() else { return };
    let start = Vec3::new(0.0, 500.0, 0.0);
    // 150 m/s, turning 30 degrees per second.
    let (step, turn) = (Vec3::new(0.5, 0.0, -2.4), 0.5_f32.to_radians());
    let mut moving = app(&gpu, start, start + NORTH, Some(Clouds::BROKEN));
    take(&mut moving, 16, "flight-start");
    for _ in 0..40 {
        move_camera(&mut moving, |place| {
            place.translation += step;
            place.rotation = Quat::from_rotation_y(turn) * place.rotation;
        });
        take(&mut moving, 1, "flight");
    }
    let flown = take(&mut moving, 1, "flight");
    let still = take(&mut moving, 40, "flight-still");
    let (mean, much) = difference(&flown, &still);
    println!("flight: {mean} {much}");
    assert!(mean < 4.0 && much < 0.01, "{mean} {much}");

    // After a jump, the first picture is already complete.
    move_camera(&mut moving, |place| place.translation.x += 30_000.0);
    let first = take(&mut moving, 1, "jump");
    let still = take(&mut moving, 40, "jump-still");
    let (mean, much) = difference(&first, &still);
    println!("jump: {mean} {much}");
    assert!(mean < 8.0 && much < 0.05, "{mean} {much}");
}

#[test]
fn a_still_picture_does_not_boil() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut worst = 0.0_f32;
    for weather in [Clouds::CUMULUS, Clouds::CUMULONIMBUS] {
        let from = Vec3::Y * 500.0;
        let mut app = app(&gpu, from, from + Vec3::new(0.6, 0.25, -1.0), Some(weather));
        // Only the wind moves.
        let mut next = || {
            app.frame(Duration::from_millis(6));
            Picture::take(&mut app, SIZE)
        };
        for _ in 0..180 {
            next();
        }
        let mut all = [next(), next(), next()];
        let mut sums = vec![0.0_f32; all[0].pixels.len()];
        for _ in 0..24 {
            for (i, sum) in sums.iter_mut().enumerate() {
                // How far a pixel is from the line between the frames before and after.
                let [a, b, c] = [0, 1, 2].map(|k| f32::from(all[k].pixels[i][1]));
                *sum += (b - (a + c) * 0.5).abs() / 24.0;
            }
            all.rotate_left(1);
            all[2] = next();
        }
        sums.sort_by(f32::total_cmp);
        let much = sums[sums.len() * 999 / 1000];
        println!("boils: {much}");
        worst = worst.max(much);
    }
    assert!(worst < 1.2, "{worst}");
}

#[test]
fn no_holes_open_and_close_in_thin_clouds() {
    const TILE: u32 = 10;
    let Some(gpu) = Gpu::for_test() else { return };
    let still = Clouds {
        wind: [0.0, 0.0],
        ..Clouds::CUMULUS
    };
    let from = Vec3::Y * 500.0;
    let mut app = app(&gpu, from, from - Vec3::Z, Some(still));
    let mut worst = 0.0_f32;
    for i in 0..6 {
        let around = Quat::from_rotation_y(f32::from(i as u8) * 1.05);
        move_camera(&mut app, |place| {
            place.rotation = around * Quat::from_rotation_x(0.35);
        });
        take(&mut app, 40, "holes");
        let mut last = take(&mut app, 1, "holes");
        // Nothing moves, so no small part of the picture may change either.
        for _ in 0..30 {
            let next = take(&mut app, 1, "holes");
            for tile in 0..SIZE[0] / TILE * (SIZE[1] / TILE) {
                let [x, y] = [tile % (SIZE[0] / TILE), tile / (SIZE[0] / TILE)].map(|n| n * TILE);
                let sum: u32 = (0..TILE * TILE)
                    .map(|n| [x + n % TILE, y + n / TILE])
                    .map(|[x, y]| u32::from(last.at(x, y)[0].abs_diff(next.at(x, y)[0])))
                    .sum();
                worst = worst.max(sum as f32 / (TILE * TILE) as f32);
            }
            last = next;
        }
    }
    println!("holes: {worst}");
    assert!(worst < 3.5, "{worst}");
}

#[test]
fn clouds_behind_a_thing_do_not_shine_through_its_edge() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu, EYE, EYE - Vec3::Z, Some(Clouds::BROKEN));
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let black = scene.add_material(Material {
        base_color: [0.0, 0.0, 0.0, 1.0],
        roughness: 1.0,
        ..Material::default()
    });
    let size = Vec3::new(400.0, 1_000.0, 1.0);
    let mesh = MeshInstance(scene.add_mesh(&Mesh::cuboid(size, black)).unwrap());
    // Its upper corners are in the middle of the sky, and turned so that they have steps.
    let place = Transform {
        rotation: Quat::from_rotation_z(0.3),
        ..Transform::at(Vec3::new(0.0, -300.0, -1_000.0))
    };
    app.world_mut().spawn((place, mesh));
    let picture = take(&mut app, 40, "edge");
    // The upper edge goes from (131, 129) to (255, 91).
    for x in 140..250 {
        let edge = 129 - (x - 131) * 38 / 124;
        let bright = |y| picture.at(x, y)[..3].iter().copied().max().unwrap();
        let worst = (edge + 2..edge + 16).map(bright).max().unwrap();
        assert!(worst < 32, "{worst} at {x}");
    }
}

#[test]
fn a_thing_that_comes_covers_the_clouds_behind_it() {
    let Some(gpu) = Gpu::for_test() else { return };
    let from = Vec3::Y * 500.0;
    let toward = Vec3::new(0.6, 0.25, -1.0).normalize();
    let mut app = app(&gpu, from, from + toward, Some(Clouds::CUMULUS));
    take(&mut app, 100, "before-it-came");
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let black = scene.add_material(Material {
        base_color: [0.0, 0.0, 0.0, 1.0],
        roughness: 1.0,
        ..Material::default()
    });
    let size = Vec3::new(400.0, 400.0, 1.0);
    let mesh = MeshInstance(scene.add_mesh(&Mesh::cuboid(size, black)).unwrap());
    let place = Transform::at(from + toward * 100.0).looking_at(from);
    app.world_mut().spawn((place, mesh));
    app.run_ticks(1).unwrap();
    let mut most = 0;
    for frame in 0..12 {
        let picture = take(&mut app, 1, "it-came");
        let light = picture.pixels.iter().map(|p| p[1]).max().unwrap();
        println!("came: {frame} {light}");
        most = most.max(light);
    }
    // It fills the picture, and its own light is weak and even.
    let alone = take(&mut app, 300, "it-stayed");
    let alone = alone.pixels.iter().map(|p| p[1]).max().unwrap();
    assert!(most <= alone + 2, "{most} {alone}");
}

#[test]
fn clouds_are_seen_from_below_within_and_above() {
    let Some(gpu) = Gpu::for_test() else { return };
    let full = Clouds {
        coverage: 1.0,
        ..Clouds::OVERCAST
    };
    let up = Vec3::new(0.0, 1.0, -1.0);
    let down = Vec3::new(0.0, -1.0, -1.0);
    let at = |height: f32, way: Vec3| {
        let from = Vec3::Y * height;
        app(&gpu, from, from + way, Some(full))
    };
    let below = take(&mut at(100.0, up), 16, "below");
    let within = take(&mut at(2_100.0, NORTH), 16, "within");
    let above = take(&mut at(12_000.0, down), 16, "above");
    // In a cloud everything is the same everywhere.
    let [top, bottom] = [rows(&within, 0..60), rows(&within, 210..270)];
    assert!((top - bottom).abs() < 60.0, "{top} {bottom}");
    // The sun shines on the top.
    let [below, above] = [&below, &above].map(|picture| rows(picture, 60..210));
    assert!(above > below * 1.15 && below > 20.0, "{above} {below}");
}

#[test]
fn any_size_and_quality_works() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu, EYE, EYE + NORTH, Some(Clouds::BROKEN));
    let qualities = [CloudQuality::Low, CloudQuality::High, CloudQuality::Film];
    for (size, quality) in [[1, 1], [7, 301], [333, 5]].into_iter().zip(qualities) {
        app.insert_resource(quality);
        for _ in 0..3 {
            app.frame(FRAME);
            Picture::take(&mut app, size);
        }
    }
    // The same clouds show in all, also far away. Rays that stop too early lose those.
    let all = qualities.map(|quality| {
        app.insert_resource(quality);
        take(&mut app, 40, &format!("{quality:?}"))
    });
    for (picture, most, most_much) in [(&all[0], 6.5, 0.02), (&all[1], 4.0, 0.008)] {
        let (mean, much) = difference(picture, &all[2]);
        println!("quality: {mean} {much}");
        assert!(mean < most && much < most_much, "{mean} {much}");
    }
}

#[test]
fn far_clouds_behind_others_are_not_lost() {
    let Some(gpu) = Gpu::for_test() else { return };
    let from = Vec3::Y * 900.0;
    let mut app = app(&gpu, from, from - Vec3::Z, Some(Clouds::BROKEN));
    let mut worst = 0.0_f32;
    for i in 0..6 {
        let around = Quat::from_rotation_y(f32::from(i as u8) * 1.05);
        move_camera(&mut app, |place| {
            place.rotation = around * Quat::from_rotation_x(0.12);
        });
        let [high, film] = [CloudQuality::High, CloudQuality::Film].map(|quality| {
            app.insert_resource(quality);
            take(&mut app, 32, &format!("far-{i}-{quality:?}"))
        });
        worst = worst.max(difference(&high, &film).1);
    }
    println!("lost: {worst}");
    assert!(worst < 0.012, "{worst}");
}

#[test]
fn light_does_not_jump_in_flight() {
    let Some(gpu) = Gpu::for_test() else { return };
    let from = Vec3::Y * 500.0;
    let still = Clouds {
        wind: [0.0, 0.0],
        ..Clouds::BROKEN
    };
    let mut app = app(&gpu, from, from - Vec3::Z, Some(still));
    app.insert_resource(CloudQuality::Film);
    let mut much = |x: f32| {
        let [a, b] = [-0.05, 0.05].map(|more| {
            let now = Position::new(Sector::default(), Vec3::new(x + more, 500.0, 3.0));
            let world = app.world_mut();
            let mut cameras = world.query_filtered::<(&mut Sector, &mut Transform), With<Camera>>();
            let (mut sector, mut place) = cameras.single_mut(world).expect("one camera");
            *sector = now.sector;
            place.translation = now.local;
            place.rotation = Quat::from_rotation_y(1.05) * Quat::from_rotation_x(0.14);
            take(&mut app, 32, &format!("step-{x}-{more}"))
        });
        difference(&a, &b).0
    };
    // The volume of light moves along at some of these places. That must not show more than
    // such a small step does elsewhere.
    let usual = much(150.0).max(much(700.0));
    for x in [52.084, 104.167, 156.25, 1_250.0] {
        let mean = much(x);
        println!("step: {mean}, elsewhere {usual}");
        assert!(mean < usual * 1.4 + 0.05, "{x}: {mean} {usual}");
    }
}

#[test]
fn all_types_of_clouds_show() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu, EYE, EYE + NORTH, Some(NONE));
    let clear = take(&mut app, 2, "type-none");
    let low = [
        Clouds::CUMULUS,
        Clouds::STRATOCUMULUS,
        Clouds::STRATUS,
        Clouds::NIMBOSTRATUS,
        Clouds::CUMULONIMBUS,
    ];
    let high = [
        HighClouds::CIRRUS,
        HighClouds::CIRROSTRATUS,
        HighClouds::CIRROCUMULUS,
        HighClouds::ALTOCUMULUS,
        HighClouds::ALTOSTRATUS,
    ];
    let mut last = clear.clone();
    for (i, clouds) in low
        .into_iter()
        .chain(high.map(|high| NONE.under(high)))
        .enumerate()
    {
        app.insert_resource(clouds);
        let picture = take(&mut app, 20, &format!("type-{i}"));
        let (from_clear, _) = difference(&picture, &clear);
        let (from_last, _) = difference(&picture, &last);
        assert!(
            from_clear > 2.0 && from_last > 2.0,
            "{i}: {from_clear} {from_last}"
        );
        last = picture;
    }
}
