//! How bright light reaches the screen.

use ae_app::App;
use ae_render::*;
use ae_world::Transform;
use ae_world::glam::Vec3;

/// A picture that is filled by a surface of this colour, in light of this brightness.
fn wall(gpu: &Gpu, base: [f32; 3], light: f32, look: Look) -> Picture {
    let mut app = App::new();
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, gpu);
    app.insert_resource(look).insert_resource(Sun {
        color: [0.0; 3],
        ambient: [light; 3],
        ..Sun::default()
    });
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let [r, g, b] = base;
    let material = scene.add_material(Material {
        base_color: [r, g, b, 1.0],
        ..Material::default()
    });
    let mesh = Mesh::cuboid(Vec3::splat(100.0), material);
    let mesh = MeshInstance(scene.add_mesh(&mesh).unwrap());
    let world = app.world_mut();
    world.spawn((mesh, Transform::at(Vec3::Z * -60.0)));
    world.spawn((Camera::default(), Transform::IDENTITY));
    Picture::take(&mut app, [64, 64])
}

fn average(picture: &Picture) -> [f32; 3] {
    [0, 1, 2].map(|i| {
        let sum: u32 = picture.pixels.iter().map(|p| u32::from(p[i])).sum();
        sum as f32 / picture.pixels.len() as f32
    })
}

#[test]
fn brighter_light_is_never_darker_and_colours_turn_white_late() {
    let Some(gpu) = Gpu::for_test() else { return };
    let base = [0.8, 0.2, 0.1];
    let look = Look::default();
    let mut before = [0.0; 3];
    for light in [0.05, 0.2, 0.5, 1.0, 2.0, 8.0, 100.0, 10_000.0] {
        let now = average(&wall(&gpu, base, light, look));
        assert!(
            (0..3).all(|i| now[i] >= before[i] - 0.5),
            "{light}: {now:?}"
        );
        before = now;
    }
    assert!(before.iter().all(|c| *c > 250.0), "{before:?}");
    // At twice the brightness of white, one still sees which colour it is.
    let [r, _, b] = average(&wall(&gpu, base, 2.0, look));
    assert!(r > b + 60.0, "{r} {b}");
}

#[test]
fn exposure_and_light_are_the_same_thing() {
    let Some(gpu) = Gpu::for_test() else { return };
    let look = |exposure| Look {
        exposure,
        ..Look::default()
    };
    let light = wall(&gpu, [0.3; 3], 2.0, look(1.0));
    let exposure = wall(&gpu, [0.3; 3], 1.0, look(2.0));
    assert_eq!(light, exposure);
}

#[test]
fn a_smooth_surface_has_no_bands() {
    let Some(gpu) = Gpu::for_test() else { return };
    // A brightness between two steps of the screen shows as a mix of both, and no other.
    let picture = wall(&gpu, [0.2; 3], 0.3, Look::default());
    let mut values: Vec<u8> = picture.pixels.iter().map(|p| p[0]).collect();
    values.sort_unstable();
    values.dedup();
    assert!(values.len() <= 2, "{values:?}");
    assert!(picture.pixels.iter().all(|p| p[3] == 255));
}

#[test]
fn the_gpu_says_how_long_passes_take() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = App::new();
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, &gpu);
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let mesh = Mesh::cuboid(Vec3::ONE, Default::default());
    let mesh = MeshInstance(scene.add_mesh(&mesh).unwrap());
    let world = app.world_mut();
    world.spawn((mesh, Transform::at(Vec3::Z * -4.0)));
    world.spawn((Camera::default(), Transform::IDENTITY));
    if !world.resource_mut::<RenderGraph>().time_passes(&gpu) {
        return;
    }
    for size in [[640, 480], [64, 64]] {
        Picture::take(&mut app, size);
        let times = app.world().resource::<RenderGraph>().times(&gpu);
        // Clocks of some devices are too coarse to see small passes at all.
        assert!(
            times
                .iter()
                .all(|(_, [from, to])| to >= from && *to < 10_000.0)
        );
        assert!(times.len() <= 3, "{times:?}");
    }
}
