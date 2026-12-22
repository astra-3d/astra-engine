//! Pictures of the sky, in place of the computed one and behind the air. With
//! `AE_PICTURES=folder`, the pictures are written there.

use ae_gem_atmosphere_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Image, ImageKind, Look, Picture, SceneGem, Tone};

const SIZE: [u32; 2] = [320, 180];

fn app(gpu: &Gpu, look: Vec3, sun: Vec3, skybox: Skybox) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem).add_gem(AtmosphereGem);
    Picture::set_up(&mut app, gpu);
    app.world_mut().resource_mut::<Sun>().direction = sun;
    app.world_mut().resource_mut::<Atmosphere>().adapt = 0.0;
    app.world_mut().resource_mut::<Look>().tone = Tone::Plain;
    app.insert_resource(skybox);
    let place = Transform::at(Vec3::Y * 2.0).looking_at(Vec3::Y * 2.0 + look);
    app.world_mut().spawn((Camera::default(), place));
    app
}

fn take(app: &mut App, name: &str) -> Picture {
    let picture = Picture::take(app, SIZE);
    if let Ok(folder) = std::env::var("AE_PICTURES") {
        picture.save(format!("{folder}/{name}.png")).unwrap();
    }
    picture
}

/// A colour for each way: right, left, up, down, front, back.
const COLORS: [[u8; 4]; 6] = [
    [255, 0, 0, 255],
    [0, 255, 255, 255],
    [0, 0, 255, 255],
    [255, 255, 0, 255],
    [0, 255, 0, 255],
    [255, 0, 255, 255],
];

const WAYS: [Vec3; 6] = [
    Vec3::X,
    Vec3::NEG_X,
    Vec3::Y,
    Vec3::NEG_Y,
    Vec3::NEG_Z,
    Vec3::Z,
];

/// Faces with a white quarter in their upper right corner.
fn faces() -> SkyImage {
    let side = 64;
    SkyImage::from_faces(&COLORS.map(|color| {
        Image {
            size: [side; 2],
            pixels: (0..side * side)
                .map(|i| match (i % side >= side / 2, i / side < side / 2) {
                    (true, true) => [255; 4],
                    _ => color,
                })
                .collect(),
            kind: ImageKind::Color,
        }
    }))
    .unwrap()
}

#[test]
fn faces_are_where_they_belong_and_not_mirrored() {
    let Some(gpu) = Gpu::for_test() else { return };
    for (i, way) in WAYS.into_iter().enumerate() {
        // `looking_at` cannot look straight up or down.
        let look = way + Vec3::NEG_Z * if way.y == 0.0 { 0.0 } else { 0.01 };
        let mut app = app(&gpu, look, Vec3::Y, Skybox::instead(faces()));
        let picture = take(&mut app, &format!("face-{i}"));
        let at = |x, y| picture.at(x, y);
        assert_eq!(at(130, 60), COLORS[i], "{way}");
        assert_eq!(at(130, 120), COLORS[i], "{way}");
        assert_eq!(at(190, 120), COLORS[i], "{way}");
        assert_eq!(at(190, 60), [255; 4], "{way}");
    }
}

#[test]
fn a_skybox_can_be_turned_and_changed() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut skybox = Skybox::instead(faces());
    // What was in front is on the left, so the right is in front.
    skybox.rotation = Quat::from_rotation_y(90_f32.to_radians());
    let mut app = app(&gpu, Vec3::NEG_Z, Vec3::Y, skybox);
    assert_eq!(take(&mut app, "turned").at(130, 120), COLORS[0]);
    let gray = SkyImage::from_panorama([4, 2], &[[0.25; 3]; 8]).unwrap();
    app.insert_resource(Skybox::instead(gray));
    let [r, g, b, _] = take(&mut app, "gray").at(130, 120);
    assert!(r == g && g == b && r.abs_diff(137) < 2, "{r} {g} {b}");
    // The ground gets the light of the picture.
    let ambient = app.world().resource::<Sun>().ambient;
    assert!(
        ambient.iter().all(|c| (c - 0.25).abs() < 0.01),
        "{ambient:?}"
    );
    app.world_mut().remove_resource::<Skybox>();
    let picture = take(&mut app, "without");
    let [r, _, b, _] = picture.at(160, 40);
    assert!(b > r, "the computed sky is back");
}

#[test]
fn stars_are_seen_at_night_only() {
    let Some(gpu) = Gpu::for_test() else { return };
    // One bright star in the north, 20 degrees up.
    let size = [1024_u32, 512];
    let mut pixels = vec![[0.0; 3]; (size[0] * size[1]) as usize];
    let row = (70.0 / 180.0 * size[1] as f32) as usize;
    for y in row - 1..=row + 1 {
        for x in 511..=513 {
            pixels[y * size[0] as usize + x] = [0.5; 3];
        }
    }
    let stars = SkyImage::from_panorama(size, &pixels).unwrap();
    let look = Vec3::new(0.0, 20_f32.to_radians().tan(), -1.0);
    let shown = |hour: f32| {
        let sun = sun_direction(hour, 45.0, 0.0);
        let mut app = app(&gpu, look, sun, Skybox::behind(stars.clone()));
        let picture = take(&mut app, &format!("stars-{hour}"));
        let light = |x, y| {
            picture.at(x, y)[..3]
                .iter()
                .map(|&c| u32::from(c))
                .sum::<u32>()
        };
        light(160, 90) as f32 / light(100, 90).max(1) as f32
    };
    let (night, day) = (shown(0.0), shown(12.0));
    assert!(night > 8.0, "{night}");
    assert!(day < 2.0, "{day}");
}
