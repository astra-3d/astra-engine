//! Flies 150 m over mountains at 1,000 m/s for 15 s, then zooms out to 20 km and back in 3 s
//! each.
//!
//! ```sh
//! cargo bench -p ae-gem-terrain-client --bench flight
//! ```
//!
//! With `-- material` the land has the material `land.amaterial` of the example project. With
//! `-- passes` it only says how long the GPU works on each pass, which is quick.
//!
//! Frames come at 60 per second, as with a screen, so the threads that load have the time
//! that they would have in a game. The first run measures. The second reads every picture
//! and counts the pixels in which there is no ground, which would make frames slower.

use std::io::Result;
use std::time::{Duration, Instant};

use ae_gem_material_client::{MaterialGem, Materials};
use ae_gem_terrain_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem, WaitsForKinds, wgpu};

const PROJECT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../crates/ae-editor/examples/project"
);

const AREA: Area = Area {
    first: Sector::new(-2, -4),
    size: [22, 9],
};
const SIZE: [u32; 2] = [2560, 1440];
const FRAME: Duration = Duration::from_nanos(16_666_667);
const FLIGHT: f32 = 15.0;
const ZOOM: f32 = 3.0;

/// Mountains of many sizes.
struct Mountains;

impl Ground for Mountains {
    fn height(&self, x: f64, z: f64) -> f32 {
        let mut sum = 0.0;
        let (mut length, mut height) = (5_000.0, 420.0);
        for i in 0..10 {
            let turn = f64::from(i) * 1.7;
            let (a, b) = (
                x * turn.cos() + z * turn.sin(),
                z * turn.cos() - x * turn.sin(),
            );
            sum += ((a / length).sin() * (b / length * 1.3).cos()) * height;
            length *= 0.5;
            height *= 0.46;
        }
        sum as f32
    }

    fn layers(&self, x: f64, z: f64) -> [f32; 8] {
        let height = self.height(x, z);
        let rock = (height / 150.0).clamp(0.0, 1.0);
        let snow = ((height - 300.0) / 80.0).clamp(0.0, 1.0);
        [1.0 - rock, rock - snow, 0.0, snow, 0.0, 0.0, 0.0, 0.0]
    }
}

impl Source for Mountains {
    type Ground<'a> = Self;

    fn ground(&self, _: [f64; 2], _: f64) -> Result<Self> {
        Ok(Self)
    }
}

/// Where the camera is after some seconds, and where it looks. The top of the picture is a
/// little below the horizon, so there is no sky in it at any time.
fn camera(seconds: f32) -> (Position, Vec3) {
    let along = seconds.min(FLIGHT) * 1_000.0;
    let zoom = ((seconds - FLIGHT) / ZOOM).clamp(0.0, 2.0);
    let zoom = if zoom > 1.0 { 2.0 - zoom } else { zoom };
    // Even in the eye of the player: each frame multiplies the height.
    let over = 150.0 * (20_000.0_f32 / 150.0).powf(zoom);
    let corner = |sector: i32| f64::from(sector) * -1024.0 + 512.0;
    let ground = Mountains.height(
        corner(AREA.first.x) + f64::from(along),
        corner(AREA.first.z),
    );
    let start = Position::new(Sector::ORIGIN, Vec3::ZERO);
    let down = (28.0 + 32.0 * zoom).to_radians();
    let direction = Vec3::new(down.cos(), -down.sin(), 0.1);
    (start + Vec3::new(along, ground + over, 0.0), direction)
}

fn prepare(gpu: &Gpu, land: &Land) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem).add_gem(TerrainGem::new(land.clone()));
    let has_material = std::env::args().any(|argument| argument == "material");
    if has_material {
        app.add_gem(MaterialGem).insert_resource(WaitsForKinds);
    }
    Picture::set_up(&mut app, gpu);
    if has_material {
        let world = app.world_mut();
        let material = world.resource_scope(|world, mut materials: Mut<Materials>| {
            materials.open(PROJECT.as_ref());
            materials.shared(&mut world.resource_mut(), "materials/land.amaterial")
        });
        world.insert_resource(LandMaterial(Some(material)));
    }
    app.world_mut()
        .spawn((Camera::default(), Transform::IDENTITY));
    app
}

fn place(app: &mut App, seconds: f32) {
    let (position, direction) = camera(seconds);
    let world = app.world_mut();
    let mut cameras = world.query_filtered::<(&mut Sector, &mut Transform), With<Camera>>();
    let (mut sector, mut transform) = cameras.single_mut(world).unwrap();
    *sector = position.sector;
    *transform = Transform::at(position.local).looking_at(position.local + direction);
}

