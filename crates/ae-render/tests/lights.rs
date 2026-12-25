//! Lamps light what they should, however they are found, and nothing flickers.

use std::time::Duration;

use ae_app::{App, FixedUpdate};
use ae_ecs::prelude::*;
use ae_render::*;
use ae_world::glam::{Quat, Vec3, Vec4};
use ae_world::{SECTOR_SIZE, Sector, Transform};

/// Numbers from 0 to 1 that look irregular.
struct Dice(u32);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(0x915F_77F5).wrapping_add(0x9E37_79B9);
        let x = self.0 ^ (self.0 >> 15);
        (x.wrapping_mul(0x85EB_CA6B) >> 8) as f32 / (1 << 24) as f32
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.roll()
    }

    /// In a box around the origin.
    fn within(&mut self, half: Vec3) -> Vec3 {
        let sides = [half.x, half.y, half.z].map(|side| self.between(-side, side));
        Vec3::from(sides)
    }
}

fn app(gpu: &Gpu) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, gpu);
    // Exact colours, and only the light of lamps.
    app.insert_resource(Look {
        tone: Tone::Plain,
        ..Look::default()
    });
    app.insert_resource(Sun {
        color: [0.0; 3],
        ambient: [0.0; 3],
        ..Sun::default()
    });
    app
}

/// A box, white by default.
fn cuboid(app: &mut App, size: Vec3, material: Material) -> MeshInstance {
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let material = scene.add_material(material);
    MeshInstance(scene.add_mesh(&Mesh::cuboid(size, material)).unwrap())
}

fn decode(value: u8) -> f32 {
    let value = f32::from(value) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

const DULL: Material = Material {
    base_color: [0.5, 0.5, 0.5, 1.0],
    base_color_texture: None,
    roughness: 1.0,
    metallic: 0.0,
    roughness_metallic_texture: None,
    normal_texture: None,
    normal_strength: 1.0,
    kind: ae_render::KindId::PLAIN,
};

/// The model of `light.wgsl` once more, for gray that is not metal.
fn by_hand(normal: Vec3, eye: Vec3, light: Vec3, color: f32, roughness: f32) -> f32 {
    let half = (eye + light).normalize();
    let (n_light, n_eye) = (normal.dot(light), normal.dot(eye));
    let a = roughness * roughness;
    let spread = normal.dot(half).powi(2) * (a * a - 1.0) + 1.0;
    let k = a / 2.0;
    let hidden = |cosine: f32| cosine / (cosine * (1.0 - k) + k);
    let fresnel = 0.04 + 0.96 * (1.0 - eye.dot(half)).powi(5);
    let shine = a * a / (spread * spread) * hidden(n_light) * hidden(n_eye) * fresnel
        / (4.0 * n_light * n_eye);
    ((1.0 - fresnel) * color + shine) * n_light
}

#[test]
fn a_surface_under_one_lamp_is_as_bright_as_calculated() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu);
    let floor = cuboid(&mut app, Vec3::new(100.0, 1.0, 100.0), DULL);
    let world = app.world_mut();
    world.spawn((floor, Transform::at(Vec3::Y * -0.5)));
    let eye = Vec3::new(0.0, 20.0, 0.0);
    let camera = Camera::default();
    let place = Transform::at(eye).looking_at(Vec3::NEG_Z * 0.001);
    world.spawn((camera, place));
    let lamp = Vec3::new(2.0, 4.0, 1.0);
    let light = PointLight {
        color: [1.0, 0.5, 0.25],
        strength: 12.0,
        range: 9.0,
        radius: 0.01,
    };
    let entity = world.spawn((light, Transform::at(lamp))).id();
    let size = [200, 200];
    let picture = Picture::take(&mut app, size);
    assert_eq!(app.world().resource::<LocalLights>().count(), 1);
    let mut lit = 0;
    let mut compare = |picture: &Picture, cone: &dyn Fn(Vec3) -> f32| {
        for (x, y) in (0..200)
            .step_by(9)
            .flat_map(|x| (0..200).step_by(9).map(move |y| (x, y)))
        {
            let ray = place.rotation * camera.ray(size, [x as f32 + 0.5, y as f32 + 0.5]);
            let on_floor = eye + ray * (eye.y / -ray.y);
            let way = lamp - on_floor;
            let far = way.length();
            // Inverse square, and smoothly to 0 at the end of the range.
            let end = (1.0 - (far / light.range).powi(4)).max(0.0).powi(2);
            let bright = by_hand(Vec3::Y, -ray, way / far, 0.5, 1.0);
            let expected = 12.0 * end / (far * far) * bright * cone(way / far);
            let shown = picture.at(x, y);
            for (value, part) in shown.into_iter().zip(light.color) {
                let expected = expected * part;
                let off = (decode(value) - expected).abs();
                assert!(off < 0.005 + 0.01 * expected, "{x} {y}: {value} {expected}");
            }
            lit += u32::from(shown[2] > 40);
            if far > light.range {
                assert_eq!(shown[..3], [0; 3]);
            }
        }
    };
    compare(&picture, &|_| 1.0);

    // The same as a cone that leans.
    let ahead = Vec3::new(-1.0, -2.0, 0.0).normalize();
    let spot = SpotLight {
        color: light.color,
        strength: light.strength,
        range: light.range,
        radius: light.radius,
        inner: 0.2,
        outer: 0.5,
    };
    app.world_mut().despawn(entity);
    app.world_mut()
        .spawn((spot, Transform::at(lamp).looking_at(lamp + ahead)));
    let picture = Picture::take(&mut app, size);
    compare(&picture, &|toward| {
        let (inner, outer) = (0.2_f32.cos(), 0.5_f32.cos());
        let part = (-toward.dot(ahead) - outer) / (inner - outer);
        part.clamp(0.0, 1.0).powi(2)
    });
    assert!(lit > 100, "{lit}");
}

