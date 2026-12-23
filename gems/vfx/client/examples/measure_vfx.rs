//! Off-screen release benchmark. Query results are read after the timed frame.
use ae_gem_vfx_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem, wgpu};
use std::time::Instant;

const SIZE: [u32; 2] = [2560, 1440];
const SAMPLES: usize = 100;

fn report(label: &str, mut times: Vec<f64>) {
    times.sort_by(f64::total_cmp);
    if times.is_empty() {
        println!("{label} none");
        return;
    }
    let n = times.len();
    println!(
        "{label} ({n}) median {:.4} p99 {:.4} worst {:.4} ms",
        times[(n - 1) / 2],
        times[(n * 99).div_ceil(100) - 1],
        times[n - 1]
    );
}

fn scene(gpu: &Gpu, enabled: bool, inside: bool) -> App {
    let mut app = App::new();
    app.set_tick_rate(TickRate::new(60).unwrap())
        .add_gem(SceneGem);
    if enabled {
        let mut assets = VfxAssets::default();
        for (i, rate) in [4020, 3960, 1200].into_iter().enumerate() {
            let file = include_str!("assets/embers.avfx")
                .replace("900", &rate.to_string())
                .replace("\"life\":1.5", "\"life\":0.25")
                .replace("\"trail\":0.16", "\"trail\":0")
                .replace("\"variety\":0.7", "\"variety\":0");
            assets
                .add(VfxAsset::from_bytes(EffectId(i as u32), file.as_bytes()).unwrap())
                .unwrap();
        }
        app.add_gem(VfxGem)
            .add_gem(VfxViewGem)
            .insert_resource(assets)
            .insert_resource(VfxViewport(SIZE));
    }
    Picture::set_up(&mut app, gpu);
    let eye = if inside { Vec3::ZERO } else { Vec3::Z * 25. };
    app.world_mut()
        .spawn((Camera::default(), Sector::ORIGIN, Transform::at(eye)));
    app.run_ticks(0).unwrap();
    assert!(
        app.world_mut()
            .resource_mut::<RenderGraph>()
            .time_passes(gpu)
    );
    app
}

fn populate(app: &mut App, count: usize, inside: bool, attached: bool) {
    if count == 0 {
        return;
    }
    let mut playback = Playback::default();
    let (columns, rows) = if count == 300 { (20, 15) } else { (40, 25) };
    for i in 0..count {
        let x = ((i % columns) as f32 + 0.5) / columns as f32 - 0.5;
        let y = ((i / columns) as f32 + 0.5) / rows as f32 - 0.5;
        let pos = if inside {
            Vec3::new(x, y, 0.) * 0.5
        } else {
            Vec3::new(x * 33., y * 18., 0.)
        };
        let start = Start {
            id: EffectId(if count == 1000 {
                2
            } else {
                u32::from(i >= 200)
            }),
            tick: 0,
            at: Position::new(Sector::ORIGIN, pos),
        };
        let handle = playback.spawn(start, 1).unwrap();
        if attached {
            let entity = app
                .world_mut()
                .spawn((Sector::ORIGIN, Transform::at(pos)))
                .id();
            let controls = Controls {
                attachment: Some(Attachment {
                    entity,
                    offset: Vec3::ZERO,
                    space: Space::Local,
                }),
                parameters: Parameters::new(&[("colour", Value::Rgb([1., 0.5, 0.2]))]).unwrap(),
            };
            assert!(playback.configure(handle, controls));
        }
    }
    app.insert_resource(playback);
}

// Cycle from step one to ten. The first nine steps create the exact population.
// The measured frame includes the tenth simulation step and the scene draw.
fn frame(app: &mut App, gpu: &Gpu, screen: &wgpu::TextureView, count: usize) -> (f64, Option<f64>) {
    let world = app.world_mut();
    for step in 1..10 {
        world.resource_mut::<TickTime>().tick = step;
        world.run_schedule(Render);
    }
    world.resource_mut::<TickTime>().tick = 10;
    let begin = Instant::now();
    world.run_schedule(Render);
    world.resource_scope(|world, mut graph: Mut<RenderGraph>| {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        graph
            .record(world, gpu, &mut encoder, screen, SIZE)
            .unwrap();
        gpu.queue.submit([encoder.finish()]);
        let cpu = begin.elapsed().as_secs_f64() * 1000.;
        if let Some(stats) = world.get_resource::<VfxStats>() {
            assert_eq!(stats.running as usize, count);
            assert_eq!(stats.points, if count == 0 { 0 } else { 200_000 });
            assert_eq!(stats.warming, 0);
        }
        let draw = graph
            .times(gpu)
            .into_iter()
            .find(|(name, _)| *name == "vfx")
            .map(|(_, [a, b])| b - a);
        assert_eq!(draw.is_some(), count != 0);
        (cpu, draw)
    })
}

fn main() {
    let gpu = Gpu::headless().unwrap();
    println!(
        "{} {SIZE:?}, three rounds of {SAMPLES} frames",
        gpu.summary()
    );
    let screen = gpu
        .device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("benchmark output"),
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
        })
        .create_view(&Default::default());
    for (name, enabled, count, inside) in [
        ("off", false, 0, false),
        ("empty", true, 0, false),
        ("grid", true, 300, false),
        ("inside", true, 300, true),
        ("many", true, 1000, false),
        ("attached", true, 1000, false),
    ] {
        let mut app = scene(&gpu, enabled, inside);
        populate(&mut app, count, inside, name == "attached");
        let mut cpu = Vec::new();
        let mut draw = Vec::new();
        for i in 0..(3 * SAMPLES + 30) {
            let (elapsed, cost) = frame(&mut app, &gpu, &screen, count);
            if i >= 30 {
                cpu.push(elapsed);
                draw.extend(cost);
            }
        }
        println!(
            "{name} {count} {:?}",
            app.world().get_resource::<VfxStats>()
        );
        report("CPU", cpu);
        report("GPU draw", draw);
        let image = Picture::take(&mut app, SIZE);
        let lit = image.pixels.iter().filter(|p| p[0] > 12).count();
        println!("lit pixels {lit}");
        if count > 0 {
            assert!(lit > 10_000, "missing {name} picture");
        }
        if let Some(dir) = std::env::var_os("AE_PICTURES") {
            let file = std::path::PathBuf::from(dir).join(format!("bench-{name}.png"));
            image.save(file).unwrap();
        }
    }
}
