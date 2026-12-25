//! Regolith meshes on the GPU, compared with all of their triangles.

use ae_app::App;
use ae_ecs::prelude::*;
use ae_ecs::system::RunSystemOnce;
use ae_render::{
    Camera, Detail, Gpu, MeshInstance, Model, Picker, Picture, RegolithStats, Scene, SceneGem,
    Shows, WaitsForKinds,
};
use ae_world::Transform;
use ae_world::glam::{Quat, Vec3};

const SIZE: [u32; 2] = [640, 360];

/// Writes a rock as a `.glb`: a ball with bumps, of `side * side * 2` triangles.
fn rock(directory: &tempfile::TempDir, side: u32) -> std::path::PathBuf {
    let (mut places, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::<u32>::new());
    let at = |u: f32, v: f32| {
        let (round, up) = (u * std::f32::consts::TAU, v * std::f32::consts::PI);
        let way = Vec3::new(up.sin() * round.cos(), up.cos(), up.sin() * round.sin());
        let bumps = (way * 9.0).map(f32::sin).element_product() * 0.08
            + (way * 31.0).map(f32::cos).element_sum() * 0.01;
        way * (1.0 + bumps)
    };
    for i in 0..=side {
        for k in 0..=side {
            let [u, v] = [k % side, i].map(|n| n as f32 / side as f32);
            let place = at(u, v);
            let (a, b) = (at(u + 1e-3, v) - place, at(u, (v + 1e-3).min(1.0)) - place);
            places.push(place);
            normals.push(a.cross(b).normalize_or(place.normalize()));
            if i < side && k < side {
                let first = i * (side + 1) + k;
                let below = first + side + 1;
                indices.extend([first, first + 1, below, first + 1, below + 1, below]);
            }
        }
    }
    let mut data = Vec::new();
    for v in places.iter().chain(&normals) {
        data.extend(v.to_array().iter().flat_map(|v| v.to_le_bytes()));
    }
    data.extend(indices.iter().flat_map(|i| i.to_le_bytes()));
    let (count, bytes) = (places.len(), places.len() * 12);
    let mut json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],
        "nodes":[{{"mesh":0}}],"materials":[{{"pbrMetallicRoughness":{{"metallicFactor":0}}}}],
        "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1}},"indices":2,"material":0}}]}}],
        "accessors":[
          {{"bufferView":0,"componentType":5126,"count":{count},"type":"VEC3","min":[-2,-2,-2],"max":[2,2,2]}},
          {{"bufferView":1,"componentType":5126,"count":{count},"type":"VEC3"}},
          {{"bufferView":2,"componentType":5125,"count":{},"type":"SCALAR"}}],
        "bufferViews":[
          {{"buffer":0,"byteOffset":0,"byteLength":{bytes}}},
          {{"buffer":0,"byteOffset":{bytes},"byteLength":{bytes}}},
          {{"buffer":0,"byteOffset":{},"byteLength":{}}}],
        "buffers":[{{"byteLength":{}}}]}}"#,
        indices.len(),
        bytes * 2,
        indices.len() * 4,
        data.len()
    );
    while json.len() % 4 != 0 {
        json.push(' ');
    }
    let mut glb = b"glTF".to_vec();
    let total = 12 + 8 + json.len() + 8 + data.len();
    for number in [2, total as u32, json.len() as u32] {
        glb.extend(number.to_le_bytes());
    }
    glb.extend(b"JSON");
    glb.extend(json.as_bytes());
    glb.extend((data.len() as u32).to_le_bytes());
    glb.extend(b"BIN\0");
    glb.extend(data);
    let path = directory.path().join("rock.glb");
    std::fs::write(&path, glb).unwrap();
    path
}