/// Places in the picture, and what the lamps send from there, found in both ways.
const COMPARE: Wgsl = Wgsl {
    name: "compare",
    source: "
struct Point { place: vec3f, roughness: f32, normal: vec3f, metallic: f32 }
struct Found { quick: vec3f, listed: u32, all: vec3f, walked: f32 }
@group(0) @binding(0) var<storage, read> points: array<Point>;
@group(0) @binding(1) var<storage, read_write> found: array<Found>;

@compute @workgroup_size(64)
fn compare(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&points) { return; }
    let point = points[id.x];
    let eye = -normalize(point.place);
    let color = vec3f(0.6, 0.5, 0.4);
    let quick = reflect_lights(point.place, point.normal, eye, color, point.roughness, point.metallic);
    let skin = skin_of(point.normal, eye, color, point.roughness, point.metallic);
    let grain = light_grain(point.place, point.normal, eye, skin);
    var all = vec3f(0.0);
    // The light that arrives, for the other way to use the lamps.
    var arrives = 0.0;
    for (var i = 0u; i < local_lights.count; i++) {
        all += reflect_light(i, point.place, point.normal, eye, skin, grain);
        arrives += light_here(i, point.place).color.g;
    }
    var walked = 0.0;
    var listed = 0u;
    var walk = lights_at(point.place);
    for (var i = next_light(&walk); i != NO_LIGHT; i = next_light(&walk)) {
        walked += light_here(i, point.place).color.g;
        listed++;
    }
    found[id.x] = Found(quick, listed, all, abs(walked - arrives) / max(arrives, 1e-3));
}",
};

