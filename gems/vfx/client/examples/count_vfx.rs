//! Rust heap calls in a steady frame including wgpu and graph recording.
//! This allocator would distort timings, so keep it in its own executable.
mod fixture;
use ae_gem_vfx_client::VfxStats;
use astra_engine_client::{prelude::*, render::wgpu};
use fixture::SIZE;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::alloc::System as SystemAllocator;

#[global_allocator]
static ALLOCATOR: &StatsAlloc<SystemAllocator> = &INSTRUMENTED_SYSTEM;

fn draw(world: &mut World, gpu: &Gpu, screen: &wgpu::TextureView) {
    world.run_schedule(Render);
    world.resource_scope(|world, mut graph: Mut<RenderGraph>| {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        graph
            .record(world, gpu, &mut encoder, screen, SIZE)
            .unwrap();
        gpu.queue.submit([encoder.finish()]);
    });
}

fn main() {
    let gpu = Gpu::headless().unwrap();
    println!(
        "{} {SIZE:?}, Rust allocation calls per frame, median / p99 / worst",
        gpu.summary()
    );
    let screen = fixture::target(&gpu);
    for (name, enabled, count) in [("off", false, 0), ("empty", true, 0), ("many", true, 1000)] {
        let mut app = fixture::scene(&gpu, enabled, false);
        fixture::populate(&mut app, count, false, false);
        let world = app.world_mut();
        let mut samples = [0; 1500];
        for tick in 1..=2500 {
            world.resource_mut::<TickTime>().tick = tick;
            let region = Region::new(ALLOCATOR);
            draw(world, &gpu, &screen);
            let delta = region.change();
            if tick > 1000 {
                samples[(tick - 1001) as usize] = delta.allocations + delta.reallocations;
            }
        }
        if enabled {
            let stats = world.resource::<VfxStats>();
            assert_eq!(stats.running as usize, count);
            assert_eq!(stats.dropped, 0);
        }
        for (i, round) in samples.as_chunks_mut::<500>().0.iter_mut().enumerate() {
            round.sort_unstable();
            println!(
                "{name} {}  {} / {} / {}",
                i + 1,
                round[249],
                round[494],
                round[499]
            );
        }
    }
}
