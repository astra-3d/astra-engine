//! Off-screen release benchmark. Query results are read after the timed frame.
//! Pass --arena for moving views of the firing range and the burst.
//! Pass --steady to keep emitting on the grid without rewinding.
mod arena;
use ae_gem_vfx_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem, wgpu};
use std::time::Instant;

mod fixture;
use fixture::{SIZE, populate, scene};

// A longer acceptance run is separate from the short comparison loop.
fn samples() -> (usize, usize) {
    if std::env::args().any(|a| a == "--long") {
        (1000, 500)
    } else {
        (30, 100)
    }
}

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

// Cycle from step one to ten. The first nine steps create the exact population.
// The measured frame includes the tenth simulation step and the scene draw.
fn frame(
    app: &mut App,
    gpu: &Gpu,
    screen: &wgpu::TextureView,
    count: usize,
    steady: bool,
) -> (f64, Option<f64>) {
    let world = app.world_mut();
    let tick = if steady {
        world.resource::<TickTime>().tick + 1
    } else {
        for step in 1..10 {
            world.resource_mut::<TickTime>().tick = step;
            world.run_schedule(Render);
        }
        // Submit the nine preparation steps before timing step ten.
        submit_simulation(world);
        10
    };
    world.resource_mut::<TickTime>().tick = tick;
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
            // The grid emits 20,000 per tick and retains 15 ticks plus
            // one retirement tick. This includes candidates past their life.
            let points = if count == 0 {
                0
            } else {
                20_000 * tick.min(16) as u32
            };
            assert_eq!(stats.points, points);
            assert_eq!(stats.dropped, 0);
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
    let (warmup, samples) = samples();
    println!(
        "{} {SIZE:?}, three rounds of {samples} frames after {warmup} warm-up frames",
        gpu.summary()
    );
    let screen = fixture::target(&gpu);
    if std::env::args().any(|a| a == "--arena") {
        for inside in [false, true] {
            range(&gpu, &screen, inside);
        }
        return;
    }
    let steady = std::env::args().any(|a| a == "--steady");
    if steady {
        println!("Continuous grid, 320,000 candidates at steady state");
    }
    for (name, enabled, count, inside) in [
        ("off", false, 0, false),
        ("empty", true, 0, false),
        ("grid", true, 300, false),
        ("inside", true, 300, true),
        ("many", true, 1000, false),
        ("attached", true, 1000, false),
    ] {
        let mut app = scene(&gpu, enabled, inside);
        assert!(
            app.world_mut()
                .resource_mut::<RenderGraph>()
                .time_passes(&gpu)
        );
        populate(&mut app, count, inside, name == "attached");
        let mut cpu = Vec::new();
        let mut draw = Vec::new();
        for i in 0..(3 * samples + warmup) {
            let (elapsed, cost) = frame(&mut app, &gpu, &screen, count, steady);
            if i >= warmup {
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

fn range(gpu: &Gpu, screen: &wgpu::TextureView, inside: bool) {
    let (warmup, samples) = samples();
    let name = if inside { "burst" } else { "battle" };
    let mut reference = None;
    for (variant, enabled, count) in [
        ("off", false, 0),
        ("empty", true, 0),
        ("on", true, arena::COUNT),
    ] {
        let mut app = App::new();
        app.set_tick_rate(TickRate::new(60).unwrap())
            .add_gem(SceneGem)
            .add_systems(Startup, arena::build);
        if enabled {
            let mut assets = VfxAssets::default();
            arena::add_assets(&mut assets).unwrap();
            if inside {
                app.insert_resource(arena::budget(inside));
            }
            let mut pool = Playback::default();
            if count != 0 {
                arena::start(&mut pool, inside, 0);
            }
            app.add_gem(VfxGem)
                .add_gem(VfxViewGem)
                .insert_resource(assets)
                .insert_resource(pool)
                .insert_resource(VfxViewport(SIZE));
        }
        Picture::set_up(&mut app, gpu);
        let eye = app
            .world_mut()
            .spawn((Camera::default(), Sector::ORIGIN, arena::camera(inside, 0.)))
            .id();
        app.run_ticks(0).unwrap();
        app.world_mut().resource_mut::<FrameTime>().delta = std::time::Duration::ZERO;
        assert!(
            app.world_mut()
                .resource_mut::<RenderGraph>()
                .time_passes(gpu)
        );
        for round in 1..=3 {
            let mut costs = Vec::with_capacity(samples);
            let mut draws = Vec::with_capacity(samples);
            let warm = if round == 1 { warmup } else { 0 };
            for i in 0..samples + warm {
                let phase = (i as f32 - warm as f32) * std::f32::consts::TAU / samples as f32;
                *app.world_mut().get_mut::<Transform>(eye).unwrap() = arena::camera(inside, phase);
                let (cpu, draw) = frame(&mut app, gpu, screen, count, false);
                if i >= warm {
                    costs.push(cpu);
                    draws.extend(draw);
                }
            }
            println!("{name} {variant} round {round}");
            report("CPU", costs);
            report("GPU draw", draws);
        }
        let image = Picture::take(&mut app, SIZE);
        if let Some(dir) = std::env::var_os("AE_PICTURES") {
            image
                .save(std::path::PathBuf::from(dir).join(format!("{name}-{variant}.png")))
                .unwrap();
        }
        if let Some(background) = &reference {
            let background: &Picture = background;
            let changed = image
                .pixels
                .iter()
                .zip(&background.pixels)
                .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 4))
                .count();
            let fraction = changed as f64 / image.pixels.len() as f64;
            println!(
                "{name} {variant} changed {changed} ({:.2}%) {:?}",
                fraction * 100.,
                app.world().resource::<VfxStats>()
            );
            if count == 0 {
                assert_eq!(changed, 0);
            } else {
                assert!(
                    fraction > if inside { 0.50 } else { 0.02 },
                    "view too sparse"
                );
            }
        } else {
            reference = Some(image);
        }
    }
}