/// Rocks of several sizes, turned and squeezed.
fn app(gpu: &Gpu, model: &Model, detail: Detail) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem).insert_resource(WaitsForKinds);
    Picture::set_up(&mut app, gpu);
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let mesh = scene.add_model(model.clone().with_detail(detail)).unwrap();
    for (i, scale) in (0_u8..).zip([
        Vec3::ONE,
        Vec3::splat(3.0),
        Vec3::new(2.0, 0.5, 1.0),
        Vec3::splat(0.2),
        Vec3::splat(20.0),
    ]) {
        let place = Transform {
            translation: Vec3::new(f32::from(i) * 4.0 - 8.0, 0.0, -30.0 * f32::from(i % 2)),
            rotation: Quat::from_rotation_y(f32::from(i)),
            scale,
        };
        app.world_mut().spawn((MeshInstance(mesh), place));
    }
    app.world_mut()
        .spawn((Camera::default(), Transform::IDENTITY));
    app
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

/// How many pixels of `b` are missing in `a`, how many there are, and how far off the light is in
/// the mean, of 255. In blocks, because tiny triangles make single pixels jump in both.
fn compare(a: &Picture, b: &Picture) -> [u32; 3] {
    let (mut holes, mut drawn, mut other) = (0, 0, 0);
    for y in (0..SIZE[1]).step_by(4) {
        for x in (0..SIZE[0]).step_by(4) {
            let mut sums = [0_u32; 2];
            for (dx, dy) in (0..4).flat_map(|dx| (0..4).map(move |dy| (dx, dy))) {
                let pixels = [a, b].map(|p| p.at(x + dx, y + dy));
                drawn += u32::from(pixels[1][3] > 0);
                holes += u32::from(pixels[1][3] > 0 && pixels[0][3] == 0);
                for (sum, pixel) in sums.iter_mut().zip(pixels) {
                    *sum += u32::from(pixel[1]);
                }
            }
            other += sums[0].abs_diff(sums[1]);
        }
    }
    [holes, drawn, other / drawn.max(1)]
}

#[test]
fn it_looks_like_all_triangles_from_anywhere() {
    let Some(gpu) = Gpu::for_test() else { return };
    let directory = tempfile::tempdir().unwrap();
    let model = Model::read(rock(&directory, 150)).unwrap();
    let mut regolith = app(&gpu, &model, Detail::Regolith);
    // The large rock hides others from some places, and triangles are counted here.
    let mut scene = regolith.world_mut().resource_mut::<Scene>();
    scene.draw_hidden(true);
    let mut full = app(&gpu, &model, Detail::Full);
    let mut before = u32::MAX;
    let mut worst = Vec::new();
    for (from, to) in [
        (Vec3::new(0.0, 1.0, 5.0), Vec3::ZERO),
        (Vec3::new(3.0, 6.0, 25.0), Vec3::ZERO),
        (Vec3::new(-40.0, 30.0, 90.0), Vec3::ZERO),
        (Vec3::new(100.0, 80.0, 400.0), Vec3::ZERO),
    ] {
        let place = Transform::at(from).looking_at(to);
        look_from(&mut regolith, place);
        look_from(&mut full, place);
        let (a, b) = (take(&mut regolith), take(&mut full));
        if let Ok(folder) = std::env::var("AE_TEST_PICTURES") {
            a.save(format!("{folder}/{}-regolith.png", from.z)).unwrap();
            b.save(format!("{folder}/{}-full.png", from.z)).unwrap();
        }
        // Tiny triangles flicker without any help: this is how much all of them do, if the
        // camera goes to the side by a third of a pixel.
        let pixel = from.length() * 2.0 * (0.5 * Camera::default().fov_y).tan() / 360.0;
        look_from(
            &mut full,
            Transform {
                translation: from + place.rotation * Vec3::X * pixel / 3.0,
                ..place
            },
        );
        let [_, _, noise] = compare(&take(&mut full), &b);
        let [holes, drawn, other] = compare(&a, &b);
        let stats = *regolith.world().resource::<RegolithStats>();
        println!(
            "{from}: {drawn} pixels, {holes} missing, {other} off, {noise} by itself; {stats:?}"
        );
        assert!(drawn > 40);
        worst.push((holes * 100 / (drawn + 100), other, noise));
        assert!(stats.triangles > 0 && stats.triangles <= before);
        before = stats.triangles;
    }
    // Outlines can be off by a part of a pixel, and the light by 2% more than by itself.
    assert!(
        worst.iter().all(|w| w.0 <= 1 && w.1 <= 5 + w.2),
        "{worst:?}"
    );
    assert!(before < 5000, "{before}");
}

