//! What plants with very many triangles look like and cost as Regolith meshes.
//!
//! ```sh
//! AE_BENCH_MODEL=tree.gltf cargo bench -p ae-render --bench plants
//! ```
//!
//! First one plant from further and further away, compared with all of its triangles: how much of
//! the picture it covers and how bright it is, in a picture with 16 times as many pixels. Then
//! forests at 2560 x 1440: milliseconds on the GPU, the middle of 60 frames,
//! with everything drawn and with what is hidden left out.
//! After that a walk through forests with and without shadows.
//! `AE_BENCH_ONLY` is `walk`, `fly`, `one`, `forests` or `shadows` for a single part, and
//! `AE_BENCH_BUDGET` is the memory for Regolith meshes in MB.
//! `AE_BENCH_SIDES=10,32` takes only forests with so many trees along a side.
//! `AE_BENCH_PICTURES=folder` saves pictures. Without a model it takes the fern of the example.

use std::time::Instant;

use ae_app::{App, Render};
use ae_ecs::prelude::*;
use ae_render::{
    Camera, Detail, Gpu, Material, Mesh, MeshInstance, Model, OPAQUE_PASS, Picture, REGOLITH_PASS,
    REST_PASS, RegolithStats, RenderGraph, SHADOW_PASS, Scene, SceneGem, Screen, Sun, SunShadow,
    WaitsForKinds, wgpu,
};
use ae_world::glam::{Quat, Vec3};
use ae_world::{Sector, Transform};

const SIZE: [u32; 2] = [2560, 1440];

fn middle(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times.get(times.len() / 2).copied().unwrap_or(0.0)
}

/// The model is moved in, as one of millions of triangles should not be in memory twice.
fn app(gpu: &Gpu, model: Model, detail: Detail) -> (App, MeshInstance, Vec3, f32) {
    let mut app = App::new();
    app.add_gem(SceneGem);
    app.insert_resource(WaitsForKinds);
    Picture::set_up(&mut app, gpu);
    let mut scene = app.world_mut().resource_mut::<Scene>();
    if let Ok(megabytes) = std::env::var("AE_BENCH_BUDGET") {
        scene.set_regolith_budget(megabytes.parse::<u64>().expect("a number") << 20);
    }
    let before = Instant::now();
    let mesh = scene.add_model(model.with_detail(detail));
    let mesh = mesh.expect("it can be drawn");
    println!(
        "{detail:?} is ready after {:.1} s",
        before.elapsed().as_secs_f64()
    );
    let (center, radius) = scene.bounds(mesh);
    (app, MeshInstance(mesh), center, radius)
}

fn look_from(app: &mut App, place: Transform) {
    let world = app.world_mut();
    let mut cameras = world.query_filtered::<&mut Transform, With<Camera>>();
    *cameras.single_mut(world).expect("a camera") = place;
}

/// How many pixels are drawn, and how bright these are in the mean, of 255.
fn covers(picture: &Picture) -> (f64, f64) {
    let drawn = picture.pixels.iter().filter(|p| p[3] > 0);
    let (count, sum) = drawn.fold((0.0, 0.0), |(count, sum), p| {
        (count + 1.0, sum + f64::from(p[1]))
    });
    (count, sum / f64::max(count, 1.0))
}

const FAR: [f32; 10] = [1.2, 2.0, 3.0, 4.0, 6.0, 10.0, 20.0, 40.0, 80.0, 160.0];

fn alone(gpu: &Gpu, model: Model, detail: Detail) -> (App, f32) {
    let (mut app, mesh, center, radius) = app(gpu, model, detail);
    let world = app.world_mut();
    world.spawn((mesh, Transform::at(-center)));
    world.spawn((Camera::default(), Transform::IDENTITY));
    (app, radius)
}

fn go(app: &mut App, far: f32, radius: f32) {
    let eye = Vec3::new(0.3, 0.15, 1.0).normalize() * far * radius;
    look_from(app, Transform::at(eye).looking_at(Vec3::ZERO));
}

