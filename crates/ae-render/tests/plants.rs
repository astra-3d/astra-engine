//! Plants: leaves as loose triangles, and very many of them that come and go.

use ae_app::App;
use ae_ecs::prelude::*;
use ae_render::{
    Camera, Detail, Gpu, Kind, Material, MeshId, Model, Picture, RegolithStats, Scene, SceneGem,
    WaitsForKinds,
};
use ae_world::glam::{Affine3A, Quat, Vec3};
use ae_world::{Sector, Transform};

const SIZE: [u32; 2] = [480, 270];
const FERN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../ae-editor/examples/project/models/fern.glb"
);

fn app(gpu: &Gpu, detail: Detail) -> (App, MeshId) {
    let mut app = App::new();
    app.add_gem(SceneGem);
    app.insert_resource(WaitsForKinds);
    Picture::set_up(&mut app, gpu);
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let model = Model::read(FERN).unwrap().with_detail(detail);
    let mesh = scene.add_model(model).unwrap();
    app.world_mut()
        .spawn((Camera::default(), Transform::IDENTITY));
    (app, mesh)
}

fn look_from(app: &mut App, place: Transform) {
    let world = app.world_mut();
    let mut cameras = world.query_filtered::<&mut Transform, With<Camera>>();
    *cameras.single_mut(world).unwrap() = place;
}

/// The picture, once everything has room.
fn take(app: &mut App) -> Picture {
    for _ in 0..3 {
        Picture::take(app, SIZE);
    }
    Picture::take(app, SIZE)
}

fn drawn(picture: &Picture) -> u32 {
    picture.pixels.iter().filter(|p| p[3] > 0).count() as u32
}

/// How much is there from further and further away, in 1/1000 of what is there with all triangles
/// in a picture with 16 times as many pixels. Of many next to each other, since one alone is only a few pixels far away.
#[test]
fn far_plants_do_not_get_thin() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut apps = [Detail::Regolith, Detail::Full].map(|detail| {
        let (mut app, mesh) = app(&gpu, detail);
        let mut scene = app.world_mut().resource_mut::<Scene>();
        let all: Vec<_> = (0..30_u8)
            .flat_map(|x| (0..16_u8).map(move |y| (x, y)))
            .map(|(x, y)| {
                let place = Vec3::new(f32::from(x) - 14.5, f32::from(y) - 7.5, 0.0) * 1.5;
                let turn = Quat::from_rotation_y(f32::from(x) * 2.4 + f32::from(y));
                (mesh, Affine3A::from_rotation_translation(turn, place))
            })
            .collect();
        let _ = scene.add_many(Sector::ORIGIN, &all);
        app
    });
    for far in [30.0, 45.0, 60.0, 90.0] {
        let place = Transform::at(Vec3::new(0.0, far * 0.3, far)).looking_at(Vec3::ZERO);
        for app in &mut apps {
            look_from(app, place);
        }
        let ours = drawn(&take(&mut apps[0]));
        let all = drawn(&Picture::take(&mut apps[1], SIZE.map(|side| side * 4))) / 16;
        let stats = *apps[0].world().resource::<RegolithStats>();
        println!(
            "{far} m: {ours} of {all} pixels, {} triangles",
            stats.triangles
        );
        let part = ours * 1000 / all;
        // At 90 m each is a single pixel, and covers a little more than it should.
        assert!((900..1500).contains(&part), "{part} of 1000 at {far} m");
        // Of 2,380 that each has.
        assert!(stats.triangles < 480 * 20, "it gets no cheaper");
    }
}

