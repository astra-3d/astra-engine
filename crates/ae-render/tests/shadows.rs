//! Things cast shadows in the light of the sun.

use ae_app::App;
use ae_ecs::prelude::*;
use ae_render::{
    Camera, Detail, Gpu, Material, Mesh, MeshId, MeshInstance, Model, Picture, Scene, SceneGem,
    Sun, SunShadow, WaitsForKinds,
};
use ae_world::Transform;
use ae_world::glam::Vec3;

const SIZE: [u32; 2] = [480, 270];

#[derive(Component)]
struct Thing;

/// Something over a grey floor, with the sun at the left.
fn app(gpu: &Gpu, thing: impl FnOnce(&mut Scene) -> (MeshId, Transform)) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem).insert_resource(WaitsForKinds);
    Picture::set_up(&mut app, gpu);
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let grey = scene.add_material(Material::default());
    let floor = scene.add_mesh(&Mesh::cuboid(Vec3::new(400.0, 1.0, 400.0), grey));
    let (mesh, place) = thing(&mut scene);
    let world = app.world_mut();
    world.insert_resource(Sun {
        direction: Vec3::new(-1.0, 1.0, 0.0).normalize(),
        ..Sun::default()
    });
    let under = Transform::at(Vec3::NEG_Y * 0.5);
    world.spawn((MeshInstance(floor.unwrap()), under));
    world.spawn((MeshInstance(mesh), place, Thing));
    let eye = Transform::at(Vec3::new(0.0, 9.0, 6.0)).looking_at(Vec3::ZERO);
    world.spawn((Camera::default(), eye));
    app
}

fn take(app: &mut App) -> Picture {
    Picture::take(app, SIZE)
}

/// How green a pixel is.
fn green(picture: &Picture, x: u32, y: u32) -> u8 {
    picture.at(x, y)[1]
}

/// How bright the floor is at the left and at the right of the middle.
fn sides(picture: &Picture) -> [i32; 2] {
    [0.3, 0.7].map(|x| {
        let [x, y] = [x * SIZE[0] as f32, 0.5 * SIZE[1] as f32];
        i32::from(green(picture, x as u32, y as u32))
    })
}

fn change<C: Component<Mutability = bevy_ecs::component::Mutable>>(
    app: &mut App,
    change: impl Fn(&mut C),
) {
    let world = app.world_mut();
    let mut all = world.query_filtered::<&mut C, With<Thing>>();
    change(&mut all.single_mut(world).unwrap());
}

#[test]
fn a_box_has_its_shadow_on_the_side_away_from_the_sun() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu, |scene| {
        let red = scene.add_material(Material::default());
        let mesh = scene.add_mesh(&Mesh::cuboid(Vec3::splat(2.0), red));
        (mesh.unwrap(), Transform::at(Vec3::Y * 2.5))
    });
    let [left, right] = sides(&take(&mut app));
    assert!(left > right + 40, "{left} {right}");
    // It goes along at once.
    change::<Transform>(&mut app, |place| place.translation.x = -5.0);
    let [_, right] = sides(&take(&mut app));
    assert!((left - right).abs() < 12, "{left} {right}");
    change::<Transform>(&mut app, |place| place.translation.x = 0.0);
    app.world_mut().resource_mut::<SunShadow>().is_on = false;
    let [_, right] = sides(&take(&mut app));
    assert!((left - right).abs() < 12, "{left} {right}");
}

#[test]
fn a_floor_does_not_shade_itself() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu, |scene| {
        let red = scene.add_material(Material::default());
        let mesh = scene.add_mesh(&Mesh::cuboid(Vec3::splat(0.1), red));
        (mesh.unwrap(), Transform::at(Vec3::Y * -5.0))
    });
    for sun in [Vec3::new(-1.0, 0.08, 0.3), Vec3::new(0.2, 1.0, 0.1)] {
        app.world_mut().resource_mut::<Sun>().direction = sun.normalize();
        let with = take(&mut app);
        app.world_mut().resource_mut::<SunShadow>().is_on = false;
        let without = take(&mut app);
        app.world_mut().resource_mut::<SunShadow>().is_on = true;
        let pairs = with.pixels.iter().zip(&without.pixels);
        let most = pairs.map(|(a, b)| a[1].abs_diff(b[1])).max().unwrap();
        assert!(most <= 2, "{sun}: {most}");
    }
}

#[test]
fn regolith_things_cast_the_same_shadows_as_all_their_triangles() {
    let Some(gpu) = Gpu::for_test() else { return };
    let models = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ae-editor/examples/project/models"
    );
    for name in ["boulder.glb", "fern.glb"] {
        let pictures = [Detail::Regolith, Detail::Full].map(|detail| {
            let mut app = app(&gpu, |scene| {
                let model = Model::read(format!("{models}/{name}")).unwrap();
                let mesh = scene.add_model(model.with_detail(detail)).unwrap();
                let (middle, radius) = scene.bounds(mesh);
                let size = 2.0 / radius;
                let place = Transform {
                    translation: Vec3::Y * 3.5 - middle * size,
                    scale: Vec3::splat(size),
                    ..Transform::IDENTITY
                };
                (mesh, place)
            });
            for _ in 0..30 {
                let _ = Picture::take(&mut app, SIZE);
            }
            take(&mut app)
        });
        if let Ok(folder) = std::env::var("AE_SHADOW_PICTURES") {
            for (picture, way) in pictures.iter().zip(["regolith", "full"]) {
                picture.save(format!("{folder}/{name}-{way}.png")).unwrap();
            }
        }
        // Only the floor at the right, where nothing but the shadow is.
        let mut dark = [0; 2];
        let mut differ = 0;
        for y in 0..SIZE[1] {
            for x in SIZE[0] * 5 / 8..SIZE[0] {
                let [a, b] = [0, 1].map(|i| green(&pictures[i], x, y));
                let lit = green(&pictures[1], SIZE[0] - 1, y);
                dark[0] += u32::from(a < lit.saturating_sub(20));
                dark[1] += u32::from(b < lit.saturating_sub(20));
                differ += u32::from(a.abs_diff(b) > 60);
            }
        }
        println!("{name}: {dark:?} in the shadow, {differ} differ much");
        assert!(dark[1] > 500, "{name}: {dark:?}");
        assert!(dark[0].abs_diff(dark[1]) * 20 < dark[1], "{name}: {dark:?}");
        assert!(differ * 20 < dark[1], "{name}: {differ} of {dark:?}");
    }
}
