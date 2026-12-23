//! Same off-screen grid and target for timing and allocation counts.
use ae_gem_vfx_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem, wgpu};

pub const SIZE: [u32; 2] = [2560, 1440];

pub fn scene(gpu: &Gpu, enabled: bool, inside: bool) -> App {
    let mut app = App::new();
    app.set_tick_rate(TickRate::new(60).unwrap())
        .add_gem(SceneGem);
    if enabled {
        let mut assets = VfxAssets::default();
        for (i, rate) in [4020, 3960, 1200].into_iter().enumerate() {
            let file = include_str!("../assets/embers.avfx")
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

    app
}

pub fn populate(app: &mut App, count: usize, inside: bool, attached: bool) {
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

pub fn target(gpu: &Gpu) -> wgpu::TextureView {
    gpu.device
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
        .create_view(&Default::default())
}