/// One scene after the other, so that only one of them is in memory.
fn one(gpu: &Gpu, read: &dyn Fn() -> Model, pictures: Option<&str>) {
    let small = SIZE.map(|side| side / 2);
    let (mut app, radius) = alone(gpu, read(), Detail::Regolith);
    let all_ours = FAR.map(|far| {
        go(&mut app, far, radius);
        for _ in 0..8 {
            Picture::take(&mut app, small);
        }
        let picture = Picture::take(&mut app, small);
        (picture, *app.world().resource::<RegolithStats>())
    });
    drop(app);
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU is done");

    let (mut app, _) = alone(gpu, read(), Detail::Full);
    println!("  radii   metres    pixels   covers  bright   sees   triangles   off by");
    for (far, (ours, stats)) in FAR.into_iter().zip(all_ours) {
        go(&mut app, far, radius);
        let fine = Picture::take(&mut app, small.map(|side| side * 4));
        let same = Picture::take(&mut app, small);
        let [(a, light), (b, wanted)] = [&ours, &fine].map(covers);
        println!(
            "  {far:>5} {:>8.1} {a:>9} {:>7.2} {:>7.2} {:>6.2} {:>11} {:>8.2}",
            far * radius,
            a * 16.0 / b,
            light / wanted,
            covers(&same).0 * 16.0 / b,
            stats.triangles,
            stats.pixels,
        );
        println!(
            "        {} MB of meshes, {} MB missing, {:.1} times coarser",
            stats.mesh_bytes >> 20,
            stats.missing >> 20,
            stats.coarser
        );
        if let Some(folder) = pictures {
            for (name, picture) in [
                ("regolith", &ours),
                ("full", &same),
                ("fine", &smaller(&fine)),
            ] {
                let name = format!("{folder}/one-{far}-{name}.png");
                picture.save(name).expect("a file");
            }
        }
    }
}

/// The camera goes away from one plant in steps of 1%. How much each pixel of it changes from one
/// picture to the next, of 255: in the middle, and at most.
fn walk(gpu: &Gpu, read: &dyn Fn() -> Model) {
    for detail in [Detail::Regolith, Detail::Full] {
        let (mut app, radius) = alone(gpu, read(), detail);
        let size = SIZE.map(|side| side / 2);
        let mut before: Option<Picture> = None;
        let mut changes = Vec::new();
        for step in 0..160_u8 {
            go(&mut app, 2.5 * 1.01_f32.powi(step.into()), radius);
            for _ in 0..if step == 0 { 8 } else { 0 } {
                Picture::take(&mut app, size);
            }
            let now = Picture::take(&mut app, size);
            if let Some(before) = &before {
                let change = now.pixels.iter().zip(&before.pixels);
                let change: f64 = change.map(|(a, b)| f64::from(a[1].abs_diff(b[1]))).sum();
                changes.push(change / covers(&now).0);
            }
            before = Some(now);
        }
        let most = changes.iter().copied().fold(0.0, f64::max);
        println!(
            "{detail:?}: {:.1} change in the middle, {most:.1} at most",
            middle(&mut changes)
        );
        drop(app);
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the GPU is done");
    }
}