/// Runs it with the lamps of the last picture. Returns the largest difference, relative to the
/// light, how many places have light, and how many lamps were looked at on average.
fn compare(app: &App, gpu: &Gpu, points: &[[Vec4; 2]]) -> (f32, usize, f32) {
    let lights = app.world().resource::<LocalLights>();
    let module = gpu.shader("compare", &[LIGHT_WGSL, LIGHTS_WGSL, COMPARE]);
    let entry = |binding, read_only| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let layout = gpu
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[entry(0, true), entry(1, false)],
        });
    let groups = [Some(&layout), None, None, Some(lights.layout())];
    let pipeline_layout = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
    let pipeline = gpu
        .device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("compare"),
            compilation_options: Default::default(),
            cache: None,
        });
    use wgpu::BufferUsages as Usage;
    let size = size_of_val(points) as u64;
    let buffer = |usage| {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let input = buffer(Usage::STORAGE | Usage::COPY_DST);
    let output = buffer(Usage::STORAGE | Usage::COPY_SRC);
    let copy = buffer(Usage::MAP_READ | Usage::COPY_DST);
    let bytes: Vec<u8> = points
        .iter()
        .flatten()
        .flat_map(|v| v.to_array())
        .flat_map(f32::to_ne_bytes)
        .collect();
    gpu.queue.write_buffer(&input, 0, &bytes);
    let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &layout,
        entries: &[(0, &input), (1, &output)].map(|(binding, buffer)| wgpu::BindGroupEntry {
            binding,
            resource: buffer.as_entire_binding(),
        }),
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    let mut pass = encoder.begin_compute_pass(&Default::default());
    pass.set_pipeline(&pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.set_bind_group(LocalLights::GROUP, lights.group(), &[]);
    pass.dispatch_workgroups((points.len() as u32).div_ceil(64), 1, 1);
    drop(pass);
    encoder.copy_buffer_to_buffer(&output, 0, &copy, 0, None);
    gpu.queue.submit([encoder.finish()]);
    let words: Vec<[u8; 4]> = gpu.read(&copy).as_chunks::<4>().0.to_vec();
    let (mut worst, mut lit, mut listed) = (0.0_f32, 0, 0.0);
    for found in words.as_chunks::<8>().0 {
        let value = |i: usize| f32::from_ne_bytes(found[i]);
        let all = Vec3::new(value(4), value(5), value(6));
        let quick = Vec3::new(value(0), value(1), value(2));
        assert!(quick.is_finite() && all.is_finite());
        let bright = all.max_element();
        worst = worst.max((quick - all).abs().max_element() / bright.max(1e-3));
        worst = worst.max(value(7));
        lit += usize::from(bright > 1e-3);
        listed += u32::from_ne_bytes(found[3]) as f32;
    }
    (worst, lit, listed / points.len() as f32)
}

/// How bright a surface is that is seen from where the sun shines, or from very close to there.
const FROM_THE_SUN: Wgsl = Wgsl {
    name: "from the sun",
    source: "
@group(0) @binding(0) var<storage, read_write> found: array<vec4f>;

@compute @workgroup_size(64)
fn look(@builtin(global_invocation_id) id: vec3u) {
    let turn = f32(id.x) * 2.399963;
    let up = 0.02 + 0.98 * (f32(id.x) + 0.5) / f32(arrayLength(&found));
    let side = sqrt(1.0 - up * up);
    let sun = normalize(vec3f(side * cos(turn), up, side * sin(turn)));
    let near = vec3f(f32(id.x % 3u), f32(id.x / 3u % 3u), f32(id.x / 9u % 3u)) - 1.0;
    let eye = normalize(sun * 1100.0 + near * 1e-4);
    let light = reflect_sun(vec3f(0.0, 1.0, 0.0), eye, sun, vec3f(0.5), 1.0, 0.0);
    // The base of the power, for the message.
    found[id.x] = vec4f(light, 1.0 - dot(eye, normalize(sun + eye)));
}",
};

#[test]
fn the_sun_behind_the_camera_leaves_no_black_pixel() {
    let Some(gpu) = Gpu::for_test() else { return };
    const COUNT: u32 = 1 << 16;
    let module = gpu.shader("from the sun", &[LIGHT_WGSL, FROM_THE_SUN]);
    let pipeline = gpu
        .device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("look"),
            compilation_options: Default::default(),
            cache: None,
        });
    use wgpu::BufferUsages as Usage;
    let buffer = |usage| {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(COUNT) * 16,
            usage,
            mapped_at_creation: false,
        })
    };
    let output = buffer(Usage::STORAGE | Usage::COPY_SRC);
    let copy = buffer(Usage::MAP_READ | Usage::COPY_DST);
    let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: output.as_entire_binding(),
        }],
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    let mut pass = encoder.begin_compute_pass(&Default::default());
    pass.set_pipeline(&pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(COUNT.div_ceil(64), 1, 1);
    drop(pass);
    encoder.copy_buffer_to_buffer(&output, 0, &copy, 0, None);
    gpu.queue.submit([encoder.finish()]);
    let bytes = gpu.read(&copy);
    let values = bytes.as_chunks::<4>().0.iter();
    let values: Vec<f32> = values.map(|b| f32::from_ne_bytes(*b)).collect();
    let mut below = 0;
    for (i, [r, g, b, base]) in values.as_chunks::<4>().0.iter().enumerate() {
        below += u32::from(*base < 0.0);
        let up = 0.02 + 0.98 * (i as f32 + 0.5) / COUNT as f32;
        // Dull light, and a little shine that is at most 0.04 divided by 4 times the height.
        for light in [r, g, b] {
            assert!(
                *light > 0.47 * up && *light < 0.5 * up + 0.05,
                "{i}: {light} at {up}"
            );
        }
    }
    println!("rounded below 0 at {below} of {COUNT}");
    assert!(below > 0, "this does not test what it should");
}

/// Fills a box around a place with lamps.
fn scatter(app: &mut App, sector: Sector, half: Vec3, count: u32, ranges: [f32; 2]) {
    let mut dice = Dice(count);
    for i in 0..count {
        let place = Transform::at(dice.within(half));
        let range = dice.between(ranges[0], ranges[1]);
        let strength = dice.between(0.5, 5.0) * range;
        if i % 3 == 0 {
            let light = SpotLight {
                strength,
                range,
                outer: dice.between(0.2, 1.5),
                ..SpotLight::default()
            };
            let ahead = dice.within(Vec3::ONE);
            let place = place.looking_at(place.translation + ahead);
            app.world_mut().spawn((sector, place, light));
        } else {
            let light = PointLight {
                strength,
                range,
                ..PointLight::default()
            };
            app.world_mut().spawn((sector, place, light));
        }
    }
}

const WIDE: [u32; 2] = [640, 360];

