//! The map that takes sunlight away falls where the light would go.

use ae_app::App;
use ae_render::*;
use ae_world::glam::Vec3;
use ae_world::{Position, Transform};

const SIZE: [u32; 2] = [200, 100];

#[test]
fn shade_falls_along_the_light_and_not_on_what_is_over_it() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = App::new();
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, &gpu);
    let world = app.world_mut();
    world.resource_mut::<Look>().tone = Tone::Plain;
    // From +x, 45 degrees high.
    *world.resource_mut::<Sun>() = Sun {
        direction: Vec3::new(1.0, 1.0, 0.0),
        color: [1.0; 3],
        ambient: [0.05; 3],
    };
    let mut scene = world.resource_mut::<Scene>();
    let white = scene.add_material(Material {
        roughness: 1.0,
        ..Material::default()
    });
    let mesh = MeshInstance(scene.add_mesh(&Mesh::cuboid(Vec3::ONE, white)).unwrap());
    // Ground, and a small roof high over the layer.
    for (size, place) in [
        (Vec3::new(8_000.0, 1.0, 4_000.0), Vec3::Y * -0.5),
        (
            Vec3::new(400.0, 1.0, 400.0),
            Vec3::new(-1_800.0, 3_000.0, 0.0),
        ),
    ] {
        world.spawn((
            mesh,
            Transform {
                scale: size,
                ..Transform::at(place)
            },
        ));
    }
    // From straight above, with x to the right: 40 m per pixel on the ground.
    let up = 8_000.0;
    let camera = Camera {
        fov_y: 2.0 * (2_000.0_f32 / up).atan(),
        ..Camera::default()
    };
    let place = Transform::at(Vec3::Y * up).looking_at(Vec3::NEG_Z * 0.01);
    world.spawn((camera, place));

    let take = |app: &mut App| {
        let picture = Picture::take(app, SIZE);
        move |x: f32| picture.at((100.0 + x / 40.0) as u32, 70)[0]
    };
    let without = take(&mut app);
    assert!(without(-3_000.0) > 150 && without(3_000.0) == without(-3_000.0));

    // The layer is 1,000 m high and 500 m thick, and no light gets through where x < 0.
    let mut shade = app.world_mut().resource_mut::<SunShade>();
    shade.area = Some(ShadeArea {
        center: Position::new(Default::default(), Vec3::Y * 1_000.0),
        thick: 500.0,
        spread: 8_000.0,
    });
    let [width, side] = SunShade::SIZE;
    let texels: Vec<u8> = (0..width * side)
        .map(|i| if i % side < side / 2 { 0 } else { 255 })
        .collect();
    let map = shade.map.texture().clone();
    gpu.queue.write_texture(
        map.as_image_copy(),
        &texels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width),
            rows_per_image: None,
        },
        map.size(),
    );
    let picture = Picture::take(&mut app, SIZE);
    let at = |x: f32, y| picture.at((100.0 + x / 40.0) as u32, y)[0];
    // Light that arrives at x came through the layer at x + 1,000.
    assert!(at(-1_200.0, 70) < 80, "{}", at(-1_200.0, 70));
    assert_eq!(at(-800.0, 70), without(-800.0));
    // The roof is seen from closer: 25 m per pixel.
    let roof = picture.at((100.0 - 1_800.0 / 25.0) as u32, 50)[0];
    assert!(roof > 150, "{roof}");
}