/// The camera flies to one plant from 12 radii to 1.2 in two seconds, at 60 pictures a second, and
/// nothing waits for what has to be loaded. How much is missing on the way, and how much each pixel
/// changes from one picture to the next.
fn fly(gpu: &Gpu, read: &dyn Fn() -> Model, pictures: Option<&str>) {
    let size = SIZE.map(|side| side / 2);
    let (mut app, radius) = alone(gpu, read(), Detail::Regolith);
    go(&mut app, 12.0, radius);
    for _ in 0..8 {
        Picture::take(&mut app, size);
    }
    app.world_mut().remove_resource::<WaitsForKinds>();
    let begin = Instant::now();
    let mut before: Option<Picture> = None;
    let mut saved = 0;
    println!("  frame   radii   MB there   missing   coarser   change");
    for frame in 0..600_u16 {
        let part = f32::from(frame.min(120)) / 120.0;
        go(&mut app, 12.0 * 0.1_f32.powf(part), radius);
        let now = Picture::take(&mut app, size);
        let stats = *app.world().resource::<RegolithStats>();
        let change = before.as_ref().map_or(0.0, |before| {
            let change = now.pixels.iter().zip(&before.pixels);
            let change: f64 = change.map(|(a, b)| f64::from(a[1].abs_diff(b[1]))).sum();
            change / covers(&now).0
        });
        if frame % 15 == 0 || stats.is_settled && frame > 120 {
            println!(
                "  {frame:>5} {:>7.1} {:>10} {:>9} {:>9.1} {change:>8.1}",
                12.0 * 0.1_f32.powf(part),
                stats.mesh_bytes >> 20,
                stats.missing >> 20,
                stats.coarser
            );
        }
        if let Some(folder) = pictures.filter(|_| frame >= 60 && frame % 15 == 0 && saved < 8) {
            let name = format!("{folder}/fly-{saved}.png");
            now.save(name).expect("a file");
            saved += 1;
        }
        before = Some(now);
        if stats.is_settled && frame > 120 {
            println!(
                "  all is there {:.2} s after the start",
                begin.elapsed().as_secs_f64()
            );
            break;
        }
        let next = f64::from(frame + 1) / 60.0;
        let left = next - begin.elapsed().as_secs_f64();
        std::thread::sleep(std::time::Duration::from_secs_f64(left.max(0.0)));
    }
}

/// With a quarter of the pixels to each side, each the mean of 16, as light and not as numbers.
fn smaller(picture: &Picture) -> Picture {
    let size = picture.size.map(|side| side / 4);
    let light = |v: u8| (f32::from(v) / 255.0).powf(2.2);
    let pixels = (0..size[1]).flat_map(|y| (0..size[0]).map(move |x| (x, y)));
    let pixels = pixels.map(|(x, y)| {
        let mut sum = [0.0; 4];
        for (dx, dy) in (0..4).flat_map(|dx| (0..4).map(move |dy| (dx, dy))) {
            let pixel = picture.at(x * 4 + dx, y * 4 + dy);
            for (sum, value) in sum.iter_mut().zip(pixel) {
                *sum += light(value) / 16.0;
            }
        }
        sum.map(|v| (v.powf(1.0 / 2.2) * 255.0).round() as u8)
    });
    Picture {
        size,
        pixels: pixels.collect(),
    }
}

