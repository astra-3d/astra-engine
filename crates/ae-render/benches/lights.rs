//! What lamps cost in a village at night.
//!
//! ```sh
//! cargo bench -p ae-render --bench lights
//! ```
//!
//! Houses on level ground, seen in 2560 x 1440 from a street, a hill, a height and from very
//! high. The camera moves in every frame, and every tenth lamp too. Each number of lamps is
//! measured in turn with the same scene without any, and all numbers are what is more than that
//! with the lower quartiles of both, in milliseconds.
//!
//! "CPU" is the time to bring everything up to date, record the frame and submit it. "GPU" is
//! that of the pass that draws. "at a pixel" is how many lamps reach it on average. GPUs run
//! slower while they have little to do, so compare with what the same pass takes without lamps.
//!
//! `AE_BENCH_PICTURE=folder` saves what it looks like.

use std::time::Instant;

use ae_app::{App, Render};
use ae_ecs::prelude::*;
use ae_render::{
    Camera, Gpu, LocalLights, Look, Material, Mesh, MeshInstance, OPAQUE_PASS, Picture, PointLight,
    RenderGraph, Scene, SceneGem, SpotLight, Sun, wgpu,
};
use ae_world::Transform;
use ae_world::glam::{Quat, Vec3};

const SIZE: [u32; 2] = [2560, 1440];
const FRAMES: usize = 60;

/// Numbers from 0 to 1 that look irregular.
fn noise(i: u32, n: u32) -> f32 {
    let x = (i ^ n.wrapping_mul(0x9E37_79B9)).wrapping_mul(0x85EB_CA6B);
    f32::from(((x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35) >> 16) as u16) / 65_535.0
}

#[derive(Component)]
struct Moving;

/// How the lamps of a view are placed: `count` of them on a square around `middle`.
#[derive(Clone, Copy)]
struct Lamps {
    count: u32,
    middle: Vec3,
    /// Half a side of the square.
    half: f32,
    /// 1 for street lamps, more for those that reach far.
    large: f32,
}

fn app(gpu: &Gpu, (eye, ahead): (Vec3, Vec3), lamps: Lamps) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, gpu);
    app.world_mut()
        .resource_mut::<RenderGraph>()
        .time_passes(gpu);
    app.insert_resource(Sun {
        color: [0.02, 0.025, 0.04],
        ambient: [0.004, 0.006, 0.012],
        ..Sun::default()
    });
    app.insert_resource(Look {
        exposure: 8.0,
        ..Look::default()
    });
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let mut mesh = |color: [f32; 3], roughness, size| {
        let [r, g, b] = color;
        let material = scene.add_material(Material {
            base_color: [r, g, b, 1.0],
            roughness,
            ..Material::default()
        });
        let mesh = Mesh::cuboid(size, material);
        MeshInstance(scene.add_mesh(&mesh).expect("a box is a valid mesh"))
    };
    let ground = mesh(
        [0.25, 0.22, 0.18],
        0.7,
        Vec3::new(100_000.0, 1.0, 100_000.0),
    );
    let house = mesh([0.5, 0.45, 0.4], 0.9, Vec3::new(10.0, 6.0, 8.0));
    let world = app.world_mut();
    world.spawn((ground, Transform::at(Vec3::Y * -0.5)));
    for i in 0..2_500 {
        let place = Vec3::new((i % 50) as f32 - 25.0, 0.0, (i / 50) as f32 - 25.0) * 24.0;
        let place = Transform {
            rotation: Quat::from_rotation_y(noise(i, 8) * 0.8),
            ..Transform::at(place + Vec3::Y * 3.0)
        };
        world.spawn((house, place));
    }
    for i in 0..lamps.count {
        let off = Vec3::new(noise(i, 1) - 0.5, 0.0, noise(i, 2) - 0.5) * 2.0 * lamps.half;
        let high = Vec3::Y * (4.0 + 3.0 * noise(i, 3));
        let place = Transform::at(lamps.middle + off + high);
        let strength = 2.0 * lamps.large * lamps.large;
        let range = (18.0 + 10.0 * noise(i, 4)) * lamps.large;
        let entity = if i % 4 == 0 {
            let light = SpotLight {
                strength: strength * 4.0,
                range,
                ..SpotLight::default()
            };
            let ahead = Vec3::new(noise(i, 5) - 0.5, -0.8, noise(i, 6) - 0.5);
            world.spawn((light, place.looking_at(place.translation + ahead)))
        } else {
            let light = PointLight {
                strength,
                range,
                ..PointLight::default()
            };
            world.spawn((light, place))
        };
        let entity = entity.id();
        if i % 10 == 0 {
            world.entity_mut(entity).insert(Moving);
        }
    }
    let place = Transform::at(eye).looking_at(eye + ahead);
    world.spawn((Camera::default(), place));
    app
}

