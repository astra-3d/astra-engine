//! What a crowd costs: the world with walking and standing characters, and the GPU.

use std::path::Path;
use std::time::{Duration, Instant};

use ae_gem_animation_client::{ANIMATION, AnimationClientGem};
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

fn step(mut all: Query<(&mut Transform, &Strolls)>, time: Res<TickTime>) {
    for (mut transform, strolls) in &mut all {
        transform.translation.x += strolls.0 * time.delta.as_secs_f32();
    }
}

#[derive(Component)]
struct Strolls(f32);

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
    println!("  count   walk    tick   render   gpu bones   gpu draw");
    for (count, walks) in [
        (0_u16, false),
        (1000, false),
        (1000, true),
        (5000, false),
        (5000, true),
        (10_000, true),
    ] {
        let mut app = App::new();
        app.add_gem(SceneFileGem::default())
            .add_gem(SceneGem)
            .add_gem(AnimationClientGem)
            .add_systems(FixedUpdate, step)
            .set_tick_rate(TickRate::new(60).unwrap());
        Picture::set_up(&mut app, &gpu);
        let mut scene = SceneFile::default();
        let camera = scene.add("Camera", None, vec![Part::new(CAMERA)]);
        scene.get_mut(camera).unwrap().place = Place {
            rotation: [-25.0, 0.0, 0.0],
            ..Place::at([0.0, 45.0, 60.0])
        };
        for i in 0..count {
            let shape = Part::new(SHAPE)
                .with("form", text("Model"))
                .with("model", text("models/mannequin.glb"));
            let id = scene.add(
                "One",
                None,
                vec![shape, Part::new(ANIMATION).with("run", text("Jog_Fwd"))],
            );
            let (x, z) = (f32::from(i % 100) - 50.0, f32::from(i / 100));
            scene.get_mut(id).unwrap().place = Place::at([x * 0.9, 0.0, 10.0 - z * 0.9]);
        }
        app.run_ticks(0).unwrap();
        show(app.world_mut(), &scene, &folder);
        if walks {
            let mut all = app
                .world_mut()
                .query_filtered::<Entity, With<MeshInstance>>();
            let all: Vec<Entity> = all.iter(app.world()).collect();
            for (i, entity) in all.into_iter().enumerate() {
                let speed = 1.2 + (i % 40) as f32 * 0.1;
                app.world_mut().entity_mut(entity).insert(Strolls(speed));
            }
        }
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
            "  {count:>5}  {walks:>5}  {tick:>6.3}  {render:>6.3}   {bones:>8.3}   {draw:>8.3}"
        );
    }
}