fn forests(gpu: &Gpu, read: &dyn Fn() -> Model, pictures: Option<&str>) {
    let view = screen(gpu);
    println!("  plants  from       drawn   find    draw    rest     cpu");
    for side in sides() {
        let (mut app, mesh, _, radius) = app(gpu, read(), Detail::Regolith);
        let mut scene = app.world_mut().resource_mut::<Scene>();
        let ground = scene.add_material(Material {
            base_color: [0.12, 0.10, 0.06, 1.0],
            ..Material::default()
        });
        let wide = f32::from(side) * radius * 2.0 + 1000.0;
        let ground = scene.add_mesh(&Mesh::cuboid(Vec3::new(wide, 1.0, wide), ground));
        let ground = MeshInstance(ground.expect("a box"));
        let white = scene.add_material(Material::default());
        let house_mesh = scene.add_mesh(&Mesh::cuboid(Vec3::ONE, white));
        let house_mesh = house_mesh.expect("a box");
        let world = app.world_mut();
        // Plants have their foot at the origin.
        let foot = 0.0;
        world.spawn((ground, Transform::at(Vec3::Y * (foot - 0.5))));
        let mut all = Vec::new();
        for i in 0..u32::from(side) * u32::from(side) {
            let [x, z] = [i % u32::from(side), i / u32::from(side)].map(|v| v as f32);
            let chance =
                |n: f32| (n * 12.9898 + x * 78.233 + z * 37.719).sin().abs() * 43758.547 % 1.0;
            let half = f32::from(side) * 0.5;
            // Crowns touch.
            let place = Vec3::new(
                x - half + chance(1.0) * 0.4,
                0.0,
                z - half + chance(2.0) * 0.4,
            );
            let transform = Transform {
                translation: place * radius * 1.6,
                rotation: Quat::from_rotation_y(chance(3.0) * 6.3),
                scale: Vec3::splat(0.9 + 0.2 * chance(4.0)),
            };
            all.push((mesh.0, transform.matrix()));
        }
        let mut scene = world.resource_mut::<Scene>();
        let before = Instant::now();
        let first = scene.add_many(Sector::ORIGIN, &all);
        let added = before.elapsed();
        let before = Instant::now();
        scene.remove_many(first);
        let removed = before.elapsed();
        let _forest = scene.add_many(Sector::ORIGIN, &all);
        println!(
            "  {} are added in {:.2} ms and removed in {:.2} ms",
            all.len(),
            added.as_secs_f64() * 1000.0,
            removed.as_secs_f64() * 1000.0
        );
        world.spawn((Camera::default(), Transform::IDENTITY));
        app.world_mut().insert_resource(Screen::of(SIZE));
        let edge = f32::from(side) * radius * 0.8;
        for (name, eye, to) in [
            (
                "the ground",
                Vec3::new(0.0, foot + 0.14 * radius, edge * 0.3),
                Vec3::new(0.0, foot + 0.4 * radius, 0.0),
            ),
            (
                "a hill",
                Vec3::new(0.0, radius * 5.0, edge + 2.0 * radius),
                Vec3::new(0.0, 0.0, edge * 0.2),
            ),
            (
                "houses",
                Vec3::new(0.0, foot + 0.14 * radius, edge * 0.3),
                Vec3::new(0.0, foot + 0.4 * radius, 0.0),
            ),
        ] {
            look_from(&mut app, Transform::at(eye).looking_at(to));
            if name == "houses" {
                // Two of them, with a gap between them.
                for x in [-0.7, 0.8] {
                    let house = Transform {
                        translation: eye + Vec3::new(x, 0.3, -0.8) * radius,
                        scale: Vec3::new(1.2, 1.5, 0.4) * radius,
                        ..Transform::IDENTITY
                    };
                    app.world_mut().spawn((MeshInstance(house_mesh), house));
                }
            }
            if let Some(folder) = pictures {
                for _ in 0..60 {
                    Picture::take(&mut app, SIZE);
                }
                let name = format!("{folder}/forest-{side}-{name}.png");
                Picture::take(&mut app, SIZE).save(name).expect("a file");
            }
            let graph = &mut app.world_mut().resource_mut::<RenderGraph>();
            graph.time_passes(gpu);
            // Turn by turn, as other programs may need the graphics card too.
            let mut both = [(); 2].map(|()| ([const { Vec::new() }; 4], RegolithStats::default()));
            for round in 0..8 {
                let (times, stats) = &mut both[round % 2];
                app.world_mut()
                    .resource_mut::<Scene>()
                    .draw_hidden(round % 2 == 0);
                for frame in 0..60 {
                    let before = Instant::now();
                    app.world_mut().run_schedule(Render);
                    let mut encoder = gpu.device.create_command_encoder(&Default::default());
                    let world = app.world_mut();
                    let passes = world.resource_scope(|world, mut graph: Mut<RenderGraph>| {
                        let recorded = graph.record(world, gpu, &mut encoder, &view, SIZE);
                        recorded.expect("the passes fit together");
                        gpu.queue.submit([encoder.finish()]);
                        times[2].push(before.elapsed().as_secs_f64() * 1000.0);
                        graph.times(gpu)
                    });
                    // The first ones make room.
                    if frame < 45 {
                        continue;
                    }
                    for (name, [from, to]) in passes {
                        match name {
                            REGOLITH_PASS => times[0].push(to - from),
                            OPAQUE_PASS => times[1].push(to - from),
                            REST_PASS => times[3].push(to - from),
                            _ => {}
                        }
                    }
                }
                *stats = *app.world().resource::<RegolithStats>();
            }
            for ((times, stats), how) in both.iter_mut().zip(["all", "seen"]) {
                let [find, draw, cpu, rest] = times.each_mut().map(|t| middle(t));
                println!(
                    "  {:>6}  {name:<10} {how:<4} {find:>6.2}  {draw:>6.2}  {rest:>6.2}  {cpu:>6.2}   {:.0} million in files, {:.2} drawn in {} cells, {} hidden, off by {:.2} pixels, {} MB and {} MB, {:.1} times coarser",
                    u32::from(side) * u32::from(side),
                    stats.whole as f64 / 1e6,
                    f64::from(stats.triangles) / 1e6,
                    stats.cells,
                    stats.hidden,
                    stats.pixels,
                    stats.mesh_bytes >> 20,
                    stats.frame_bytes >> 20,
                    stats.coarser,
                );
            }
        }
    }
}

