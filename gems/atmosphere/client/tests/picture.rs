//! What sky and haze look like. With `AE_PICTURES=folder`, the pictures are written there.

use ae_gem_atmosphere_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Kind, Look, Picture, SceneGem, Tone, WaitsForKinds};

const SIZE: [u32; 2] = [320, 180];

fn app(gpu: &Gpu, from: Vec3, to: Vec3, sun: Vec3) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem).add_gem(AtmosphereGem);
    Picture::set_up(&mut app, gpu);
    app.world_mut().resource_mut::<Sun>().direction = sun;
    let place = Transform::at(from).looking_at(to);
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

/// The average colour of a row.
fn row(picture: &Picture, y: u32) -> Vec3 {
    let sum: Vec3 = (0..SIZE[0])
        .map(|x| {
            let [r, g, b, _] = picture.at(x, y).map(f32::from);
            Vec3::new(r, g, b)
        })
        .sum();
    sum / SIZE[0] as f32
}

#[test]
fn the_sky_is_blue_and_paler_at_the_horizon() {
    let Some(gpu) = Gpu::for_test() else { return };
    let from = Vec3::Y * 2.0;
    let sun = sun_direction(11.0, 45.0, 10.0);
    // North, away from the sun.
    let picture = take(&mut app(&gpu, from, from - Vec3::Z, sun), "day");
    assert!(picture.pixels.iter().all(|p| p[3] == 255));
    let (high, low) = (row(&picture, 5), row(&picture, 86));
    assert!(high.z > high.x * 1.3, "{high}");
    assert!(low.z / low.x < high.z / high.x * 0.8, "{low} {high}");
    // Sky and ground meet in the middle of the picture, and no row there is out of line.
    let ground = row(&picture, 170);
    assert!(
        ground.element_sum() < low.element_sum() * 0.8,
        "{ground} {low}"
    );
}

#[test]
fn the_horizon_is_not_green_by_day() {
    let Some(gpu) = Gpu::for_test() else { return };
    let from = Vec3::Y * 2.0;
    for hour in [9.0, 11.0, 13.0, 15.0] {
        let sun = sun_direction(hour, 45.0, 10.0);
        let picture = take(&mut app(&gpu, from, from - Vec3::Z, sun), "horizon");
        for y in 60..89 {
            let color = row(&picture, y);
            assert!(color.y - color.z < 3.0, "{hour} {y}: {color}");
        }
    }
}

#[test]
fn the_sun_is_where_its_light_comes_from() {
    let Some(gpu) = Gpu::for_test() else { return };
    let from = Vec3::Y * 2.0;
    for hour in [7.0, 12.0, 17.5] {
        let sun = sun_direction(hour, 45.0, 10.0);
        let mut app = app(&gpu, from, from + sun, sun);
        app.world_mut().resource_mut::<Look>().tone = Tone::Plain;
        app.world_mut().resource_mut::<Atmosphere>().adapt = 0.0;
        app.world_mut().resource_mut::<Look>().exposure = 0.05;
        let picture = take(&mut app, &format!("sun-{hour}"));
        let bright = |x, y| u32::from(picture.at(x, y)[0]);
        assert!(bright(160, 90) > 200, "{hour}: {}", bright(160, 90));
        assert!(bright(140, 90) < 150, "{hour}: {}", bright(140, 90));
    }
}

#[test]
fn far_things_fade_into_the_haze() {
    let Some(gpu) = Gpu::for_test() else { return };
    let from = Vec3::Y * 500.0;
    let sun = sun_direction(11.0, 45.0, 10.0);
    let mut app = app(&gpu, from, from - Vec3::Z, sun);
    // Black boxes of the same size in the picture, at 100 m, 5 km and 60 km.
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let black = scene.add_material(Material {
        base_color: [0.0, 0.0, 0.0, 1.0],
        roughness: 1.0,
        ..Material::default()
    });
    let mesh = MeshInstance(scene.add_mesh(&Mesh::cuboid(Vec3::ONE, black)).unwrap());
    for (x, away) in [(-0.4, 100.0), (0.0, 5_000.0), (0.4, 60_000.0)] {
        let place = Vec3::new(x * away, 500.0, -away);
        app.world_mut().spawn((
            mesh,
            Transform {
                scale: Vec3::splat(away * 0.1),
                ..Transform::at(place)
            },
        ));
    }
    let picture = take(&mut app, "haze");
    let at = |x: f32| {
        let pixel = 160.0 + x / 45_f32.to_radians().mul_add(0.5, 0.0).tan() * 90.0;
        let [r, g, b, _] = picture.at(pixel as u32, 90).map(f32::from);
        Vec3::new(r, g, b)
    };
    let [near, middle, far] = [-0.4, 0.0, 0.4].map(at);
    assert!(near.max_element() < 25.0, "{near}");
    assert!(
        middle.y > near.y + 15.0 && far.y > middle.y + 30.0,
        "{near} {middle} {far}"
    );
    // Air makes far mountains blue.
    assert!(middle.z > middle.x * 1.2, "{middle}");
}

