//! Clouds in reflections. With `AE_PICTURES=folder`, the pictures are written there.

use std::time::Duration;

use ae_gem_atmosphere_client::*;
use ae_gem_clouds_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    COLOR_FORMAT, COLOR_TEXTURE, Picture, SceneGem, SceneStartup, View, wgpu, wgsl,
};

const SIZE: [u32; 2] = [480, 270];
const FRAME: Duration = Duration::from_millis(16);

/// Shows the picture for reflections instead of the sky. Without it, the sky is drawn.
#[derive(Resource, Clone, Copy, Default)]
struct Mirror {
    /// Shows it as it is seen from this place, relative to the camera.
    place: Option<Vec3>,
    spread: f32,
    /// Averages this many directions on the way to `spread` instead of reading a small version.
    exact: bool,
    is_on: bool,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    corner: [f32; 4],
    across: [f32; 4],
    down: [f32; 4],
    place: [f32; 3],
    spread: f32,
    mode: u32,
    padding: [u32; 3],
}

fn add_mirror(
    mut commands: Commands,
    gpu: Res<Gpu>,
    air: Res<AirOnGpu>,
    mut graph: ResMut<RenderGraph>,
) {
    commands.init_resource::<Mirror>();
    let device = &gpu.device;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: size_of::<Uniform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let own = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &own,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    });
    let [shade, formulas, read] = AIR_WGSL;
    let module = gpu.shader("mirror", &[shade, formulas, read, wgsl!("mirror.wgsl")]);
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&air.layout), Some(&own)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vertex"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fragment"),
            compilation_options: Default::default(),
            targets: &[Some(COLOR_FORMAT.into())],
        }),
        multiview_mask: None,
        cache: None,
    });
    let color = graph.find(COLOR_TEXTURE).expect("the scene has it");
    graph.add(
        Pass::new("mirror")
            .after("clouds")
            .writes(color)
            .run(move |world, cx| {
                let mirror = world.resource::<Mirror>();
                let Some(view) = View::of_frame(world, cx.size).filter(|_| mirror.is_on) else {
                    return;
                };
                let rays = view.rays();
                let wide = |v: Vec3| v.extend(0.0).to_array();
                let values = Uniform {
                    corner: wide(rays.corner),
                    across: wide(rays.across),
                    down: wide(rays.down),
                    place: mirror.place.unwrap_or_default().to_array(),
                    spread: mirror.spread,
                    mode: u32::from(mirror.place.is_some()) + 2 * u32::from(mirror.exact),
                    padding: [0; 3],
                };
                let bytes = bytemuck::bytes_of(&values);
                cx.gpu.queue.write_buffer(&buffer, 0, bytes);
                let target = cx.view(color).clone();
                let mut pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: Default::default(),
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, &world.resource::<AirOnGpu>().group, &[]);
                pass.set_bind_group(1, &group, &[]);
                pass.draw(0..3, 0..1);
            }),
    );
}

fn app(gpu: &Gpu, clouds: Option<Clouds>, hour: f32) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem).add_gem(AtmosphereGem).add_systems(
        RenderStartup,
        add_mirror.after(AirStartup).after(SceneStartup),
    );
    if let Some(clouds) = clouds {
        app.add_gem(CloudGem::default()).insert_resource(clouds);
    }
    Picture::set_up(&mut app, gpu);
    app.world_mut().resource_mut::<Sun>().direction = sun_direction(hour, 45.0, 10.0);
    {
        let mut air = app.world_mut().resource_mut::<Atmosphere>();
        air.haze = 2.0;
        // So that pictures from under and over the clouds can be compared.
        air.adapt = 0.0;
    }
    app.world_mut()
        .spawn((Camera::default(), Transform::at(Vec3::Y * 2.0)));
    app.run_ticks(1).unwrap();
    app
}

fn take(app: &mut App, name: &str) -> Picture {
    app.frame(FRAME);
    let picture = Picture::take(app, SIZE);
    if let Ok(folder) = std::env::var("AE_PICTURES") {
        picture.save(format!("{folder}/{name}.png")).unwrap();
    }
    picture
}

fn place(app: &mut App, change: impl Fn(&mut Transform)) {
    let world = app.world_mut();
    let mut cameras = world.query_filtered::<&mut Transform, With<Camera>>();
    change(&mut cameras.single_mut(world).unwrap());
}

