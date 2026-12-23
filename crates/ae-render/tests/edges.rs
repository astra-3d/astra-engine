//! Edges are smooth, and nothing else changes. Pictures with 16 times the pixels know what
//! is right.

use ae_app::App;
use ae_render::*;
use ae_world::Transform;
use ae_world::glam::{Quat, Vec3};

const SIZE: [u32; 2] = [480, 270];

fn app(gpu: &Gpu, light: f32) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, gpu);
    app.insert_resource(Sun {
        color: [0.0; 3],
        ambient: [light; 3],
        ..Sun::default()
    });
    app.world_mut()
        .spawn((Camera::default(), Transform::IDENTITY));
    app
}

fn color(color: [f32; 3]) -> Material {
    let [r, g, b] = color;
    Material {
        base_color: [r, g, b, 1.0],
        ..Material::default()
    }
}

fn add(app: &mut App, size: Vec3, material: Material, place: Transform) {
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let material = scene.add_material(material);
    let mesh = scene.add_mesh(&Mesh::cuboid(size, material)).unwrap();
    app.world_mut().spawn((MeshInstance(mesh), place));
}

/// A plate before a dark wall, turned by some degrees.
fn plate(gpu: &Gpu, degrees: f32, light: f32) -> App {
    let mut app = app(gpu, light);
    let wall = color([0.05 / light, 0.1 / light, 0.2 / light]);
    let far = Transform::at(Vec3::Z * -20.0);
    add(&mut app, Vec3::new(100.0, 100.0, 1.0), wall, far);
    let place = Transform {
        rotation: Quat::from_rotation_z(degrees.to_radians()),
        ..Transform::at(Vec3::Z * -7.0)
    };
    add(&mut app, Vec3::new(4.0, 3.0, 0.1), color([1.0; 3]), place);
    app
}

fn take(app: &mut App, edges: Edges, size: [u32; 2]) -> Picture {
    app.world_mut().resource_mut::<Look>().edges = edges;
    Picture::take(app, size)
}

fn light(shown: u8) -> f32 {
    let value = f32::from(shown) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// The light of each pixel.
fn lights(picture: &Picture) -> Vec<f32> {
    picture.pixels.iter().map(|p| light(p[1])).collect()
}

/// The same with each pixel as the average of 16.
fn exact(app: &mut App) -> Vec<f32> {
    let large = take(app, Edges::Off, SIZE.map(|side| side * 4));
    let pixels = (0..SIZE[1]).flat_map(|y| (0..SIZE[0]).map(move |x| (x, y)));
    let average = |(x, y)| {
        let parts = (0..16).map(|i| light(large.at(x * 4 + i % 4, y * 4 + i / 4)[1]));
        parts.sum::<f32>() / 16.0
    };
    pixels.map(average).collect()
}

/// The noise against bands, and the rounding to the steps of the screen.
const GRAIN: f32 = 0.01;

/// Mean differences in thousandths: of the whole picture, and of its worst 16 x 16 pixels.
fn differences(a: &[f32], b: &[f32]) -> [f32; 2] {
    let tiles = SIZE.map(|side| side.div_ceil(16) as usize);
    let mut sums = vec![[0.0_f32; 2]; tiles[0] * tiles[1]];
    for (i, (a, b)) in a.iter().zip(b).enumerate() {
        let (x, y) = (i % SIZE[0] as usize, i / SIZE[0] as usize);
        let [sum, count] = &mut sums[y / 16 * tiles[0] + x / 16];
        let difference = (a - b).abs();
        *sum += if difference > GRAIN {
            difference * 1e3
        } else {
            0.0
        };
        *count += 1.0;
    }
    let all = sums.iter().map(|t| t[0]).sum::<f32>() / a.len() as f32;
    [all, sums.iter().map(|[s, n]| s / n).fold(0.0, f32::max)]
}

const ALL: [Edges; 3] = [Edges::Off, Edges::Fast, Edges::Smooth];

#[test]
fn edges_look_as_if_drawn_with_many_more_pixels() {
    let Some(gpu) = Gpu::for_test() else { return };
    // The smallest angle has lines that are too long for the fast kind.
    for (degrees, fast, smooth) in [
        (2.0, 0.7, 0.5),
        (7.0, 0.5, 0.5),
        (20.0, 0.5, 0.5),
        (40.0, 0.6, 0.6),
    ] {
        let mut app = plate(&gpu, degrees, 0.8);
        let truth = exact(&mut app);
        let all = ALL.map(|edges| differences(&lights(&take(&mut app, edges, SIZE)), &truth));
        println!("{degrees}: {all:.2?}");
        assert!(all[1][0] < all[0][0] * fast, "{degrees}: {all:?}");
        assert!(all[2][0] < all[0][0] * smooth, "{degrees}: {all:?}");
        assert!(all[2][1] < all[0][1], "{degrees}: {all:?}");
    }
}

/// A slow turn moves edges by parts of a pixel, and they must not jump.
#[test]
fn edges_do_not_crawl() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = plate(&gpu, 7.0, 0.8);
    let mut last: Option<Vec<Vec<f32>>> = None;
    let mut wrong = [0.0; 3];
    for i in 0..8 {
        let mut cameras = app.world_mut().query::<(&Camera, &mut Transform)>();
        let (_, mut place) = cameras.single_mut(app.world_mut()).unwrap();
        let turn = i as f32 * 0.0009;
        place.rotation = Quat::from_rotation_y(turn) * Quat::from_rotation_x(turn * 0.7);
        let mut now: Vec<_> = ALL
            .iter()
            .map(|&edges| lights(&take(&mut app, edges, SIZE)))
            .collect();
        now.push(exact(&mut app));
        if let Some(last) = &last {
            let change = |k: usize| -> Vec<f32> {
                now[k].iter().zip(&last[k]).map(|(a, b)| a - b).collect()
            };
            for (k, wrong) in wrong.iter_mut().enumerate() {
                *wrong += differences(&change(k), &change(3))[0];
            }
        }
        last = Some(now);
    }
    println!("{wrong:?}");
    assert!(
        wrong[1] < wrong[0] * 0.5 && wrong[2] < wrong[0] * 0.5,
        "{wrong:?}"
    );
}

