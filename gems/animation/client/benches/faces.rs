//! What faces cost that change all the time: the world, sending them, and the GPU.

use std::path::Path;
use std::time::{Duration, Instant};

use ae_gem_animation_client::{ANIMATION, AnimationClientGem, Animator, Face};
use astra_engine_client::app::Render;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem, Screen, wgpu};
use astra_engine_client::scene::{
    CAMERA, Part, Place, SHAPE, SceneFile, SceneFileGem, Value, show,
};

const SIZE: [u32; 2] = [2560, 1440];

fn middle(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times.get(times.len() / 2).copied().unwrap_or(0.0)
}

/// Shapes that belong to an expression, with a number that differs for each.
const SHAPES: [&str; 6] = [
    "mouthSmile",
    "browInnerUp",
    "eyeSquint",
    "jawOpen",
    "cheekSquint",
    "mouthPucker",
];

/// Everybody begins another expression every half a second.
fn step(mut all: Query<(Entity, &mut Face), With<Animator>>, time: Res<TickTime>) {
    for (entity, mut face) in &mut all {
        let now = time.tick + u64::from(entity.index_u32());
        if now.is_multiple_of(30) {
            for (i, shape) in SHAPES.into_iter().enumerate() {
                let value = (now / 30 + i as u64) % 4;
                face.set(shape, value as f32 * 0.25, 0.3);
            }
        }
    }
}

fn main() {
    let gpu = Gpu::headless().expect("a GPU");
    println!("{}", gpu.summary());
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
    let view = texture.create_view(&Default::default());
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let folder = folder.join("../../../crates/ae-editor/examples/project");
    let text = |text: &str| Value::Text(text.into());
    println!("  all in view; milliseconds, the middle of 60 frames");
    println!("  count   apart  changes    tick   render   gpu bones   gpu draw");
    // Those that are nearer to each other are nearer to the camera too, so all of them blend.
    for (count, apart, changes) in [
        (0_u16, 1.0, false),
        (40, 0.35, false),
        (40, 0.35, true),
        (1000, 1.0, false),
        (1000, 1.0, true),
        (5000, 1.0, true),
    ] {
        let mut app = App::new();
        app.add_gem(SceneFileGem::default())
            .add_gem(SceneGem)
            .add_gem(AnimationClientGem)
            .set_tick_rate(TickRate::new(60).unwrap());
        if changes {
            app.add_systems(FixedUpdate, step);
        }
        Picture::set_up(&mut app, &gpu);
        let mut scene = SceneFile::default();
        let camera = scene.add("Camera", None, vec![Part::new(CAMERA)]);
        let near = count < 100;
        scene.get_mut(camera).unwrap().place = Place {
            rotation: [if near { 0.0 } else { -25.0 }, 180.0, 0.0],
            ..Place::at(if near {
                [0.0, 0.9, -2.2]
            } else {
                [0.0, 45.0, -60.0]
            })
        };
        let wide = if near { 10 } else { 100 };
        for i in 0..count {
            let shape = Part::new(SHAPE)
                .with("form", text("Model"))
                .with("model", text("models/head.glb"));
            let id = scene.add("One", None, vec![shape, Part::new(ANIMATION)]);
            let x = (f32::from(i % wide) - f32::from(wide) / 2.0 + 0.5) * apart;
            let row = f32::from(i / wide) * apart;
            let at = if near {
                [x, row * 1.2, 0.0]
            } else {
                [x, 0.0, row - 10.0]
            };
            scene.get_mut(id).unwrap().place = Place::at(at);
        }
        app.run_ticks(0).unwrap();
        show(app.world_mut(), &scene, &folder);
        app.world_mut().insert_resource(Screen::of(SIZE));
        app.world_mut()
            .resource_mut::<RenderGraph>()
            .time_passes(&gpu);
        let mut times = [const { Vec::new() }; 4];
        for frame in 0..90 {
            let before = Instant::now();
            app.advance(Duration::from_secs_f64(1.0 / 60.0));
            let tick = before.elapsed();
            let before = Instant::now();
            app.world_mut().run_schedule(Render);
            let render = before.elapsed();
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            let passes = app
                .world_mut()
                .resource_scope(|world, mut graph: Mut<RenderGraph>| {
                    graph
                        .record(world, &gpu, &mut encoder, &view, SIZE)
                        .unwrap();
                    gpu.queue.submit([encoder.finish()]);
                    graph.times(&gpu)
                });
            // The first ones read files and begin to walk.
            if frame < 30 {
                continue;
            }
            times[0].push(tick.as_secs_f64() * 1000.0);
            times[1].push(render.as_secs_f64() * 1000.0);
            for (name, [from, to]) in &passes {
                match *name {
                    "animation" => times[2].push(to - from),
                    "opaque" => times[3].push(to - from),
                    _ => {}
                }
            }
        }
        let [tick, render, bones, draw] = times.each_mut().map(|t| middle(t));
        println!(
            "  {count:>5}   {apart:>5}    {changes:>5}  {tick:>6.3}  {render:>6.3}   {bones:>8.3}   {draw:>8.3}"
        );
    }
}