/// Places all over the picture up to `far` metres away: anywhere, and at the borders of its 48
/// by 27 parts.
fn places(camera: &Camera, transform: &Transform, [near, far]: [f32; 2]) -> Vec<[Vec4; 2]> {
    let mut dice = Dice(7);
    (0..90_000)
        .map(|i| {
            let mut pixel = [dice.roll() * 640.0, dice.roll() * 360.0];
            if i % 2 == 0 {
                let axis = i / 2 % 2;
                let parts = [48.0, 27.0][axis];
                let part = (dice.roll() * parts).round() / parts;
                let side = WIDE[axis] as f32;
                // On the border, and a tiny bit to both sides.
                let off = [0.0, 1e-4, -1e-4][i % 3];
                pixel[axis] = (part * side + off).clamp(0.0, side);
            }
            let ray = transform.rotation * camera.ray(WIDE, pixel);
            // Half of them from as near as possible, and half where the lamps are.
            let away = if i % 4 < 2 {
                dice.between(camera.near.ln() + 0.5, far.ln()).exp()
            } else {
                dice.between(near, far)
            };
            let normal = dice.within(Vec3::ONE).normalize_or(Vec3::Y);
            let normal = if i % 3 == 0 {
                // Seen almost from the side, where the light is stretched the most.
                let side = normal.reject_from(ray).normalize_or(Vec3::Y);
                (side - ray * dice.between(-7.0, -2.0).exp()).normalize()
            } else if normal.dot(ray) > 0.0 {
                -normal
            } else {
                normal
            };
            [
                (ray * away).extend(dice.between(0.05, 1.0)),
                normal.extend(dice.roll().round()),
            ]
        })
        .collect()
}

#[test]
fn clusters_find_every_lamp_that_reaches_a_place() {
    let Some(gpu) = Gpu::for_test() else { return };
    let flat = Vec3::new(1.0, 0.0, 1.0);
    // Where the lamps are, how many, their ranges, and from where one looks to where.
    let scenes = [
        // Between them.
        (
            Vec3::new(60.0, 10.0, 60.0),
            300,
            [5.0, 25.0],
            Vec3::ZERO,
            Vec3::new(1.0, -0.1, 0.3),
        ),
        // At eye level over level ground, to the horizon.
        (
            flat * 400.0 + Vec3::Y * 4.0,
            500,
            [10.0, 40.0],
            Vec3::new(-300.0, 1.8, 0.0),
            Vec3::X,
        ),
        // Straight down from a height.
        (
            flat * 300.0 + Vec3::Y * 30.0,
            400,
            [20.0, 60.0],
            Vec3::Y * 700.0,
            Vec3::new(0.001, -1.0, 0.0),
        ),
        // From 20 km, lamps that reach far.
        (
            flat * 7_000.0 + Vec3::Y * 500.0,
            200,
            [300.0, 3_000.0],
            Vec3::Y * 20_000.0,
            Vec3::new(0.1, -1.0, 0.1),
        ),
        // A few enormous ones around the camera.
        (
            Vec3::splat(100.0),
            40,
            [500.0, 5_000.0],
            Vec3::ZERO,
            Vec3::new(0.2, 0.9, -1.0),
        ),
    ];
    // A million kilometres away it has to be the same.
    for sector in [Sector::ORIGIN, Sector::new(976_563, -976_563)] {
        for (i, (half, count, ranges, eye, ahead)) in scenes.into_iter().enumerate() {
            let mut app = app(&gpu);
            scatter(&mut app, sector, half, count, ranges);
            // The camera is in the next sector, so the ways to the lamps lead over a border.
            let next = Sector::new(sector.x + 1, sector.z);
            let from = eye - Vec3::X * SECTOR_SIZE;
            let transform = Transform::at(from).looking_at(from + ahead);
            let camera = Camera::default();
            app.world_mut().spawn((next, transform, camera));
            Picture::take(&mut app, WIDE);
            let around = half.length().min(eye.length() * 0.5) + ranges[1];
            let near = (eye.length() - around).max(1.0);
            let far = eye.length() + around + 100.0;
            let points = places(&camera, &transform, [near, far]);
            let (worst, lit, listed) = compare(&app, &gpu, &points);
            let seen = app.world().resource::<LocalLights>().count();
            println!("scene {i}: {seen} lamps, {listed:.1} at a place, {lit} lit, {worst} off");
            assert!(lit > 400 && seen > 30, "{i}: {lit} {seen}");
            assert!(worst < 2e-3, "{i}: {worst}");
        }
    }
}

