//! Drives through a meadow with 20 m/s for 10 s: ferns up to 150 m, and boulders up to 400 m.
//!
//! ```sh
//! cargo bench -p ae-gem-vegetation-client --bench meadow
//! ```
//!
//! Frames come at 60 per second, as with a screen, so that the threads have the time that they
//! would have in a game. A frame is measured from its beginning until the GPU is done with it.

use std::time::{Duration, Instant};

use ae_gem_terrain_client::{Area, Land, Scale, Terrain, TerrainGem};
use ae_gem_vegetation_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem, wgpu};

const PROJECT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../crates/ae-editor/examples/project/models"
);
const SIZE: [u32; 2] = [2560, 1440];
const FRAME: Duration = Duration::from_nanos(16_666_667);

fn kind(id: u8, model: &str, density: f32, reach: f32) -> PlantKind {
    PlantKind {
        id,
        models: vec![format!("{PROJECT}/{model}")],
        density,
        reach,
        gap: 0.2,
        grows: true,
        ..PlantKind::default()
    }
}

fn main() {
    let Some(gpu) = Gpu::for_test() else { return };
    println!("{}", gpu.adapter.get_info().name);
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
    for (name, density) in [("no plants", 0.0), ("thin", 20.0), ("dense", 200.0)] {
        let folder = tempfile::tempdir().unwrap();
        let area = Area {
            first: Sector::ORIGIN,
            size: [1, 1],
        };
        let scale = Scale::for_range(-100.0, 400.0);
        let land = Land::create(folder.path().join("land"), scale, area).unwrap();
        let kinds = if density > 0.0 {
            vec![
                kind(0, "fern.glb", density, 150.0),
                kind(1, "boulder.glb", density / 40.0, 400.0),
            ]
        } else {
            vec![]
        };
        let garden = Garden::create(folder.path().join("plants"), kinds).unwrap();
        let mut app = App::new();
        app.add_gem(SceneGem)
            .add_gem(TerrainGem::new(land))
            .add_gem(VegetationGem::new(garden));
        Picture::set_up(&mut app, &gpu);
        app.insert_resource(astra_engine_client::render::Screen {
            size: SIZE,
            has_overlay: false,
        });
        let camera = app
            .world_mut()
            .spawn((Camera::default(), Transform::IDENTITY, Sector::ORIGIN))
            .id();
        let place = |app: &mut App, seconds: f32| {
            let at = Vec3::new(-100.0 + seconds * 20.0, 2.0, 0.0);
            let look = Transform::at(at).looking_at(at + Vec3::new(1.0, -0.1, 0.3));
            *app.world_mut().get_mut::<Transform>(camera).unwrap() = look;
        };
        let draw = |app: &mut App| {
            let start = Instant::now();
            let world = app.world_mut();
            world.run_schedule(Render);
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            world.resource_scope(|world, mut graph: Mut<RenderGraph>| {
                let done = graph.record(world, &gpu, &mut encoder, &target, SIZE);
                done.unwrap();
            });
            gpu.queue.submit([encoder.finish()]);
            let ours = start.elapsed();
            let wait = wgpu::PollType::wait_indefinitely();
            gpu.device.poll(wait).unwrap();
            [ours, start.elapsed()]
        };
        place(&mut app, 0.0);
        let start = Instant::now();
        loop {
            draw(&mut app);
            let world = app.world();
            if world.resource::<Vegetation>().is_settled()
                && world.resource::<Terrain>().is_settled()
            {
                break;
            }
        }
        let came = start.elapsed();
        for _ in 0..5 {
            draw(&mut app);
        }
        let mut times: [Vec<f32>; 2] = Default::default();
        for i in 0..600_u16 {
            let start = Instant::now();
            place(&mut app, f32::from(i) / 60.0);
            for (all, time) in times.iter_mut().zip(draw(&mut app)) {
                all.push(time.as_secs_f32() * 1e3);
            }
            std::thread::sleep(FRAME.saturating_sub(start.elapsed()));
        }
        let count = app.world().resource::<Vegetation>().count();
        let [ours, all] = times.map(|mut times| {
            times.sort_by(f32::total_cmp);
            [0.5, 0.99, 1.0].map(|part: f32| times[((part * 599.0) as usize).min(599)])
        });
        if let Ok(folder) = std::env::var("AE_TEST_PICTURES") {
            let picture = Picture::take(&mut app, SIZE);
            picture.save(format!("{folder}/{name}.png")).unwrap();
        }
        println!(
            "{name}: {count} plants, there after {:.0} ms. Whole frame {:.1} ms, 99% below {:.1}, \
             longest {:.1}. Of that the CPU {:.2} ms, 99% below {:.2}, longest {:.2}",
            came.as_secs_f32() * 1e3,
            all[0],
            all[1],
            all[2],
            ours[0],
            ours[1],
            ours[2]
        );
    }
}