struct Measured {
    cpu: Vec<f64>,
    gpu: Vec<f64>,
}

impl Measured {
    fn quartile(times: &mut [f64]) -> f64 {
        times.sort_unstable_by(f64::total_cmp);
        times[times.len() / 4]
    }
}

fn frame(gpu: &Gpu, app: &mut App, view: &wgpu::TextureView, step: usize) -> [f64; 2] {
    let world = app.world_mut();
    let mut moving = world.query_filtered::<&mut Transform, With<Moving>>();
    let to = if step.is_multiple_of(2) { 0.05 } else { -0.05 };
    for mut place in moving.iter_mut(world) {
        place.translation.x += to;
    }
    let mut camera = world.query_filtered::<&mut Transform, With<Camera>>();
    camera.single_mut(world).expect("one camera").translation.x += 0.01;
    let start = Instant::now();
    world.run_schedule(Render);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    world.resource_scope(|world, mut graph: Mut<RenderGraph>| {
        graph
            .record(world, gpu, &mut encoder, view, SIZE)
            .expect("the passes fit together");
    });
    gpu.queue.submit([encoder.finish()]);
    let cpu = start.elapsed().as_secs_f64() * 1e3;
    let times = app.world().resource::<RenderGraph>().times(gpu);
    let drawn = times.iter().find(|(name, _)| *name == OPAQUE_PASS);
    let drawn = drawn.map_or(0.0, |(_, [start, end])| end - start);
    [cpu, drawn]
}

/// How many lamps reach a pixel, counted from the places of the lamps and the ground. Houses are
/// left out.
fn reaching(app: &mut App, (eye, ahead): (Vec3, Vec3)) -> f64 {
    let world = app.world_mut();
    let mut balls: Vec<(Vec3, f32)> = Vec::new();
    let mut points = world.query::<(&Transform, &PointLight)>();
    balls.extend(points.iter(world).map(|(t, l)| (t.translation, l.range)));
    let mut spots = world.query::<(&Transform, &SpotLight)>();
    let place = Transform::at(eye).looking_at(eye + ahead);
    let (mut sum, mut count) = (0.0, 0.0);
    for i in 0..4_000 {
        let pixel = [noise(i, 1) * SIZE[0] as f32, noise(i, 2) * SIZE[1] as f32];
        let ray = place.rotation * Camera::default().ray(SIZE, pixel);
        count += 1.0;
        if ray.y >= 0.0 {
            continue;
        }
        let on_ground = eye + ray * (eye.y / -ray.y);
        let near = balls.iter().filter(|(p, r)| p.distance(on_ground) < *r);
        sum += near.count() as f64;
        for (t, l) in spots.iter(world) {
            let way = on_ground - t.translation;
            let inside = way.normalize().dot(t.rotation * Vec3::NEG_Z) > l.outer.cos();
            sum += f64::from(u8::from(inside && way.length() < l.range));
        }
    }
    sum / count
}