#[test]
fn lamps_and_the_sun_shine_alike() {
    let Some(gpu) = Gpu::for_test() else { return };
    let glossy = Material {
        base_color: [0.7, 0.4, 0.2, 1.0],
        roughness: 0.35,
        metallic: 1.0,
        ..Material::default()
    };
    let direction = Vec3::new(0.5, 1.0, 0.2).normalize();
    let shown = |as_lamp: bool| {
        let mut app = app(&gpu);
        let floor = cuboid(&mut app, Vec3::new(4.0, 1.0, 4.0), glossy);
        app.world_mut()
            .spawn((floor, Transform::at(Vec3::Y * -0.5)));
        let eye = Vec3::new(-2.0, 4.0, -1.0);
        app.world_mut()
            .spawn((Camera::default(), Transform::at(eye).looking_at(Vec3::ZERO)));
        if as_lamp {
            // So far away that its light comes from one direction everywhere.
            let light = PointLight {
                color: [1.0; 3],
                strength: 0.3 * 2_000.0 * 2_000.0,
                range: 1e5,
                radius: 0.001,
            };
            app.world_mut()
                .spawn((light, Transform::at(direction * 2_000.0)));
        } else {
            let mut sun = app.world_mut().resource_mut::<Sun>();
            sun.color = [0.3; 3];
            sun.direction = direction;
        }
        Picture::take(&mut app, [200, 200])
    };
    let (lamp, sun) = (shown(true), shown(false));
    let off = |a: &[u8; 4], b: &[u8; 4]| (0..3).map(|i| a[i].abs_diff(b[i])).max();
    let worst = lamp.pixels.iter().zip(&sun.pixels).map(|(a, b)| off(a, b));
    assert!(worst.max().unwrap().unwrap() <= 2);
    assert!(sun.pixels.iter().any(|p| p[0] > 200) && sun.pixels.iter().any(|p| p[0] < 90));
}

#[test]
fn a_scene_without_lamps_is_the_same_to_the_bit() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu);
    app.insert_resource(Sun::default());
    let block = cuboid(&mut app, Vec3::new(3.0, 5.0, 2.0), Material::default());
    let mut dice = Dice(3);
    for _ in 0..200 {
        let place = Transform::at(dice.within(Vec3::new(60.0, 5.0, 60.0)));
        app.world_mut().spawn((block, place));
    }
    let eye = Transform::at(Vec3::new(0.0, 30.0, 90.0)).looking_at(Vec3::ZERO);
    app.world_mut().spawn((Camera::default(), eye));
    app.world_mut()
        .resource_mut::<RenderGraph>()
        .time_passes(&gpu);
    let before = Picture::take(&mut app, WIDE);
    let worked = app.world().resource::<RenderGraph>().worked();
    assert_eq!(worked, ["cull", "shadow", "opaque", "tone"]);
    let lights = |app: &App| {
        let lights = app.world().resource::<LocalLights>();
        (lights.count(), lights.bytes_sent())
    };
    assert_eq!(lights(&app), (0, 0));

    // Lamps that nobody sees, or that are off, do not change that.
    let behind = Transform::at(Vec3::Z * 200.0);
    let hidden = app.world_mut().spawn((PointLight::default(), behind)).id();
    let off = PointLight {
        strength: 0.0,
        ..PointLight::default()
    };
    app.world_mut().spawn((off, Transform::IDENTITY));
    assert_eq!(Picture::take(&mut app, WIDE), before);
    assert_eq!(lights(&app), (0, 0));

    // A lamp comes, moves, changes, and goes.
    let mut last = before.clone();
    for place in [Vec3::ZERO, Vec3::new(20.0, 8.0, 20.0)] {
        *app.world_mut().get_mut::<Transform>(hidden).unwrap() = Transform::at(place);
        let now = Picture::take(&mut app, WIDE);
        assert_eq!(lights(&app).0, 1);
        assert_ne!(now, last);
        last = now;
    }
    app.world_mut().get_mut::<PointLight>(hidden).unwrap().color = [0.0, 1.0, 0.0];
    assert_ne!(Picture::take(&mut app, WIDE), last);
    // Nothing is sent when nothing has changed.
    let sent = lights(&app);
    Picture::take(&mut app, WIDE);
    assert_eq!(lights(&app), sent);
    app.world_mut().entity_mut(hidden).remove::<PointLight>();
    assert_eq!(Picture::take(&mut app, WIDE), before);
    assert_eq!(lights(&app).0, 0);
}

#[test]
fn values_without_sense_do_not_reach_the_picture() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu);
    let floor = cuboid(&mut app, Vec3::new(100.0, 1.0, 100.0), DULL);
    app.world_mut()
        .spawn((floor, Transform::at(Vec3::Y * -0.5)));
    let eye = Transform::at(Vec3::new(0.0, 10.0, 10.0)).looking_at(Vec3::ZERO);
    app.world_mut().spawn((Camera::default(), eye));
    let good = SpotLight::default();
    let place = Transform::at(Vec3::Y * 3.0);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0] {
        let lights = [
            SpotLight {
                strength: bad,
                ..good
            },
            SpotLight { range: bad, ..good },
            SpotLight {
                color: [bad; 3],
                ..good
            },
        ];
        for light in lights {
            app.world_mut().spawn((light, place));
        }
        let nowhere = Transform::at(Vec3::new(bad.min(0.0) / 0.0, 0.0, 0.0));
        app.world_mut().spawn((good, nowhere));
    }
    let picture = Picture::take(&mut app, WIDE);
    assert!(picture.pixels.iter().all(|p| p[..3] == [0; 3]));
    // As bright as can be, and right on the ground: white, and no hole.
    let huge = PointLight {
        color: [f32::MAX; 3],
        strength: f32::MAX,
        range: f32::MAX,
        radius: 0.0,
    };
    app.world_mut()
        .spawn((huge, Transform::at(Vec3::Y * 0.001)));
    let picture = Picture::take(&mut app, WIDE);
    let ground = picture.at(320, 200);
    assert_eq!(ground, [255; 4]);
}