#[test]
fn a_ray_meets_what_is_drawn() {
    let Some(gpu) = Gpu::for_test() else { return };
    let directory = tempfile::tempdir().unwrap();
    let model = Model::read(rock(&directory, 60)).unwrap();
    let place = Transform::at(Vec3::new(0.0, 1.0, 5.0)).looking_at(Vec3::ZERO);
    let mut hits = Vec::new();
    for detail in [Detail::Regolith, Detail::Full] {
        let mut app = app(&gpu, &model, detail);
        look_from(&mut app, place);
        take(&mut app);
        let cast = |picker: Picker| {
            let rays = (0..200_u32).map(|i| [(i * 37 % 640) as f32, (i * 91 % 360) as f32]);
            let hits = rays.map(|pixel| {
                let (from, way) = picker.ray(SIZE, pixel).unwrap();
                picker.cast(from, way, 1e4).map(|hit| hit.distance)
            });
            hits.collect::<Vec<_>>()
        };
        hits.push(app.world_mut().run_system_once(cast).unwrap());
    }
    assert_eq!(hits[0], hits[1]);
    assert!(hits[0].iter().flatten().count() > 20);
}

#[test]
fn views_show_how_it_is_drawn() {
    let Some(gpu) = Gpu::for_test() else { return };
    let directory = tempfile::tempdir().unwrap();
    let model = Model::read(rock(&directory, 100)).unwrap();
    let mut app = app(&gpu, &model, Detail::Regolith);
    look_from(
        &mut app,
        Transform::at(Vec3::new(0.0, 1.0, 5.0)).looking_at(Vec3::ZERO),
    );
    let mut counts = Vec::new();
    for shows in [
        Shows::Light,
        Shows::Triangles,
        Shows::Cells,
        Shows::Detail,
        Shows::Moving,
    ] {
        app.insert_resource(shows);
        let picture = take(&mut app);
        if let Ok(folder) = std::env::var("AE_TEST_PICTURES") {
            picture.save(format!("{folder}/{shows:?}.png")).unwrap();
        }
        let colors = picture.pixels.iter().map(|p| p.map(|v| v / 16));
        counts.push(colors.collect::<std::collections::HashSet<_>>().len());
    }
    // Many triangles, fewer cells, and all of it in the same shape.
    assert!(counts[1] > counts[2] && counts[2] > 20, "{counts:?}");
}

#[test]
fn nothing_is_missing_in_the_first_picture_of_very_many() {
    let Some(gpu) = Gpu::for_test() else { return };
    let directory = tempfile::tempdir().unwrap();
    let model = Model::read(rock(&directory, 150)).unwrap();
    let pictures = [Detail::Regolith, Detail::Full].map(|detail| {
        let mut app = App::new();
        app.add_gem(SceneGem);
        Picture::set_up(&mut app, &gpu);
        let mut scene = app.world_mut().resource_mut::<Scene>();
        let mesh = scene.add_model(model.clone().with_detail(detail)).unwrap();
        for i in 0..900_u16 {
            // A wall of them, close to each other, with far more triangles than there is room for.
            let place = Vec3::new(f32::from(i % 30) - 14.5, f32::from(i / 30) - 14.5, 0.0);
            let place = Transform::at(place * 1.6);
            app.world_mut().spawn((MeshInstance(mesh), place));
        }
        let eye = Transform::at(Vec3::Z * 45.0);
        app.world_mut().spawn((Camera::default(), eye));
        // All pixels count, so it is large.
        Picture::take(&mut app, [2000, 2000])
    });
    let there = pictures.each_ref().map(|picture| {
        let drawn = picture.pixels.iter().filter(|p| p[3] > 0);
        drawn.count()
    });
    assert!(there[0] * 100 >= there[1] * 97, "{there:?}");
}