/// Light far above white before something dark, as glitter on the sea.
#[test]
fn bright_light_has_smooth_edges_without_fringes() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = plate(&gpu, 12.0, 200.0);
    let truth = exact(&mut app);
    let [off, smooth] =
        [Edges::Off, Edges::Smooth].map(|edges| lights(&take(&mut app, edges, SIZE)));
    let [before, after] = [&off, &smooth].map(|picture| differences(picture, &truth)[0]);
    assert!(after < before * 0.5, "{before} {after}");
    let range = |picture: &[f32]| {
        let most = picture.iter().copied().fold(0.0, f32::max);
        [picture.iter().copied().fold(1.0, f32::min), most]
    };
    assert_eq!(range(&smooth), range(&off));
}

#[test]
fn what_is_inside_a_surface_stays_exactly_as_it_is() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu, 0.8);
    // Ripples of a few pixels, with a contrast like that of water.
    let side = 600;
    let pixels = (0..side * side).map(|i| {
        let (x, y) = ((i % side) as f32, (i / side) as f32);
        let wave = (x * 0.9 + (y * 0.31).sin() * 3.0).sin() * (y * 1.3).sin();
        let value = (150.0 + wave * 45.0) as u8;
        [value, value, value, 255]
    });
    let image = Image {
        size: [side, side],
        pixels: pixels.collect(),
        kind: ImageKind::Color,
    };
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let texture = scene.add_texture(image).unwrap();
    let ripples = Material {
        base_color_texture: Some(texture),
        ..Material::default()
    };
    let floor = Transform {
        rotation: Quat::from_rotation_x(0.6),
        ..Transform::at(Vec3::Z * -9.0)
    };
    add(&mut app, Vec3::new(20.0, 20.0, 1.0), ripples, floor);
    let off = take(&mut app, Edges::Off, SIZE);
    let steps = off.pixels.windows(2).map(|p| p[0][0].abs_diff(p[1][0]));
    assert!(steps.filter(|step| *step > 15).count() > 1_000);
    for edges in [Edges::Fast, Edges::Smooth] {
        let on = take(&mut app, edges, SIZE);
        let changed = on.pixels.iter().zip(&off.pixels).filter(|(a, b)| a != b);
        assert_eq!(changed.count(), 0, "{edges:?}");
    }
}

#[test]
fn exact_colours_stay_exact() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = plate(&gpu, 7.0, 0.8);
    let smooth = take(&mut app, Edges::Smooth, SIZE);
    assert!(smooth != take(&mut app, Edges::Off, SIZE));
    app.world_mut().resource_mut::<Look>().tone = Tone::Plain;
    let plain = take(&mut app, Edges::Smooth, SIZE);
    assert!(plain == take(&mut app, Edges::Off, SIZE));
    let mut colors = plain.pixels.clone();
    colors.sort_unstable();
    colors.dedup();
    assert_eq!(colors.len(), 2);
}

/// Stripes of one pixel stand for text.
#[test]
fn what_lies_over_the_picture_stays_sharp() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = plate(&gpu, 7.0, 0.8);
    const STRIPES: Wgsl = Wgsl {
        name: "stripes",
        source: "
            @vertex fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
                return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
            }
            @fragment fn fragment(@builtin(position) at: vec4f) -> @location(0) vec4f {
                return vec4f(vec3f(f32((u32(at.x) + u32(at.y) / 7u) % 2u)), 1.0);
            }",
    };
    let module = gpu.shader("stripes", &[STRIPES]);
    let target = Some(Picture::FORMAT.into());
    let pipeline = gpu
        .device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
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
                targets: &[target],
            }),
            multiview_mask: None,
            cache: None,
        });
    let mut graph = app.world_mut().resource_mut::<RenderGraph>();
    let screen = graph.screen();
    let draw = move |_: &_, cx: &mut PassContext<'_>| {
        let view = cx.view(screen).clone();
        let mut pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: Default::default(),
            })],
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        pass.draw(0..3, 0..1);
    };
    graph.add(Pass::new("text").writes(screen).after(TONE_PASS).run(draw));
    let picture = take(&mut app, Edges::Smooth, SIZE);
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            let value = if (x + y / 7) % 2 == 1 { 255 } else { 0 };
            assert_eq!(picture.at(x, y)[0], value, "{x} {y}");
        }
    }
}