/// Compares pictures with those made from 4 by 4 times as many pixels, which show what should
/// happen. Returns, of 255 and for the worst square of 16 by 16 pixels, how much more its pixels
/// change from one picture to the next than they should, and how far they are off.
///
/// Only what changes more counts as flicker. Where a dot that is smaller than a pixel wanders,
/// even the right picture jumps from pixel to pixel, and one that is softer there is better.
fn worst_flicker(pictures: &[Picture], right: &[Vec<[f32; 3]>]) -> (f32, f32) {
    let [width, height] = pictures[0].size;
    let tiles = (width.div_ceil(16) * height.div_ceil(16)) as usize;
    let (mut change, mut off) = (0.0_f32, 0.0_f32);
    for i in 0..pictures.len() {
        let mut sums = vec![[0.0_f32; 2]; tiles];
        for (at, right_now) in right[i].iter().enumerate() {
            let (x, y) = (at as u32 % width, at as u32 / width);
            let sum = &mut sums[(y / 16 * width.div_ceil(16) + x / 16) as usize];
            for c in 0..3 {
                let shown = |i: usize| f32::from(pictures[i].pixels[at][c]);
                sum[1] += (shown(i) - right_now[c]).abs() / 768.0;
                if i > 0 {
                    let changes = (shown(i) - shown(i - 1)).abs();
                    let should = (right_now[c] - right[i - 1][at][c]).abs();
                    sum[0] += (changes - should).max(0.0) / 768.0;
                }
            }
        }
        for [changes, offs] in sums {
            change = change.max(changes);
            off = off.max(offs);
        }
    }
    (change, off)
}

fn encode(light: f32) -> f32 {
    let bright = 1.055 * light.powf(1.0 / 2.4) - 0.055;
    255.0
        * if light <= 0.003_130_8 {
            light * 12.92
        } else {
            bright
        }
}

fn average(fine: &Picture) -> Vec<[f32; 3]> {
    let [width, height] = fine.size.map(|side| side / 4);
    let places = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    places
        .map(|(x, y)| {
            [0, 1, 2].map(|c| {
                let part = |i: u32| decode(fine.at(x * 4 + i % 4, y * 4 + i / 4)[c]);
                encode((0..16).map(part).sum::<f32>() / 16.0)
            })
        })
        .collect()
}