/// Trees along a side of each forest.
fn sides() -> Vec<u16> {
    let some = std::env::var("AE_BENCH_SIDES");
    some.map_or(vec![10, 32, 100, 316], |some| {
        let all = some.split(',').map(|side| side.parse().expect("a number"));
        all.collect()
    })
}

/// A picture without colours that nobody looks at.
fn screen(gpu: &Gpu) -> wgpu::TextureView {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SIZE[0],
            height: SIZE[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: Picture::FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[Picture::FORMAT.remove_srgb_suffix()],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&Default::default())
}

/// The camera walks through forests at 3 m/s, with 60 pictures a second. Milliseconds on the GPU for
/// the shadows and for the picture, with and without them.
fn shadows(gpu: &Gpu, read: &dyn Fn() -> Model, pictures: Option<&str>) {
    let view = screen(gpu);
    println!("  plants  sun         shadows: mean  middle  most   draw with  without");
    for side in sides() {
        let (mut app, mesh, _, radius) = app(gpu, read(), Detail::Regolith);
        let mut scene = app.world_mut().resource_mut::<Scene>();
        let ground = scene.add_material(Material {
            base_color: [0.35, 0.32, 0.25, 1.0],
            ..Material::default()
        });
        let wide = f32::from(side) * radius * 2.0 + 1000.0;
        let ground = scene.add_mesh(&Mesh::cuboid(Vec3::new(wide, 1.0, wide), ground));
        let ground = MeshInstance(ground.expect("a box"));
        let mut all = Vec::new();
        for i in 0..u32::from(side) * u32::from(side) {
            let [x, z] = [i % u32::from(side), i / u32::from(side)].map(|v| v as f32);
            let chance =
                |n: f32| (n * 12.9898 + x * 78.233 + z * 37.719).sin().abs() * 43758.547 % 1.0;
            let half = f32::from(side) * 0.5;
            let place = Vec3::new(
                x - half + chance(1.0) * 0.4,
                0.0,
                z - half + chance(2.0) * 0.4,
            );
            let transform = Transform {
                translation: place * radius * 2.6,
                rotation: Quat::from_rotation_y(chance(3.0) * 6.3),
                scale: Vec3::splat(0.9 + 0.2 * chance(4.0)),
            };
            all.push((mesh.0, transform.matrix()));
        }
        let _forest = scene.add_many(Sector::ORIGIN, &all);
        let world = app.world_mut();
        let ground = world.spawn((ground, Transform::at(Vec3::NEG_Y * 0.5))).id();
        world.spawn((Camera::default(), Transform::IDENTITY));
        world.insert_resource(Screen::of(SIZE));
        let step = radius.min(8.0) / 8.0 * 0.05;
        let eye = |frame: u32| {
            let eye = Vec3::new(0.3 * radius, 0.3 * radius, radius - frame as f32 * step);
            Transform::at(eye).looking_at(eye + Vec3::new(0.1, -0.12, -1.0))
        };
        let (high, low) = (Vec3::new(0.4, 1.0, 0.3), Vec3::new(0.8, 0.25, -0.5));
        // In a game something moves nearly always, and all levels are drawn again and again.
        for (name, sun, moves) in [
            ("high", high, true),
            ("low", low, true),
            ("low, still", low, false),
        ] {
            app.world_mut().resource_mut::<Sun>().direction = sun.normalize();
            if let Some(folder) = pictures.filter(|_| moves) {
                app.world_mut().insert_resource(WaitsForKinds);
                look_from(&mut app, eye(0));
                for _ in 0..40 {
                    Picture::take(&mut app, SIZE);
                }
                app.world_mut().remove_resource::<WaitsForKinds>();
                for frame in 0..24 {
                    look_from(&mut app, eye(frame));
                    let picture = Picture::take(&mut app, SIZE);
                    let name = format!("{folder}/shadows-{side}-{name}-{frame:02}.png");
                    picture.save(name).expect("a file");
                }
            }
            app.world_mut().remove_resource::<WaitsForKinds>();
            app.world_mut()
                .resource_mut::<RenderGraph>()
                .time_passes(gpu);
            let mut cast = Vec::new();
            let mut draw = [(); 2].map(|()| Vec::new());
            for round in 0..8 {
                let is_on = round % 2 == 0;
                app.world_mut().resource_mut::<SunShadow>().is_on = is_on;
                for frame in 0..80_u8 {
                    look_from(&mut app, eye(round * 80 + u32::from(frame)));
                    if moves {
                        let mut ground = app.world_mut().get_mut::<Transform>(ground);
                        let place = &mut ground.as_mut().expect("it is there").translation;
                        place.x = f32::from(frame % 2 == 0);
                    }
                    app.world_mut().run_schedule(Render);
                    let mut encoder = gpu.device.create_command_encoder(&Default::default());
                    let world = app.world_mut();
                    let passes = world.resource_scope(|world, mut graph: Mut<RenderGraph>| {
                        let recorded = graph.record(world, gpu, &mut encoder, &view, SIZE);
                        recorded.expect("the passes fit together");
                        gpu.queue.submit([encoder.finish()]);
                        graph.times(gpu)
                    });
                    if frame < 20 {
                        continue;
                    }
                    for (name, [from, to]) in passes {
                        match name {
                            SHADOW_PASS if is_on => cast.push(to - from),
                            OPAQUE_PASS => draw[usize::from(!is_on)].push(to - from),
                            _ => {}
                        }
                    }
                }
            }
            let [with, without] = draw.each_mut().map(|t| middle(t));
            // In some frames nothing had to be drawn again.
            let mean = cast.iter().sum::<f64>() / 240.0;
            let of_cast = middle(&mut cast);
            // Without the few in which another program was in the way.
            let most = cast.get(cast.len() * 95 / 100).copied().unwrap_or(0.0);
            println!(
                "  {:>6}  {name:<10} {mean:>14.2} {of_cast:>7.2} {most:>6.2} {with:>9.2} {without:>8.2}",
                all.len()
            );
            app.world_mut().resource_mut::<SunShadow>().is_on = true;
        }
    }
}

fn main() {
    let gpu = Gpu::headless().expect("a GPU");
    println!("{}", gpu.summary());
    let fern = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ae-editor/examples/project/models/fern.glb"
    );
    let file = std::env::var("AE_BENCH_MODEL").unwrap_or_else(|_| fern.into());
    let kept = std::env::temp_dir().join("ae-plants.mesh");
    let kept = std::env::var_os("AE_BENCH_KEPT").map_or(kept, Into::into);
    let read = || {
        let model = Model::read(&file).expect("the model");
        model.kept_in(kept.clone())
    };
    let pictures = std::env::var("AE_BENCH_PICTURES").ok();
    let what = std::env::var("AE_BENCH_ONLY").unwrap_or_default();
    let wants = |name: &str| what.is_empty() || what == name;
    if wants("walk") {
        walk(&gpu, &read);
    }
    if wants("fly") {
        fly(&gpu, &read, pictures.as_deref());
    }
    if wants("one") {
        one(&gpu, &read, pictures.as_deref());
    }
    if wants("shadows") {
        shadows(&gpu, &read, pictures.as_deref());
    }
    if wants("forests") {
        forests(&gpu, &read, pictures.as_deref());
    }
}