/// Averages of squares of pixels.
fn tiles(picture: &Picture, side: u32) -> Vec<Vec3> {
    let [across, down] = SIZE.map(|n| n / side);
    (0..across * down)
        .map(|tile| {
            let [x, y] = [tile % across, tile / across].map(|n| n * side);
            (0..side * side)
                .map(|n| picture.at(x + n % side, y + n / side))
                .map(|[r, g, b, _]| Vec3::new(r.into(), g.into(), b.into()))
                .sum::<Vec3>()
                / (side * side) as f32
        })
        .collect()
}

/// The mean and the worst difference between tiles.
fn difference(a: &Picture, b: &Picture, side: u32) -> [f32; 2] {
    let (a, b) = (tiles(a, side), tiles(b, side));
    let all: Vec<f32> = a
        .iter()
        .zip(&b)
        .map(|(a, b)| (*a - *b).abs().max_element())
        .collect();
    let mean = all.iter().sum::<f32>() / all.len() as f32;
    [mean, all.into_iter().fold(0.0, f32::max)]
}

#[test]
fn a_mirror_shows_the_sky_that_is_drawn() {
    let Some(gpu) = Gpu::for_test() else { return };
    let clear = Clouds {
        coverage: 0.0,
        high: HighClouds::NONE,
        ..Clouds::CLEAR
    };
    let weathers = [
        ("clear", clear),
        ("cumulus", Clouds::CUMULUS),
        ("nimbostratus", Clouds::NIMBOSTRATUS),
        ("storm", Clouds::CUMULONIMBUS),
        ("cirrus", Clouds::CLEAR.under(HighClouds::CIRRUS)),
        ("altocumulus", Clouds::CLEAR.under(HighClouds::ALTOCUMULUS)),
    ];
    for (name, clouds) in weathers {
        for hour in [12.0, 17.6] {
            let mut app = app(&gpu, Some(clouds), hour);
            for (at, around, up) in [("low", 1.0, 0.42), ("high", 4.0, 1.1), ("sun", 1.9, 0.42)] {
                place(&mut app, |place| {
                    place.rotation = Quat::from_rotation_y(around) * Quat::from_rotation_x(up);
                });
                app.insert_resource(Mirror::default());
                for _ in 0..24 {
                    take(&mut app, "warm");
                }
                let drawn = take(&mut app, &format!("{name}-{hour}-{at}-drawn"));
                app.insert_resource(Mirror {
                    is_on: true,
                    ..Default::default()
                });
                let mirrored = take(&mut app, &format!("{name}-{hour}-{at}-mirrored"));
                let [mean, worst] = difference(&drawn, &mirrored, 30);
                println!("{name} {hour} {at}: {mean:.2} {worst:.2}");
                assert!(mean < 3.0 && worst < 26.0, "{name}: {mean} {worst}");
            }
        }
    }
}

#[test]
fn blurred_versions_are_averages() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu, Some(Clouds::CUMULUS), 12.0);
    // Over the horizon, and overhead.
    for (at, around, up) in [
        ("low", 1.0, 0.36),
        ("across", 0.8, 0.36),
        ("high", 4.0, 1.2),
    ] {
        place(&mut app, |place| {
            place.rotation = Quat::from_rotation_y(around) * Quat::from_rotation_x(up);
        });
        for spread in [0.03, 0.1, 0.25] {
            let [small, exact] = [false, true].map(|exact| {
                app.insert_resource(Mirror {
                    is_on: true,
                    spread,
                    exact,
                    ..Default::default()
                });
                take(&mut app, &format!("blurred-{at}-{spread}-{exact}"))
            });
            let [mean, worst] = difference(&small, &exact, 6);
            println!("blurred {at} {spread}: {mean:.2} {worst:.2}");
            assert!(mean < 6.0 && worst < 36.0, "{mean} {worst}");
        }
    }
}

/// Flies this many metres in each frame. Returns the picture for reflections in all of them.
fn fly(gpu: &Gpu, quality: CloudQuality, clouds: Clouds, step: f32) -> Vec<Picture> {
    let mut app = app(gpu, Some(clouds), 12.0);
    app.insert_resource(quality);
    app.insert_resource(Mirror {
        is_on: true,
        ..Default::default()
    });
    place(&mut app, |place| {
        *place = Transform::at(Vec3::Y * 300.0);
        place.rotation = Quat::from_rotation_y(1.0) * Quat::from_rotation_x(0.6);
    });
    (0..80)
        .map(|i| {
            place(&mut app, |place| {
                // All within one sector.
                place.translation.x = (i as f32 - 40.0) * step * 0.7;
                place.translation.z = (i as f32 - 40.0) * step * 0.7;
                place.translation.y = 300.0 + i as f32 * step * 0.12;
            });
            take(&mut app, &format!("fly-{quality:?}-{i}"))
        })
        .collect()
}

