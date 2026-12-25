//! What characters with a graph cost: a body that mixes standing, walking and running, a layer
//! for the upper body, one that is added, and an arm that strikes over all of them. Then the same
//! with feet on real ground, and people who fall.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ae_gem_animation_client::{
    AnimationClientGem, Animator, Falls, Figure, Graph, Motions, Play, Sway,
};
use ae_gem_physics::{Collider, PhysicsGem, Shape};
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

/// The same, but the body finds its movements by itself, among nearly six minutes of them.
const CHOOSES: &str = r#"{ "layers": [
    { "states": [{ "name": "Go", "does": { "choose": { "motions": ["walks:Stand", "walks:Walk",
        "walks:Run", "walks:Back", "walks:Side", "walks:Side_Run", "walks:Turns"] } } }] },
    { "joint": "DEF-spine.001", "much": 0.7,
      "states": [{ "name": "Guard", "does": { "motion": "Sword_Idle" } }] },
    { "joint": "DEF-spine.001", "added_to": "Pistol_Aim_Neutral", "much": 0.5,
      "states": [{ "name": "Up", "does": { "motion": "Pistol_Aim_Up" } }] }
] }"#;

const PERSON: &str = "models/mannequin.glb";
const FOX: &str = "models/fox.glb";

/// What the characters have to do with the world.
#[derive(Clone, Copy, Debug, PartialEq)]
enum World {
    None,
    /// No world, but they choose their movements.
    Chooses,
    /// No world, and everybody is hit twice in a second.
    Hit,
    /// Physics and a ground, but no feet that look for it.
    Ground,
    Feet,
    Falling,
    /// No world, and foxes instead of people. Without and with tails and ears that swing.
    Foxes,
    Swinging,
}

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
    let mut motions = Motions::read(folder.join("models/mannequin.glb")).unwrap();
    motions
        .borrow_file(&folder.join("models/walks.glb"))
        .unwrap();
    let motions = Arc::new(motions);
    let fox = Arc::new(Motions::read(folder.join(FOX)).unwrap());
    let plans = [GRAPH, CHOOSES].map(|graph| {
        let before = Instant::now();
        let graph = Graph::from_text(graph).unwrap();
        let plan = graph.plan(Arc::clone(&motions)).unwrap();
        println!("  a plan in {:?}", before.elapsed());
        plan
    });
    println!("  milliseconds, the middle of 60 frames with one tick each");
    println!("  count   seen    world    tick   render   gpu bones");
    for (count, is_seen, around) in [
        (0_u16, true, World::None),
        (50, true, World::None),
        (100, true, World::None),
        (1000, true, World::None),
        (1000, false, World::None),
        (5000, true, World::None),
        (100, true, World::Chooses),
        (1000, true, World::Chooses),
        (1000, false, World::Chooses),
        (5000, true, World::Chooses),
        (1000, true, World::Hit),
        (5000, true, World::Hit),
        (100, true, World::Ground),
        (100, true, World::Feet),
        (1000, true, World::Ground),
        (1000, true, World::Feet),
        (100, true, World::Falling),
        (1000, true, World::Foxes),
        (1000, true, World::Swinging),
        (5000, true, World::Foxes),
        (5000, true, World::Swinging),
    ] {
        let mut app = App::new();
        app.add_gem(SceneFileGem::default())
            .add_gem(SceneGem)
            .add_gem(AnimationClientGem)
            .add_systems(FixedUpdate, step)
            .set_tick_rate(TickRate::new(60).unwrap());
        let is_fox = matches!(around, World::Foxes | World::Swinging);
        let is_bare = is_fox || matches!(around, World::None | World::Chooses | World::Hit);
        if !is_bare {
            app.add_gem(PhysicsGem);
        }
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
                .with(
                    "model",
                    Value::Text(if is_fox { FOX } else { PERSON }.into()),
                );
            let id = scene.add("One", None, vec![shape]);
            let (x, z) = (f32::from(i % 100) - 50.0, f32::from(i / 100));
            scene.get_mut(id).unwrap().place = Place::at([x * 0.9, 0.0, 10.0 - z * 0.9]);
        }
        app.run_ticks(0).unwrap();
        if !is_bare {
            // Uneven, so that the feet have something to do.
            for i in 0..60 {
                let size = Vec3::new(2.0, 1.0 + (i % 3) as f32 * 0.1, 60.0);
                let place = Transform::at(Vec3::new(i as f32 * 2.0 - 60.0, -0.5, 0.0));
                let ground = (Collider::new(Shape::Box(size)), place);
                app.world_mut().spawn(ground);
            }
        }
        show(app.world_mut(), &scene, &folder);
        let mut all = app
            .world_mut()
            .query_filtered::<Entity, With<MeshInstance>>();
        let all: Vec<Entity> = all.iter(app.world()).collect();
        for (i, entity) in all.into_iter().enumerate() {
            let strolls = Strolls(0.5 + (i % 40) as f32 * 0.12);
            if is_fox {
                let mut animator = Animator::new(Arc::clone(&fox), 0.0);
                animator.go_over(fox.find("Gallop").unwrap(), 0.0, 1.0, 0.0);
                let mut figure = Figure::over(Arc::clone(&fox));
                if around == World::Swinging {
                    assert_eq!(figure.sway(&[Sway::default()]), 16);
                } else {
                    // Something small, or they would go back to the crowd.
                    figure.play(Play {
                        motion: fox.find("Idle").unwrap(),
                        joint: "Head",
                        ..Play::default()
                    });
                }
                let mut entity = app.world_mut().entity_mut(entity);
                entity.insert((animator, figure, strolls));
                continue;
            }
            let mut figure = Figure::new(Arc::clone(&plans[usize::from(around == World::Chooses)]));
            figure.set_feet(around == World::Feet);
            figure.play(Play {
                motion: motions.find("Punch_Cross").unwrap(),
                joint: "DEF-upper_arm.R",
                speed: 1.0,
                fade: 0.1,
                is_once: false,
                travels: false,
                ..Play::default()
            });
            let animator = Animator::new(Arc::clone(&motions), 0.0);
            app.world_mut()
                .entity_mut(entity)
                .insert((animator, figure, strolls));
            if around == World::Falling {
                let falls = Falls::new(Vec3::X * 2.0);
                app.world_mut().entity_mut(entity).insert(falls);
            }
        }
        app.world_mut().insert_resource(Screen::of(SIZE));
        app.world_mut()
            .resource_mut::<RenderGraph>()
            .time_passes(&gpu);
        let mut times = [const { Vec::new() }; 3];
        for frame in 0..90 {
            if around == World::Hit && frame % 30 == 0 {
                let mut all = app.world_mut().query::<&mut Figure>();
                for mut figure in all.iter_mut(app.world_mut()) {
                    assert!(figure.hit("head", Vec3::X * 8.0));
                }
            }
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
        println!(
            "  {count:>5}  {is_seen:>5}  {around:>7?}  {tick:>6.3}  {render:>6.3}    {bones:>8.3}"
        );
    }
}