#[test]
fn it_becomes_as_fine_as_there_is_room_for_and_then_rests() {
    let Some(gpu) = Gpu::for_test() else { return };
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("rock.mesh");
    let model = Model::read(rock(&directory, 150)).unwrap();
    let mut app = app(&gpu, &model.kept_in(&file), Detail::Regolith);
    assert!(file.is_file());
    look_from(
        &mut app,
        Transform::at(Vec3::new(0.0, 1.0, 5.0)).looking_at(Vec3::ZERO),
    );
    let mut frames = 0;
    while !app.world().resource::<RegolithStats>().is_settled {
        Picture::take(&mut app, SIZE);
        frames += 1;
        assert!(frames < 40);
    }
    let stats = *app.world().resource::<RegolithStats>();
    assert_eq!(stats.pixels, 0.5);
    look_from(
        &mut app,
        Transform::at(Vec3::new(0.0, 1.0, 8.0)).looking_at(Vec3::ZERO),
    );
    for _ in 0..4 {
        Picture::take(&mut app, SIZE);
    }
    assert!(!app.world().resource::<RegolithStats>().is_settled);
}

/// How much the difference to all triangles changes from one picture to the next at most, in
/// hundredths of 255 for each pixel of the model, while the camera slowly goes away. The steps
/// are so small that the model itself stays within the same pixels.
fn largest_jump(gpu: &Gpu, model: &Model, detail: Detail) -> u32 {
    let mut apps = [detail, Detail::Full].map(|detail| {
        let mut app = App::new();
        app.add_gem(SceneGem);
        Picture::set_up(&mut app, gpu);
        let mut scene = app.world_mut().resource_mut::<Scene>();
        let mesh = scene.add_model(model.clone().with_detail(detail)).unwrap();
        app.world_mut()
            .spawn((MeshInstance(mesh), Transform::IDENTITY));
        app.world_mut()
            .spawn((Camera::default(), Transform::IDENTITY));
        app
    });
    let (mut before, mut most) = (Vec::new(), 0);
    for step in 0..130_u8 {
        let far = 5.5 * 1.0015_f32.powi(i32::from(step));
        let place = Transform::at(Vec3::new(0.3, 0.4, 1.0) * far).looking_at(Vec3::ZERO);
        let [a, b] = apps.each_mut().map(|app| {
            look_from(app, place);
            Picture::take(app, SIZE)
        });
        let drawn = b.pixels.iter().filter(|p| p[3] > 0).count() as u32;
        let off = a.pixels.iter().zip(&b.pixels);
        let off: Vec<_> = off
            .map(|(a, b)| i32::from(a[1]) - i32::from(b[1]))
            .collect();
        let change = before.iter().zip(&off);
        let change: u32 = change.map(|(a, b): (&i32, &i32)| a.abs_diff(*b)).sum();
        most = most.max(change * 100 / drawn);
        before = off;
    }
    most
}

#[test]
fn nothing_jumps_while_the_camera_goes_away() {
    let Some(gpu) = Gpu::for_test() else { return };
    let directory = tempfile::tempdir().unwrap();
    let model = Model::read(rock(&directory, 150)).unwrap();
    let ways = [Detail::Regolith, Detail::Made];
    let [regolith, levels] = ways.map(|detail| largest_jump(&gpu, &model, detail));
    println!("the largest jump: {regolith} regolith, {levels} with levels");
    // Levels jump at one moment; this never does.
    assert!(regolith * 2 < levels, "{regolith} and {levels}");
}