#[test]
fn nothing_jumps_or_lags_in_flight() {
    let Some(gpu) = Gpu::for_test() else { return };
    // Standing still, so that only the wind moves clouds, and flying at 1,000 m/s.
    let cases = [
        (Clouds::CUMULUS, 0.0, [1.0, 8.0]),
        (Clouds::CUMULUS, 16.0, [4.0, 65.0]),
        (Clouds::CUMULONIMBUS, 0.0, [1.5, 12.0]),
        (Clouds::CUMULONIMBUS, 16.0, [10.0, 90.0]),
    ];
    for (clouds, step, [most, worst]) in cases {
        // In films, every frame gets a whole new picture.
        let [flown, exact] = [CloudQuality::High, CloudQuality::Film]
            .map(|quality| fly(&gpu, quality, clouds, step));
        let lag = flown.iter().zip(&exact).map(|(a, b)| difference(a, b, 16));
        let lag = lag.fold([0.0_f32; 2], |a, b| [a[0].max(b[0]), a[1].max(b[1])]);
        // How far a tile is from the middle between the frames before and after, at worst.
        let jump = |all: &[Picture]| {
            let all: Vec<_> = all.iter().map(|picture| tiles(picture, 16)).collect();
            all.windows(3)
                .flat_map(|w| {
                    (0..w[0].len())
                        .map(|i| (w[1][i] - (w[0][i] + w[2][i]) * 0.5).abs().max_element())
                })
                .fold(0.0, f32::max)
        };
        let [jumps, usual] = [&flown, &exact].map(|all| jump(all));
        println!("{step} m: lag {lag:?}, jumps {jumps}, for whole pictures {usual}");
        assert!(lag[0] < most && lag[1] < worst, "{lag:?}");
        // Whole pictures do not jump either, but clouds come and go behind others.
        assert!(jumps < usual * 1.2 + 0.5, "{jumps} {usual}");
    }
}

#[test]
fn without_a_change_there_is_no_work() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu, Some(Clouds::BROKEN), 12.0);
    app.insert_resource(Mirror {
        is_on: true,
        ..Default::default()
    });
    app.world_mut()
        .resource_mut::<RenderGraph>()
        .time_passes(&gpu);
    let still = |app: &mut App| {
        app.frame(Duration::ZERO);
        let picture = Picture::take(app, SIZE);
        let times = app.world().resource::<RenderGraph>().times(&gpu);
        let has_worked = times.iter().any(|(name, _)| *name == "cloud reflection");
        (picture, has_worked)
    };
    for _ in 0..20 {
        take(&mut app, "still");
    }
    // The picture that was begun is finished, then one of now, and that is shown.
    for _ in 0..120 {
        still(&mut app);
    }
    let (first, _) = still(&mut app);
    let (second, has_worked) = still(&mut app);
    assert!(!has_worked);
    assert!(first.pixels == second.pixels);
    app.frame(FRAME);
    Picture::take(&mut app, SIZE);
    let times = app.world().resource::<RenderGraph>().times(&gpu);
    assert!(times.iter().any(|(name, _)| *name == "cloud reflection"));
}

#[test]
fn water_far_below_sees_the_same_clouds() {
    let Some(gpu) = Gpu::for_test() else { return };
    // Water at the same place, from close by and from high above, and other water.
    let look = |height: f32, beside: f32| {
        let mut app = app(&gpu, Some(Clouds::CUMULUS), 12.0);
        place(&mut app, |place| {
            *place = Transform::at(Vec3::Y * height);
            place.rotation = Quat::from_rotation_y(1.0) * Quat::from_rotation_x(1.2);
        });
        app.insert_resource(Mirror {
            is_on: true,
            place: Some(Vec3::new(beside, -height, 0.0)),
            spread: 0.2,
            ..Default::default()
        });
        for _ in 0..3 {
            take(&mut app, "below");
        }
        take(&mut app, &format!("below-{height}-{beside}"))
    };
    let near = look(2.0, 0.0);
    let [other, _] = difference(&near, &look(2.0, 4_000.0), 16);
    for (height, most) in [(300.0, 0.2), (3_000.0, 0.45), (20_000.0, 0.6)] {
        let [mean, worst] = difference(&near, &look(height, 0.0), 16);
        println!("below {height}: {mean:.2} {worst:.2}, other water {other:.2}");
        assert!(mean < other * most, "{height}: {mean} {other}");
    }
}
