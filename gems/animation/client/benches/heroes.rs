//! What characters with a graph cost: a body that mixes standing, walking and running, a layer
//! for the upper body, one that is added, and an arm that strikes over all of them.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ae_gem_animation_client::{AnimationClientGem, Animator, Figure, Graph, Motions, Play};
use astra_engine_client::app::Render;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem, Screen, wgpu};
use astra_engine_client::scene::{
    CAMERA, Part, Place, SHAPE, SceneFile, SceneFileGem, Value, show,
};

const SIZE: [u32; 2] = [2560, 1440];

const GRAPH: &str = r#"{ "layers": [
    { "states": [{ "name": "Go", "fits": true, "does": { "line": { "by": "speed",
        "motions": [[0, "Idle"], [1.05, "Walk"], [5.8, "Jog_Fwd"]] } } }] },
    { "joint": "DEF-spine.001", "much": 0.7,
      "states": [{ "name": "Guard", "does": { "motion": "Sword_Idle" } }] },
    { "joint": "DEF-spine.001", "added_to": "Pistol_Aim_Neutral", "much": 0.5,
      "states": [{ "name": "Up", "does": { "motion": "Pistol_Aim_Up" } }] }
] }"#;

fn middle(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times.get(times.len() / 2).copied().unwrap_or(0.0)
}

#[derive(Component)]
struct Strolls(f32);

fn step(mut all: Query<(&mut Transform, &Strolls)>, time: Res<TickTime>) {
    for (mut transform, strolls) in &mut all {
        transform.translation.x += strolls.0 * time.delta.as_secs_f32();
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
    let motions = Motions::read(folder.join("models/mannequin.glb")).unwrap();
    let motions = Arc::new(motions);
    let plan = Graph::from_text(GRAPH).unwrap();
    let plan = plan.plan(Arc::clone(&motions)).unwrap();
    println!("  milliseconds, the middle of 60 frames with one tick each");
    println!("  count   seen    tick   render   gpu bones");
    for (count, is_seen) in [
        (0_u16, true),
        (50, true),
        (100, true),
        (1000, true),
        (1000, false),
        (5000, true),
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
        let down = if is_seen { -25.0 } else { 80.0 };
        scene.get_mut(camera).unwrap().place = Place {
            rotation: [down, 0.0, 0.0],
            ..Place::at([0.0, 45.0, 60.0])
        };
        for i in 0..count {
            let shape = Part::new(SHAPE)
                .with("form", Value::Text("Model".into()))
                .with("model", Value::Text("models/mannequin.glb".into()));
            let id = scene.add("One", None, vec![shape]);
            let (x, z) = (f32::from(i % 100) - 50.0, f32::from(i / 100));
            scene.get_mut(id).unwrap().place = Place::at([x * 0.9, 0.0, 10.0 - z * 0.9]);
        }
        app.run_ticks(0).unwrap();
        show(app.world_mut(), &scene, &folder);
        let mut all = app
            .world_mut()
            .query_filtered::<Entity, With<MeshInstance>>();
        let all: Vec<Entity> = all.iter(app.world()).collect();
        for (i, entity) in all.into_iter().enumerate() {
            let mut figure = Figure::new(Arc::clone(&plan));
            figure.play(Play {
                motion: motions.find("Punch_Cross").unwrap(),
                joint: "DEF-upper_arm.R",
                speed: 1.0,
                fade: 0.1,
                is_once: false,
                travels: false,
            });
            let animator = Animator::new(Arc::clone(&motions), 0.0);
            let strolls = Strolls(0.5 + (i % 40) as f32 * 0.12);
            app.world_mut()
                .entity_mut(entity)
                .insert((animator, figure, strolls));
        }
        app.world_mut().insert_resource(Screen::of(SIZE));
        app.world_mut()
            .resource_mut::<RenderGraph>()
            .time_passes(&gpu);
        let mut times = [const { Vec::new() }; 3];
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
            if frame < 30 {
                continue;
            }
            times[0].push(tick.as_secs_f64() * 1000.0);
            times[1].push(render.as_secs_f64() * 1000.0);
            let bones = passes.iter().find(|(name, _)| *name == "animation");
            times[2].extend(bones.map(|(_, [from, to])| to - from));
        }
        let [tick, render, bones] = times.each_mut().map(|t| middle(t));
        println!("  {count:>5}  {is_seen:>5}  {tick:>6.3}  {render:>6.3}    {bones:>8.3}");
    }
}