#[test]
fn what_has_a_reach_is_gone_there_without_a_jump() {
    let Some(gpu) = Gpu::for_test() else { return };
    for detail in [Detail::Regolith, Detail::Made, Detail::Full] {
        let (mut app, mesh) = app(&gpu, detail);
        let mut scene = app.world_mut().resource_mut::<Scene>();
        let empty = scene.instance_count();
        let all = [(mesh, Affine3A::IDENTITY)];
        let page = scene.add_many(Sector::ORIGIN, &all);
        let count = |app: &mut App, far: f32, reach: Option<f32>| {
            let mut scene = app.world_mut().resource_mut::<Scene>();
            scene.set_reach(mesh, reach);
            look_from(app, Transform::at(Vec3::Z * far));
            drawn(&take(app))
        };
        let [free, held] = [None, Some(4.0)].map(|reach| count(&mut app, 3.0, reach));
        assert_eq!(free, held, "{detail:?}: nothing happens close by");
        // The camera stays, so that only the reach makes it smaller.
        let ways = [3.7, 3.5, 3.3, 3.1, 3.01, 2.9];
        let sizes = ways.map(|reach| count(&mut app, 3.0, Some(reach)));
        println!("{detail:?}: {free}, then {sizes:?}");
        assert!(
            sizes.is_sorted_by(|a, b| a > b || (*a, *b) == (0, 0)),
            "{sizes:?}"
        );
        assert!(sizes[0] < free && sizes[4] < free / 20 && sizes[5] == 0);

        assert!(count(&mut app, 3.0, None) == free);
        let mut scene = app.world_mut().resource_mut::<Scene>();
        scene.remove_many(page);
        assert_eq!(scene.instance_count(), empty);
        assert_eq!(drawn(&take(&mut app)), 0);
    }
}

/// The largest change from one picture to the next beyond that of all triangles, in 1/100 of 255
/// for each pixel of the plant, while the camera goes away in small steps.
#[test]
fn leaves_do_not_jump_while_the_camera_goes_away() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut apps = [Detail::Regolith, Detail::Full].map(|detail| {
        let (mut app, mesh) = app(&gpu, detail);
        let mut scene = app.world_mut().resource_mut::<Scene>();
        let _ = scene.add_many(Sector::ORIGIN, &[(mesh, Affine3A::IDENTITY)]);
        app
    });
    let mut before: Option<[Picture; 2]> = None;
    let mut most = [0; 2];
    for step in 0..120_u8 {
        let far = 1.5 * 1.004_f32.powi(i32::from(step));
        let place = Transform::at(Vec3::new(0.2, 0.5, 1.0) * far).looking_at(Vec3::Y * 0.1);
        let now = apps.each_mut().map(|app| {
            look_from(app, place);
            if step == 0 {
                take(app)
            } else {
                Picture::take(app, SIZE)
            }
        });
        if let Some(before) = &before {
            for ((now, before), most) in now.iter().zip(before).zip(&mut most) {
                let change = now.pixels.iter().zip(&before.pixels);
                let change: u32 = change.map(|(a, b)| u32::from(a[1].abs_diff(b[1]))).sum();
                *most = (*most).max(change * 100 / drawn(now).max(1));
            }
        }
        before = Some(now);
    }
    println!(
        "the largest change: {} regolith, {} with all triangles",
        most[0], most[1]
    );
    assert!(most[0] < most[1] * 13 / 10, "{most:?}");
}

#[test]
fn a_model_that_was_made_ready_in_another_thread_looks_the_same() {
    let Some(gpu) = Gpu::for_test() else { return };
    for detail in [Detail::Regolith, Detail::Made] {
        let (mut app, mesh) = app(&gpu, detail);
        let made =
            std::thread::spawn(move || Model::read(FERN).unwrap().with_detail(detail).ready());
        let model = made.join().unwrap();
        let mut scene = app.world_mut().resource_mut::<Scene>();
        let before = std::time::Instant::now();
        let other = scene.add_model(model).unwrap();
        println!(
            "{detail:?}: {:.2} ms are left",
            before.elapsed().as_secs_f64() * 1e3
        );
        let [a, b] = [mesh, other].map(|mesh| {
            let mut scene = app.world_mut().resource_mut::<Scene>();
            let page = scene.add_many(Sector::ORIGIN, &[(mesh, Affine3A::IDENTITY)]);
            look_from(&mut app, Transform::at(Vec3::Z * 3.0));
            let picture = take(&mut app);
            app.world_mut().resource_mut::<Scene>().remove_many(page);
            picture.pixels
        });
        assert!(a == b && a.iter().any(|p| p[3] > 0), "{detail:?}");
    }
}

