//! Clouds close to the horizon. With `AE_PICTURES=folder`, the pictures are written there.

use std::time::Duration;

use ae_gem_atmosphere_client::*;
use ae_gem_clouds_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};

const SIZE: [u32; 2] = [640, 360];

/// Looks at the horizon over a dark plain, with 16 degrees from the top to the bottom.
fn take(gpu: &Gpu, clouds: Clouds, around: f32, name: &str) -> Picture {
    let mut app = App::new();
    app.add_gem(SceneGem)
        .add_gem(AtmosphereGem)
        .add_gem(CloudGem::default())
        .insert_resource(clouds);
    Picture::set_up(&mut app, gpu);
    app.world_mut().resource_mut::<Sun>().direction = sun_direction(12.0, 45.0, 10.0);
    app.world_mut().resource_mut::<Atmosphere>().haze = 2.0;
    let place = Transform {
        rotation: Quat::from_rotation_y(around),
        ..Transform::at(Vec3::Y * 5.0)
    };
    let camera = Camera {
        fov_y: 16.0_f32.to_radians(),
        ..Camera::default()
    };
    app.world_mut().spawn((camera, place));
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let dark = scene.add_material(Material {
        base_color: [0.0, 0.0, 0.0, 1.0],
        roughness: 1.0,
        ..Material::default()
    });
    let size = Vec3::new(40_000.0, 1.0, 40_000.0);
    let mesh = MeshInstance(scene.add_mesh(&Mesh::cuboid(size, dark)).unwrap());
    app.world_mut().spawn((Transform::at(Vec3::NEG_Y), mesh));
    app.run_ticks(1).unwrap();
    for _ in 0..32 {
        app.frame(Duration::from_millis(16));
        Picture::take(&mut app, SIZE);
    }
    let picture = Picture::take(&mut app, SIZE);
    if let Ok(folder) = std::env::var("AE_PICTURES") {
        picture
            .save(format!("{folder}/horizon-{name}-{around}.png"))
            .unwrap();
    }
    picture
}

fn mean(picture: &Picture, rows: std::ops::Range<u32>) -> Vec3 {
    let count = (rows.len() as u32 * SIZE[0]) as f32;
    rows.flat_map(|y| (0..SIZE[0]).map(move |x| (x, y)))
        .map(|(x, y)| picture.at(x, y))
        .map(|[r, g, b, _]| Vec3::new(r.into(), g.into(), b.into()))
        .sum::<Vec3>()
        / count
}

#[test]
fn no_bright_line_lies_under_a_closed_sky() {
    let Some(gpu) = Gpu::for_test() else { return };
    for (name, clouds) in [
        ("nimbostratus", Clouds::NIMBOSTRATUS),
        ("storm", Clouds::CUMULONIMBUS),
    ] {
        for around in [0.0, 1.0] {
            let picture = take(&gpu, clouds, around, name);
            // The plain begins at the middle row.
            let above = mean(&picture, 120..150).element_sum();
            let line = (170..SIZE[1] / 2)
                .map(|y| mean(&picture, y..y + 1).element_sum())
                .fold(0.0, f32::max);
            println!("{name} {around}: line {line}, above {above}");
            assert!(line < above * 1.08, "{name}: {line} {above}");
        }
    }
}

#[test]
fn far_clouds_have_the_colour_of_the_air_around_them() {
    let Some(gpu) = Gpu::for_test() else { return };
    for around in [0.0, 1.0, 2.5] {
        let picture = take(&gpu, Clouds::CUMULUS, around, "cumulus");
        // White clouds far away are a little yellow, as air takes the blue. They must not be
        // bluer than the sky between them, or that would look green.
        let far = mean(&picture, 150..175);
        println!("far {around}: {far}");
        assert!(far.z - far.x < 35.0, "{far}");
    }
}