fn main() {
    let gpu = Gpu::headless().expect("a GPU to measure");
    println!("{}", gpu.summary());
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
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
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let target = target.create_view(&Default::default());
    let street = (Vec3::new(12.0, 1.8, 12.0), Vec3::new(1.0, -0.02, 0.35));
    let hill = (Vec3::new(-250.0, 60.0, -60.0), Vec3::new(1.0, -0.4, 0.2));
    let above = (Vec3::new(0.0, 400.0, 0.0), Vec3::new(0.05, -1.0, 0.0));
    let high = (Vec3::new(0.0, 20_000.0, 0.0), Vec3::new(0.05, -1.0, 0.0));
    let lamps = |count, middle, half, large| Lamps {
        count,
        middle,
        half,
        large,
    };
    // The numbers are chosen so that about 256 are in view.
    let views = [
        ("street", street, lamps(1_060, Vec3::ZERO, 310.0, 1.0)),
        ("hill", hill, lamps(330, Vec3::ZERO, 172.0, 1.0)),
        ("400 m", above, lamps(276, Vec3::ZERO, 166.0, 1.0)),
        ("20 km", high, lamps(256, Vec3::ZERO, 7_000.0, 30.0)),
        (
            "street, more than 512",
            street,
            lamps(4_000, Vec3::ZERO, 600.0, 1.0),
        ),
        (
            "400 m, world of 4,000",
            above,
            lamps(4_000, Vec3::ZERO, 970.0, 1.0),
        ),
        (
            "400 m, 4,000 in view",
            above,
            lamps(4_000, Vec3::ZERO, 160.0, 1.0),
        ),
        (
            "20 km, 4,000 in view",
            high,
            lamps(4_000, Vec3::ZERO, 7_000.0, 10.0),
        ),
    ];
    println!(
        "view                       in view   at a pixel    CPU  worst    GPU  worst   sent per frame   (without lamps: CPU, GPU)"
    );
    for (name, view, lamps) in views {
        let mut dark = app(&gpu, view, Lamps { count: 0, ..lamps });
        let mut lit = app(&gpu, view, lamps);
        let mut all = [(); 2].map(|()| Measured {
            cpu: Vec::new(),
            gpu: Vec::new(),
        });
        let mut sent = 0;
        for step in 0..FRAMES + 10 {
            for (app, measured) in [&mut dark, &mut lit].into_iter().zip(&mut all) {
                let before = app.world().resource::<LocalLights>().bytes_sent();
                let [cpu, drawn] = frame(&gpu, app, &target, step);
                if step >= 10 {
                    measured.cpu.push(cpu);
                    measured.gpu.push(drawn);
                }
                sent = app.world().resource::<LocalLights>().bytes_sent() - before;
            }
        }
        if let Ok(folder) = std::env::var("AE_BENCH_PICTURE") {
            let file = name.replace([' ', ','], "-");
            let picture = Picture::take(&mut lit, SIZE);
            picture
                .save(format!("{folder}/bench-{file}.png"))
                .expect("the picture can be saved");
        }
        let [dark, lit_times] = &mut all;
        let (dark_cpu, dark_gpu) = (
            Measured::quartile(&mut dark.cpu),
            Measured::quartile(&mut dark.gpu),
        );
        let (cpu, drawn) = (
            Measured::quartile(&mut lit_times.cpu),
            Measured::quartile(&mut lit_times.gpu),
        );
        // They are sorted now.
        let worst = |times: &[f64]| times.last().copied().unwrap_or(0.0);
        println!(
            "{name:<26} {:>7} {:>12.1} {:>6.3} {:>6.3} {:>6.3} {:>6.3} {:>14} K   ({dark_cpu:.3}, {dark_gpu:.3})",
            lit.world().resource::<LocalLights>().count(),
            reaching(&mut lit, view),
            cpu - dark_cpu,
            worst(&lit_times.cpu) - dark_cpu,
            drawn - dark_gpu,
            worst(&lit_times.gpu) - dark_gpu,
            sent / 1024,
        );
    }
}
