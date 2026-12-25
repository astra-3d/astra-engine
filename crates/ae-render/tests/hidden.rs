//! Regolith things behind others are left out, and nobody can see that.

use ae_app::App;
use ae_ecs::prelude::*;
use ae_render::{
    Camera, Detail, Extras, Gpu, Kind, Material, Mesh, MeshInstance, Model, Picture, RegolithStats,
    Scene, SceneGem, WaitsForKinds,
};
use ae_world::glam::{Affine3A, Quat, Vec3};
use ae_world::{Sector, Transform};

const SIZE: [u32; 2] = [500, 281];

#[derive(Component)]
struct Wall;

const MIRROR: &str = "fn surface(at: Pixel) -> Surface {
    var out: Surface;
    out.color = vec3f(0.9);
    out.metallic = 1.0;
    out.roughness = 0.2;
    out.normal = at.normal;
    return out;
}";

/// Rocks and ferns behind a wall, with and without leaving out what is hidden.
fn app(gpu: &Gpu, all: bool, mirrors: bool) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem).insert_resource(WaitsForKinds);
    Picture::set_up(&mut app, gpu);
    let mut scene = app.world_mut().resource_mut::<Scene>();
    scene.draw_hidden(all);
    let models = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ae-editor/examples/project/models"
    );
    let [rock, fern] = ["boulder.glb", "fern.glb"].map(|name| {
        let model = Model::read(format!("{models}/{name}")).unwrap();
        let mesh = scene.add_model(model.with_detail(Detail::Regolith));
        let mut mesh = mesh.unwrap();
        if mirrors {
            let kind = scene.add_kind(Kind {
                name: "mirror".into(),
                wgsl: MIRROR.into(),
                both_sides: true,
                extras: Extras {
                    mirrors: true,
                    ..Extras::default()
                },
                ..Kind::default()
            });
            let material = scene.add_material(Material {
                kind: kind.unwrap(),
                ..Material::default()
            });
            mesh = scene.dress(mesh, &[material]);
        }
        (mesh, scene.bounds(mesh))
    });
    let mut many = Vec::new();
    for i in 0..20_u8 {
        for k in 0..20_u8 {
            let (mesh, (middle, radius)) = if (i + k) % 3 == 0 { rock } else { fern };
            let turn = Quat::from_rotation_y(f32::from(i) * 2.4 + f32::from(k));
            let size = 0.9 / radius;
            let place = Vec3::new(f32::from(i) * 2.0 - 19.0, 0.9, f32::from(k) * -2.0);
            let place = place - turn * middle * size;
            let place = Affine3A::from_scale_rotation_translation(Vec3::splat(size), turn, place);
            many.push((mesh, place));
        }
    }
    let _ = scene.add_many(Sector::ORIGIN, &many);
    let grey = scene.add_material(Material::default());
    let wall = scene.add_mesh(&Mesh::cuboid(Vec3::ONE, grey)).unwrap();
    let place = Transform {
        translation: Vec3::new(-6.0, 2.0, 2.0),
        scale: Vec3::new(20.0, 4.0, 0.3),
        ..Transform::IDENTITY
    };
    let world = app.world_mut();
    world.spawn((MeshInstance(wall), place, Wall));
    world.spawn((Camera::default(), Transform::IDENTITY));
    app
}

fn change<F: Component>(app: &mut App, place: Transform) {
    let world = app.world_mut();
    let mut all = world.query_filtered::<&mut Transform, With<F>>();
    *all.single_mut(world).unwrap() = place;
}