/// The mean of the columns in which something is drawn.
fn middle(picture: &Picture) -> f32 {
    let columns = picture.pixels.iter().zip(0..).filter(|(p, _)| p[3] > 0);
    let columns = columns.map(|(_, i): (_, u32)| (i % picture.size[0]) as f32);
    let (sum, count) = columns.fold((0.0, 0.0), |(sum, count), x| (sum + x, count + 1.0));
    sum / f32::max(count, 1.0)
}

/// Close by there are cells and pieces, and far away the whole plant is one.
#[test]
fn wind_bends_loose_leaves_as_far_as_all_triangles() {
    let Some(gpu) = Gpu::for_test() else { return };
    // How far the middle goes to the side, in pixels, at each distance.
    let ways = [Detail::Regolith, Detail::Full].map(|detail| {
        let (mut app, mesh) = app(&gpu, detail);
        let mut scene = app.world_mut().resource_mut::<Scene>();
        let _ = scene.add_many(Sector::ORIGIN, &[(mesh, Affine3A::IDENTITY)]);
        let [still, wind] = [0.0, 1.0].map(|much| {
            let kind = scene.add_kind(Kind {
                name: "wind".into(),
                wgsl: format!(
                    "fn surface(at: Pixel) -> Surface {{
                        var out: Surface;
                        out.light = vec3f(1.0);
                        out.normal = at.normal;
                        out.roughness = 1.0;
                        return out;
                    }}
                    fn moved(at: Pixel) -> vec3f {{ return vec3f(at.own.y * {much:?}, 0.0, 0.0); }}"
                )
                .into(),
                both_sides: true,
                reach: 2.0,
                ..Kind::default()
            });
            kind.expect("room for a kind")
        });
        [1.5, 4.0, 10.0].map(|far| {
            look_from(&mut app, Transform::at(Vec3::Z * far));
            let [a, b] = [still, wind].map(|kind| {
                let mut scene = app.world_mut().resource_mut::<Scene>();
                for id in scene.materials(mesh) {
                    let material = Material {
                        kind,
                        ..Material::default()
                    };
                    scene.set_material(id, material);
                }
                middle(&take(&mut app))
            });
            b - a
        })
    });
    println!("pixels to the side: {ways:?}");
    for (ours, all) in ways[0].into_iter().zip(ways[1]) {
        assert!(all > 2.0, "there is no wind: {ways:?}");
        assert!((ours - all).abs() < all * 0.15 + 0.5, "{ways:?}");
    }
}

/// More than 32 bits can count.
#[test]
fn triangles_of_very_many_plants_are_counted() {
    let Some(gpu) = Gpu::for_test() else { return };
    let (mut app, mesh) = app(&gpu, Detail::Regolith);
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let one = [(mesh, Affine3A::IDENTITY)];
    let page = scene.add_many(Sector::ORIGIN, &one);
    look_from(&mut app, Transform::at(Vec3::Z * 500.0));
    let whole = |app: &mut App| {
        // The numbers come some frames later.
        for _ in 0..3 {
            take(app);
        }
        app.world().resource::<RegolithStats>().whole
    };
    let each = whole(&mut app);
    assert!(each > 2000, "{each}");
    let mut scene = app.world_mut().resource_mut::<Scene>();
    scene.remove_many(page);
    let count = u32::MAX as usize / each as usize + 1000;
    let _ = scene.add_many(Sector::ORIGIN, &vec![one[0]; count]);
    assert_eq!(whole(&mut app), each * count as u64);
}

/// How different two pictures are, in 1/100 of 255 for each pixel of the second.
fn difference(a: &Picture, b: &Picture) -> u32 {
    let change = a.pixels.iter().zip(&b.pixels);
    let change: u32 = change.map(|(a, b)| u32::from(a[1].abs_diff(b[1]))).sum();
    change * 100 / drawn(b).max(1)
}