/// A plate that hides all behind it looks the same whether it is drawn as a solid or a see-through
/// thing, at every distance. One that hides nothing is not there.
#[test]
fn see_through_things_fade_like_solid_ones() {
    let Some(gpu) = Gpu::for_test() else { return };
    let from = Vec3::Y * 500.0;
    let sun = sun_direction(11.0, 45.0, 10.0);
    let seen = |away: f32, see_through: bool, opacity: f32| {
        let mut app = app(&gpu, from, from - Vec3::Z, sun);
        app.insert_resource(WaitsForKinds);
        let mut scene = app.world_mut().resource_mut::<Scene>();
        let wgsl = format!(
            "fn surface(at: Pixel) -> Surface {{
                var out: Surface;
                out.normal = at.normal;
                out.color = vec3f(0.3, 0.1, 0.05);
                out.roughness = 1.0;
                out.opacity = {opacity:?};
                return out;
            }}"
        );
        let kind = scene.add_kind(Kind {
            name: "plate".into(),
            wgsl: wgsl.into(),
            see_through,
            ..Kind::default()
        });
        let material = scene.add_material(Material {
            kind: kind.unwrap(),
            ..Material::default()
        });
        let plate = Mesh::cuboid(Vec3::new(1.0, 1.0, 0.001), material);
        let plate = MeshInstance(scene.add_mesh(&plate).unwrap());
        app.world_mut().spawn((
            plate,
            Transform {
                scale: Vec3::splat(away * 0.3),
                ..Transform::at(from - Vec3::Z * away)
            },
        ));
        let name = format!("plate-{away}-{see_through}-{opacity}");
        let [r, g, b, _] = take(&mut app, &name).at(160, 90).map(f32::from);
        Vec3::new(r, g, b)
    };
    let mut last = Vec3::ZERO;
    for away in [20.0, 2_000.0, 20_000.0] {
        let [solid, glass] = [false, true].map(|is| seen(away, is, 1.0));
        assert!(
            (solid - glass).abs().max_element() < 4.0,
            "{away}: {solid} {glass}"
        );
        assert!((solid - last).abs().max_element() > 10.0, "{solid} {last}");
        last = solid;
    }
    let none = [20.0, 20_000.0].map(|away| seen(away, true, 0.0));
    assert!((none[0] - none[1]).abs().max_element() < 2.0, "{none:?}");
}

/// Polished metal looks like what is above it, and rough metal like the average of that.
#[test]
fn metal_mirrors_the_sky() {
    let Some(gpu) = Gpu::for_test() else { return };
    let sun = sun_direction(17.0, 45.0, 10.0);
    let from = Vec3::Y * 2.0;
    // Down on a floor, and up to where its mirrored picture is.
    let way = Vec3::new(0.0, -1.0, -1.0);
    let seen = |floor: Option<f32>, way: Vec3| {
        let mut app = app(&gpu, from, from + way, sun);
        if let Some(roughness) = floor {
            let mut scene = app.world_mut().resource_mut::<Scene>();
            let metal = scene.add_material(Material {
                base_color: [1.0; 4],
                roughness,
                metallic: 1.0,
                ..Material::default()
            });
            let floor = Mesh::cuboid(Vec3::new(200.0, 0.1, 200.0), metal);
            let floor = MeshInstance(scene.add_mesh(&floor).unwrap());
            app.world_mut().spawn((floor, Transform::IDENTITY));
        }
        let name = format!("metal-{}-{}", floor.unwrap_or(9.0), way.y);
        let [r, g, b, _] = take(&mut app, &name).at(160, 90).map(f32::from);
        Vec3::new(r, g, b)
    };
    let sky = seen(None, way * Vec3::new(1.0, -1.0, 1.0));
    let mirror = seen(Some(0.05), way);
    assert!((sky - mirror).abs().max_element() < 8.0, "{sky} {mirror}");
    let rough = seen(Some(0.6), way);
    assert!(rough.min_element() > 30.0, "{rough}");
}

#[test]
fn nights_are_dark_and_not_black() {
    let Some(gpu) = Gpu::for_test() else { return };
    let from = Vec3::Y * 2.0;
    let at = |hour: f32| {
        let sun = sun_direction(hour, 45.0, 0.0);
        let mut app = app(&gpu, from, from - Vec3::X + Vec3::Y * 0.2, sun);
        let picture = take(&mut app, &format!("hour-{hour}"));
        let sun = *app.world().resource::<Sun>();
        (row(&picture, 40).element_sum(), sun)
    };
    let (day, _) = at(13.0);
    let (dusk, _) = at(18.3);
    let (night, sun) = at(23.0);
    assert!(day > dusk && dusk > night, "{day} {dusk} {night}");
    assert_eq!(sun.color, [0.0; 3]);
    assert!(sun.ambient[2] > 0.0);
}