/// Waits until the land around the start is there.
fn settle(app: &mut App) -> Duration {
    let start = Instant::now();
    place(app, 0.0);
    loop {
        app.world_mut().run_schedule(Render);
        if app.world().resource::<Terrain>().is_settled() {
            return start.elapsed();
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn frames() -> impl Iterator<Item = f32> {
    let count = ((FLIGHT + 2.0 * ZOOM) * 60.0) as u32;
    (0..=count).map(|i| i as f32 / 60.0)
}

fn share(times: &mut [f32], part: f32) -> f32 {
    times.sort_unstable_by(f32::total_cmp);
    times[((times.len() - 1) as f32 * part) as usize]
}

fn measure(gpu: &Gpu, land: &Land) {
    let mut app = prepare(gpu, land);
    let loading = settle(&mut app);
    println!("first load: {:.0} ms", loading.as_secs_f32() * 1e3);
    let before = app.world().resource::<Terrain>().received_pages();
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("screen"),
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
    let draw = |app: &mut App| {
        let world = app.world_mut();
        world.run_schedule(Render);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        world.resource_scope(|world, mut graph: Mut<RenderGraph>| {
            graph
                .record(world, gpu, &mut encoder, &target, SIZE)
                .unwrap();
        });
        gpu.queue.submit([encoder.finish()]);
    };
    // The driver finishes its shaders when they are first used.
    let start = Instant::now();
    draw(&mut app);
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
    println!(
        "first frame: {:.0} ms, not counted below",
        start.elapsed().as_secs_f32() * 1e3
    );
    let mut samples = Vec::new();
    let mut behind = 0;
    for seconds in frames() {
        let start = Instant::now();
        place(&mut app, seconds);
        draw(&mut app);
        let cpu = start.elapsed();
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let whole = start.elapsed();
        samples.push((seconds, cpu.as_secs_f32() * 1e3, whole.as_secs_f32() * 1e3));
        behind += usize::from(!app.world().resource::<Terrain>().is_settled());
        std::thread::sleep(FRAME.saturating_sub(start.elapsed()));
    }
    println!("part       frames   CPU median  99%  longest   whole median  99%  longest");
    for (name, from, to) in [("flight", 0.0, FLIGHT), ("zoom", FLIGHT, 1e9)] {
        let part = || samples.iter().filter(|s| (from..to).contains(&s.0));
        let mut cpu: Vec<f32> = part().map(|s| s.1).collect();
        let mut whole: Vec<f32> = part().map(|s| s.2).collect();
        let [a, b, c] = [0.5, 0.99, 1.0].map(|p| share(&mut cpu, p));
        let [d, e, f] = [0.5, 0.99, 1.0].map(|p| share(&mut whole, p));
        let count = cpu.len();
        println!("{name:<8} {count:>8} {a:>12.2} {b:>4.2} {c:>8.2} {d:>14.2} {e:>4.2} {f:>8.2}");
    }
    samples.sort_unstable_by(|a, b| b.2.total_cmp(&a.2));
    let slowest = samples[..5].iter();
    let slowest: Vec<_> = slowest
        .map(|s| format!("{:.2} s: {:.1}", s.0, s.2))
        .collect();
    println!("the slowest frames: {}", slowest.join(", "));
    let terrain = app.world().resource::<Terrain>();
    println!(
        "{} pages loaded on the way; {behind} of {} frames still waited for some; {} are kept",
        terrain.received_pages() - before,
        samples.len(),
        terrain.loaded_pages(),
    );
}

/// How long the GPU works on each pass, at a few places of the way.
fn pass_times(gpu: &Gpu, land: &Land) {
    let mut app = prepare(gpu, land);
    settle(&mut app);
    if !app
        .world_mut()
        .resource_mut::<RenderGraph>()
        .time_passes(gpu)
    {
        return println!("this device cannot measure passes");
    }
    let mut all: Vec<(&str, Vec<f32>)> = Vec::new();
    for seconds in frames().step_by(12) {
        place(&mut app, seconds);
        Picture::take(&mut app, SIZE);
        let times = app.world().resource::<RenderGraph>().times(gpu);
        let end = times.iter().map(|(_, t)| t[1]).fold(0.0, f64::max);
        let whole = ("all together", [0.0, end]);
        for (name, [from, to]) in times.into_iter().chain([whole]) {
            let ms = (to - from) as f32;
            match all.iter_mut().find(|(known, _)| *known == name) {
                Some((_, list)) => list.push(ms),
                None => all.push((name, vec![ms])),
            }
        }
    }
    println!("GPU time of passes, which can overlap: median, 99%");
    for (name, times) in &mut all {
        let [median, most] = [0.5, 0.99].map(|part| share(times, part));
        println!("  {name:<14} {median:.2} ms, {most:.2} ms");
    }
}

fn count_holes(gpu: &Gpu, land: &Land) {
    let mut app = prepare(gpu, land);
    settle(&mut app);
    let (mut holes, mut frames_with) = (0, 0);
    let pictures = std::env::var("AE_BENCH_PICTURES").ok();
    for (i, seconds) in frames().enumerate() {
        let start = Instant::now();
        place(&mut app, seconds);
        let picture = Picture::take(&mut app, [SIZE[0] / 2, SIZE[1] / 2]);
        let count = picture.pixels.iter().filter(|p| p[3] == 0).count();
        holes += count;
        frames_with += u32::from(count > 0);
        if count > 0 {
            println!("  at {seconds:.2} s: {count}");
            if frames_with % 12 == 1
                && let Some(folder) = &pictures
            {
                picture.save(format!("{folder}/hole-{i}.png")).unwrap();
            }
        }
        if let Some(folder) = pictures.as_ref().filter(|_| i % 180 == 0) {
            picture.save(format!("{folder}/flight-{i}.png")).unwrap();
        }
        std::thread::sleep(FRAME.saturating_sub(start.elapsed()));
    }
    println!("holes: {holes} pixels in {frames_with} frames");
}

fn main() {
    let gpu = Gpu::headless().expect("this benchmark needs a GPU");
    println!("{} at {} x {}", gpu.summary(), SIZE[0], SIZE[1]);
    let folder = tempfile::tempdir().unwrap();
    let start = Instant::now();
    let land = cook(
        &Mountains,
        AREA,
        Scale::for_range(-900.0, 900.0),
        folder.path(),
    )
    .unwrap();
    let [width, depth] = AREA.size;
    println!(
        "cooked {width} x {depth} sectors in {:.1} s",
        start.elapsed().as_secs_f32()
    );
    let only_passes = std::env::args().any(|argument| argument == "passes");
    if !only_passes {
        measure(&gpu, &land);
    }
    pass_times(&gpu, &land);
    if !only_passes {
        count_holes(&gpu, &land);
    }
}