#[test]
fn light_does_not_flicker_while_the_camera_and_the_lamps_move() {
    let Some(gpu) = Gpu::for_test() else { return };
    #[derive(Component)]
    struct Drifts;
    const SIZE: [u32; 2] = [320, 192];
    // Level ground, so that what changes is light and not the edges of things. From a street,
    // a hill, high above, and so high that the light of a lamp is smaller than a pixel.
    let views = [
        (Vec3::new(0.0, 1.8, 0.0), Vec3::new(1.0, -0.15, 0.2)),
        (Vec3::new(-100.0, 60.0, 0.0), Vec3::new(1.0, -0.4, 0.1)),
        (Vec3::new(0.0, 900.0, 0.0), Vec3::new(0.2, -1.0, 0.0)),
        (Vec3::new(0.0, 5_000.0, 0.0), Vec3::new(0.1, -1.0, 0.0)),
    ];
    // Lamps that shine to all sides, cones as those of street lamps, and narrow ones.
    let kinds = [None, Some([0.35, 0.6]), Some([0.05, 0.12])];
    let views = (0..).zip(views);
    let all = views.flat_map(|view| kinds.map(|cone| (view, cone)));
    let mut failed = Vec::new();
    for ((view, (eye, ahead)), cone) in all {
        let mut app = app(&gpu);
        let floor = cuboid(&mut app, Vec3::new(40_000.0, 1.0, 40_000.0), DULL);
        app.world_mut()
            .spawn((floor, Transform::at(Vec3::Y * -0.5)));
        let mut dice = Dice(5);
        for i in 0..500 {
            let place = dice.within(Vec3::new(400.0, 1.0, 400.0)) + Vec3::Y * 5.0;
            let light = PointLight {
                strength: 20.0,
                range: 30.0,
                ..PointLight::default()
            };
            let mut lamp = app.world_mut().spawn(Transform::at(place));
            if let Some([inner, outer]) = cone {
                let down = dice.within(Vec3::ONE) - Vec3::Y * 2.0;
                lamp.insert((
                    SpotLight {
                        color: light.color,
                        strength: light.strength,
                        range: light.range,
                        radius: light.radius,
                        inner,
                        outer,
                    },
                    Transform::at(place).looking_at(place + down),
                ));
            } else {
                lamp.insert(light);
            }
            if i % 3 == 0 {
                lamp.insert(Drifts);
            }
        }
        let place = Transform::at(eye).looking_at(eye + ahead);
        let camera = app.world_mut().spawn((Camera::default(), place)).id();
        let (mut coarse, mut right) = (Vec::new(), Vec::new());
        for step in 0..8 {
            // A third of a pixel in the middle, and a slow turn.
            let mut transform = app.world_mut().get_mut::<Transform>(camera).unwrap();
            let far = eye.y / -ahead.normalize().y;
            transform.translation = eye + Vec3::new(1.0, 0.0, 0.6) * (far * 0.0012 * step as f32);
            transform.rotation = place.rotation * Quat::from_rotation_y(0.001 * step as f32);
            let mut lamps = app
                .world_mut()
                .query_filtered::<&mut Transform, With<Drifts>>();
            for mut lamp in lamps.iter_mut(app.world_mut()) {
                lamp.translation.x += 0.05;
            }
            coarse.push(Picture::take(&mut app, SIZE));
            // The same light in 16 times as many pixels.
            right.push(average(&Picture::take(&mut app, SIZE.map(|side| side * 4))));
        }
        let kind = cone.map_or(
            "point",
            |[_, outer]| if outer > 0.5 { "cone" } else { "narrow" },
        );
        if let Ok(folder) = std::env::var("AE_TEST_PICTURES") {
            let path = |what| format!("{folder}/lights-{view}-{kind}-{what}.png");
            coarse[0].save(path("coarse")).unwrap();
            let pixels = right[0].iter().map(|p| {
                let [r, g, b] = p.map(|v| v.round() as u8);
                [r, g, b, 255]
            });
            let pixels = pixels.collect();
            let fine = Picture { size: SIZE, pixels };
            fine.save(path("right")).unwrap();
        }
        let (change, off) = worst_flicker(&coarse, &right);
        println!(
            "view {view}, {kind}: worst square changes by {change:.2} of 255 too much, and is {off:.2} off"
        );
        if change >= 1.0 {
            failed.push((view, kind, change));
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn too_many_lamps_fade_and_never_jump() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu);
    let floor = cuboid(&mut app, Vec3::new(4_000.0, 1.0, 4_000.0), DULL);
    app.world_mut()
        .spawn((floor, Transform::at(Vec3::Y * -0.5)));
    let flat = Vec3::new(500.0, 0.0, 500.0);
    let mut dice = Dice(11);
    for _ in 0..3_000 {
        let light = PointLight {
            strength: dice.between(5.0, 15.0),
            range: 25.0,
            ..PointLight::default()
        };
        let place = Transform::at(dice.within(flat) + Vec3::Y * 5.0);
        app.world_mut().spawn((light, place));
    }
    let camera = app
        .world_mut()
        .spawn((Camera::default(), Transform::IDENTITY))
        .id();
    // From high up all lamps matter alike, so luck decides, and at 1,100 m only in part.
    let eye = Vec3::new(-300.0, 80.0, 0.0);
    let mut last = None;
    for from in [Vec3::Y * 2_000.0, Vec3::Y * 1_100.0, eye] {
        let to = if from == eye { Vec3::ZERO } else { Vec3::NEG_Z };
        let place = Transform::at(from).looking_at(to);
        // Steps so small that nothing but a jump can change a pixel by much.
        let mut before: Option<Picture> = None;
        let mut worst = 0;
        for step in 0..60 {
            let mut transform = app.world_mut().get_mut::<Transform>(camera).unwrap();
            transform.translation = from + Vec3::new(0.02, 0.02, 0.01) * step as f32;
            transform.rotation = Quat::from_rotation_y(0.0002 * step as f32) * place.rotation;
            let picture = Picture::take(&mut app, WIDE);
            let count = app.world().resource::<LocalLights>().count() as usize;
            assert!(count > LocalLights::MOST - 20 && count <= LocalLights::MOST);
            if let Some(before) = &before {
                let pairs = picture.pixels.iter().zip(&before.pixels);
                let jumps = pairs.map(|(a, b)| a[0].abs_diff(b[0]));
                let (at, most) = jumps.clone().enumerate().max_by_key(|j| j.1).unwrap();
                if most > 5 {
                    // Where it is tells whether one lamp, a part of the picture or a slab of
                    // distance is wrong.
                    let [x, y] = [at % WIDE[0] as usize, at / WIDE[0] as usize];
                    let (now, old) = (picture.pixels[at], before.pixels[at]);
                    let many = jumps.filter(|j| *j > 5).count();
                    println!("step {step}: {many} pixels, at {x} {y} from {old:?} to {now:?}");
                }
                worst = worst.max(most);
            }
            before = Some(picture);
        }
        println!("the most that a pixel changes in one step: {worst} of 255");
        assert!(worst <= 5, "{from}: {worst}");
        last = before;
    }
    // Those near the camera are as bright as if the others were not there.
    let mut lamps = app
        .world_mut()
        .query_filtered::<(Entity, &Transform), With<PointLight>>();
    let far: Vec<_> = lamps
        .iter(app.world())
        .filter(|(_, place)| place.translation.distance(eye) > 260.0)
        .map(|(entity, _)| entity)
        .collect();
    for lamp in far {
        app.world_mut().despawn(lamp);
    }
    let alone = Picture::take(&mut app, WIDE);
    let count = app.world().resource::<LocalLights>().count() as usize;
    assert!(count > 50 && count < LocalLights::MOST);
    let crowded = last.unwrap();
    for (x, y) in (0..640).flat_map(|x| (310..360).map(move |y| (x, y))) {
        let (a, b) = (alone.at(x, y), crowded.at(x, y));
        assert!(
            (0..3).all(|c| a[c].abs_diff(b[c]) <= 1),
            "{x} {y}: {a:?} {b:?}"
        );
    }
}

#[test]
fn a_city_of_equal_lamps_does_not_go_dark() {
    let Some(gpu) = Gpu::for_test() else { return };
    // From so high that all lamps matter alike.
    let light_of = |count: usize| {
        let mut app = app(&gpu);
        let floor = cuboid(&mut app, Vec3::new(9_000.0, 1.0, 9_000.0), DULL);
        app.world_mut()
            .spawn((floor, Transform::at(Vec3::Y * -0.5)));
        let mut dice = Dice(5);
        for _ in 0..count {
            let light = PointLight {
                strength: 200.0,
                range: 100.0,
                ..PointLight::default()
            };
            let place = dice.within(Vec3::new(1_500.0, 0.0, 800.0)) + Vec3::Y * 20.0;
            app.world_mut().spawn((light, Transform::at(place)));
        }
        let eye = Vec3::Y * 5_000.0;
        let place = Transform::at(eye).looking_at(Vec3::NEG_Z * 10.0);
        app.world_mut().spawn((Camera::default(), place));
        let picture = Picture::take(&mut app, WIDE);
        let light = picture.pixels.iter().map(|p| decode(p[0]));
        light.sum::<f32>()
    };
    let [dark, full, crowded] = [0, LocalLights::MOST, 4_000].map(light_of);
    let part = (crowded - dark) / (full - dark);
    println!("light of 4,000 lamps: {part} of that of as many as there can be");
    assert!(full > dark * 1.02, "{dark} {full}");
    assert!(part > 0.6, "{part}");
}

#[test]
fn lamps_that_rules_move_are_shown_between_ticks() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = App::new();
    app.add_gem(SceneGem);
    app.add_systems(
        FixedUpdate,
        |mut lamps: Query<&mut Transform, With<PointLight>>| {
            for mut place in &mut lamps {
                place.translation.x += 4.0;
            }
        },
    );
    Picture::set_up(&mut app, &gpu);
    app.insert_resource(Look {
        tone: Tone::Plain,
        ..Look::default()
    });
    app.insert_resource(Sun {
        color: [0.0; 3],
        ambient: [0.0; 3],
        ..Sun::default()
    });
    let floor = cuboid(&mut app, Vec3::new(400.0, 1.0, 400.0), DULL);
    app.world_mut()
        .spawn((floor, Transform::at(Vec3::Y * -0.5)));
    let eye = Transform::at(Vec3::Y * 100.0).looking_at(Vec3::NEG_Z * 0.001);
    app.world_mut().spawn((Camera::default(), eye));
    let light = PointLight::default();
    let lamp = Transform::at(Vec3::new(-20.0, 3.0, 0.0));
    app.world_mut().spawn((light, lamp, Smooth::default()));
    let tick = Duration::from_millis(50);
    app.run_ticks(2).unwrap();
    app.frame(tick);
    let mut last = f32::MIN;
    // The middle of the light, in metres. A step of a quarter of a tick is one metre.
    for i in 0..12 {
        app.frame(tick / 4);
        let picture = Picture::take(&mut app, [400, 400]);
        let mut sum = [0.0; 2];
        for (i, pixel) in picture.pixels.iter().enumerate() {
            let light = decode(pixel[0]);
            sum[0] += light;
            sum[1] += light * ((i % 400) as f32 + 0.5 - 200.0) * (2.0 * 100.0 * 0.41421 / 400.0);
        }
        let middle = sum[1] / sum[0];
        if i > 0 {
            let step = middle - last;
            assert!((step - 1.0).abs() < 0.15, "{i}: {step}");
        }
        last = middle;
    }
}