#[test]
fn nothing_is_missing_even_for_one_frame() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut apps = [false, true].map(|all| app(&gpu, all, false));
    let look = |x: f32, y: f32, z: f32, to: [f32; 3]| {
        Transform::at(Vec3::new(x, y, z)).looking_at(Vec3::from(to))
    };
    let places = [
        look(-6.0, 1.5, 8.0, [-6.0, 1.0, 0.0]),
        // Around the corner in one step.
        look(8.0, 1.5, 6.0, [0.0, 1.0, -10.0]),
        look(-6.0, 1.5, 8.0, [-6.0, 1.0, 0.0]),
        // Turned around, and back.
        look(-6.0, 1.5, 8.0, [-6.0, 1.0, 20.0]),
        look(-6.0, 1.5, 8.0, [-6.0, 1.0, 0.0]),
        // Above it, then in the middle of the plants.
        look(-6.0, 12.0, 9.0, [-6.0, 0.0, -10.0]),
        look(0.0, 0.7, -9.0, [0.3, 0.7, -20.0]),
    ];
    // Everything that is needed gets loaded, so that only the last frame counts.
    for place in &places {
        for app in &mut apps {
            change::<Camera>(app, *place);
            for _ in 0..6 {
                Picture::take(app, SIZE);
            }
        }
    }
    let mut most = [0; 2];
    let mut worst = 0;
    let mut same = |apps: &mut [App; 2], what: &str| {
        let [a, b] = apps.each_mut().map(|app| Picture::take(app, SIZE));
        let both = || a.pixels.iter().zip(&b.pixels);
        // What is drawn first is not the same, and rounding in the graphics card depends on that. A
        // smooth edge changes a little from frame to frame, also with everything drawn.
        let missing = both().filter(|(a, b)| a[3].abs_diff(b[3]) > 100).count();
        let is_other = |a: &[u8; 4], b: &[u8; 4]| (0..3).any(|i| a[i].abs_diff(b[i]) > 8);
        let other = both().filter(|(a, b)| is_other(a, b)).count();
        if let Ok(folder) = std::env::var("AE_TEST_PICTURES")
            && missing + other > 20
        {
            a.save(format!("{folder}/hidden-left-out.png")).unwrap();
            b.save(format!("{folder}/hidden-all.png")).unwrap();
        }
        assert!(
            missing == 0 && other <= 20,
            "{what}: {missing} missing, {other} other"
        );
        worst = worst.max(other);
        for (most, app) in most.iter_mut().zip(apps) {
            let stats = app.world().resource::<RegolithStats>();
            *most = stats.hidden.max(*most);
        }
    };
    for (i, place) in places.iter().enumerate() {
        for app in &mut apps {
            change::<Camera>(app, *place);
        }
        for frame in 0..4 {
            same(&mut apps, &format!("place {i}, frame {frame}"));
        }
    }
    // Small steps past the end of the wall.
    for step in 0..30_u8 {
        for app in &mut apps {
            let x = f32::from(step) * 0.5 - 6.0;
            change::<Camera>(app, look(x, 1.5, 8.0, [x, 1.0, 0.0]));
        }
        same(&mut apps, &format!("step {step}"));
    }
    // The wall is gone from one frame to the next.
    for app in &mut apps {
        change::<Camera>(app, places[0]);
    }
    same(&mut apps, "before the wall goes");
    for app in &mut apps {
        change::<Wall>(app, Transform::at(Vec3::Y * -50.0));
    }
    same(&mut apps, "without the wall");
    println!("{most:?} left out, {worst} pixels are a little different");
    assert!(most[0] > 50 && most[1] == 0, "{most:?}");
}

/// Those are drawn a second time over themselves, only where the depth is the same.
#[test]
fn mirrors_that_were_hidden_mirror_at_once() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut apps =
        [(false, true), (true, true), (true, false)].map(|(all, mirrors)| app(&gpu, all, mirrors));
    let eye = Vec3::new(-6.0, 1.5, 8.0);
    let place = Transform::at(eye).looking_at(Vec3::new(-6.0, 1.0, 0.0));
    for app in &mut apps {
        change::<Camera>(app, place);
        for _ in 0..4 {
            Picture::take(app, SIZE);
        }
        change::<Wall>(app, Transform::at(Vec3::Y * -50.0));
    }
    let [left_out, all, dull] = apps.each_mut().map(|app| Picture::take(app, SIZE));
    let differ = |a: &Picture, b: &Picture| {
        let both = a.pixels.iter().zip(&b.pixels);
        let differ = |a: &[u8; 4], b: &[u8; 4]| (0..3).any(|i| a[i].abs_diff(b[i]) > 8);
        both.filter(|(a, b)| differ(a, b)).count()
    };
    assert!(differ(&all, &dull) > 2000, "{}", differ(&all, &dull));
    assert!(differ(&left_out, &all) <= 40, "{}", differ(&left_out, &all));
}