/// Without waiting: the coarsest is there at once, and then it gets finer in small steps.
#[test]
fn what_is_loaded_later_does_not_jump() {
    let Some(gpu) = Gpu::for_test() else { return };
    let (mut app, mesh) = app(&gpu, Detail::Regolith);
    let place = Transform::at(Vec3::new(0.2, 0.5, 1.0) * 1.5).looking_at(Vec3::Y * 0.1);
    look_from(&mut app, place);
    // Shaders are not what this is about.
    take(&mut app);
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let _ = scene.add_many(Sector::ORIGIN, &[(mesh, Affine3A::IDENTITY)]);
    app.world_mut().remove_resource::<WaitsForKinds>();
    let first = Picture::take(&mut app, SIZE);
    assert!(drawn(&first) > 0, "nothing is there in the first picture");
    let stats = |app: &App| *app.world().resource::<RegolithStats>();
    let had = stats(&app).mesh_bytes;
    let (mut before, mut most, mut frames) = (first.clone(), 0, 0);
    loop {
        std::thread::sleep(std::time::Duration::from_millis(8));
        let now = Picture::take(&mut app, SIZE);
        most = most.max(difference(&now, &before));
        before = now;
        frames += 1;
        let stats = stats(&app);
        if stats.is_settled && stats.missing == 0 {
            break;
        }
        assert!(frames < 1000, "{stats:?}");
    }
    app.insert_resource(WaitsForKinds);
    let fine = take(&mut app);
    let all = difference(&first, &fine);
    println!("{frames} frames; at most {most} in one, {all} in all; {had} bytes at first");
    assert!(stats(&app).mesh_bytes > had);
    assert_eq!(difference(&before, &fine), 0);
    // One step of a camera that goes away changes as much, see the test above.
    assert!(most < 700 && most * 2 < all, "{most} of {all}");
}

#[test]
fn no_more_memory_is_used_than_allowed() {
    let Some(gpu) = Gpu::for_test() else { return };
    let (mut app, mesh) = app(&gpu, Detail::Regolith);
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let _ = scene.add_many(Sector::ORIGIN, &[(mesh, Affine3A::IDENTITY)]);
    look_from(&mut app, Transform::at(Vec3::new(0.0, 0.3, 1.2)));
    let free = take(&mut app);
    let stats = |app: &App| *app.world().resource::<RegolithStats>();
    let needed = stats(&app).mesh_bytes;
    assert!(stats(&app).coarser == 1.0 && stats(&app).missing == 0);
    let mut before = needed;
    for part in [2, 3] {
        let budget = needed / part;
        let mut scene = app.world_mut().resource_mut::<Scene>();
        scene.set_regolith_budget(budget);
        // It is asked for again, and what is too much has to make room first.
        for i in 0..20 {
            let far = if i % 2 == 0 { 1.2 } else { 1.25 };
            look_from(&mut app, Transform::at(Vec3::new(0.0, 0.3, far)));
            Picture::take(&mut app, SIZE);
        }
        look_from(&mut app, Transform::at(Vec3::new(0.0, 0.3, 1.2)));
        let picture = take(&mut app);
        let stats = stats(&app);
        println!(
            "{budget} of {needed} bytes: {stats:?}, {} pixels of {}",
            drawn(&picture),
            drawn(&free)
        );
        assert!(stats.coarser > 1.0);
        assert!(stats.mesh_bytes < before);
        before = stats.mesh_bytes;
        // It is still all there, only coarser.
        let part = drawn(&picture) * 100 / drawn(&free);
        assert!((80..125).contains(&part), "{part}%");
    }
    let mut scene = app.world_mut().resource_mut::<Scene>();
    scene.set_regolith_budget(256 << 20);
    for _ in 0..3 {
        take(&mut app);
    }
    assert_eq!(difference(&take(&mut app), &free), 0);
}
