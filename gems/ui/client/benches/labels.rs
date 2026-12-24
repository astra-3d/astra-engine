//! What an interface costs with thousands of monsters that each have a name and a health bar over
//! them, and with a usual menu.

use std::path::Path;
use std::time::Instant;

use ae_gem_ui_client::{BAR, PANEL, PLACE, TEXT, Text, UiClientGem};
use astra_engine_client::app::Render;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem, Screen, wgpu};
use astra_engine_client::scene::{CAMERA, Part, Place, SceneFile, SceneFileGem, Value, show};

const SIZE: [u32; 2] = [1920, 1080];

fn middle(mut run: impl FnMut()) -> f64 {
    let mut times: Vec<f64> = (0..60)
        .map(|_| {
            let start = Instant::now();
            run();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[30]
}

fn main() {
    let gpu = Gpu::headless().expect("a GPU");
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
    println!(
        "{:>8} {:>8} {:>10} {:>10} {:>10}",
        "names", "seen", "world ms", "pass ms", "changing"
    );
    for (count, reach) in [
        (0_u16, 0.0),
        (100, 1e4),
        (1000, 1e4),
        (10_000, 1e4),
        (10_000, 30.0),
    ] {
        let mut app = App::new();
        app.add_gem(SceneFileGem::default())
            .add_gem(SceneGem)
            .add_gem(UiClientGem);
        Picture::set_up(&mut app, &gpu);
        let mut scene = SceneFile::default();
        scene.add("Camera", None, vec![Part::new(CAMERA)]);
        for i in 0..count {
            let over = Part::new(PLACE)
                .with("on", Value::Text("Over its object".into()))
                .with("reach", Value::Number(reach));
            let name = Part::new(TEXT)
                .with("text", Value::Text(format!("Monster {i}")))
                .with("size", Value::Number(20.0));
            let id = scene.add("Name", None, vec![over.clone(), name]);
            let (x, z) = (f32::from(i % 100) - 50.0, f32::from(i / 100) + 5.0);
            scene.get_mut(id).unwrap().place = Place::at([x * z / 60.0, 0.0, -z]);
            let bar = vec![
                Part::new(PLACE).with("y", Value::Number(26.0)),
                Part::new(BAR),
            ];
            scene.add("Bar", Some(id), bar);
        }
        show(app.world_mut(), &scene, Path::new(""));
        app.world_mut().insert_resource(Screen::of(SIZE));
        app.world_mut().run_schedule(Render);
        let seen = ae_gem_ui_client::shown(app.world());
        let still = middle(|| app.world_mut().run_schedule(Render));
        let pass = middle(|| {
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            app.world_mut()
                .resource_scope(|world, mut graph: Mut<RenderGraph>| {
                    graph
                        .record(world, &gpu, &mut encoder, &view, SIZE)
                        .unwrap();
                });
            gpu.queue.submit([encoder.finish()]);
        });
        let mut texts = app.world_mut().query::<&mut Text>();
        let mut round = 0;
        let changing = middle(|| {
            round += 1;
            // One in a hundred says something else in each frame.
            for mut text in texts.iter_mut(app.world_mut()).step_by(100) {
                text.text = format!("Hit {round}");
            }
            app.world_mut().run_schedule(Render);
        });
        println!("{count:>8} {seen:>8} {still:>10.3} {pass:>10.3} {changing:>10.3}");
    }
    list(&gpu);
}

/// A list with very many rows, of which some are seen.
fn list(gpu: &Gpu) {
    for count in [100, 1000, 10_000] {
        let mut app = App::new();
        app.add_gem(SceneFileGem::default())
            .add_gem(SceneGem)
            .add_gem(UiClientGem);
        Picture::set_up(&mut app, gpu);
        let mut scene = SceneFile::default();
        let panel = Part::new(PANEL).with("scrolls", Value::Switch(true));
        let place = Part::new(PLACE).with("height", Value::Number(800.0));
        let panel = scene.add("List", None, vec![place, panel]);
        for i in 0..count {
            let text = Part::new(TEXT).with("text", Value::Text(format!("Row {i}")));
            scene.add("Row", Some(panel), vec![Part::new(PLACE), text]);
        }
        show(app.world_mut(), &scene, Path::new(""));
        app.world_mut().insert_resource(Screen::of(SIZE));
        app.world_mut().run_schedule(Render);
        let time = middle(|| app.world_mut().run_schedule(Render));
        println!("a list with {count:>6} rows: {time:.3} ms");
    }
}
