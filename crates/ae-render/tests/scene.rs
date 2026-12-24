//! The proof that the GPU culls and draws: every visible instance reaches the picture, and
//! the GPU counts the same instances as the CPU does.

use std::collections::HashSet;

use ae_app::{App, FixedUpdate, FrameTime};
use ae_ecs::prelude::*;
use ae_render::{
    Camera, Gpu, Image, ImageKind, Look, Material, Mesh, MeshInstance, Picker, Picture, Primitive,
    SCENE_WGSL, SHADE_WGSL, Scene, SceneBuffers, SceneGem, Smooth, Sun, Tone, Vertex, View, Wgsl,
    wgpu,
};
use ae_world::glam::{Quat, Vec3};
use ae_world::{Sector, Transform};

/// A box from -0.5 to 0.5. Its sides have the first material, top and bottom the second.
fn cube(sides: Material, ends: Material, scene: &mut Scene) -> Mesh {
    let materials = [scene.add_material(sides), scene.add_material(ends)];
    let mut vertices = Vec::new();
    let mut indices = [Vec::new(), Vec::new()];
    for axis in 0..3 {
        for sign in [-1.0, 1.0] {
            let axes = [Vec3::X, Vec3::Y, Vec3::Z];
            let normal = axes[axis] * sign;
            let u = axes[(axis + 1) % 3];
            let v = normal.cross(u);
            let first = vertices.len() as u32;
            for (a, b) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                vertices.push(Vertex {
                    position: (normal * 0.5 + u * a + v * b).into(),
                    normal: normal.into(),
                    uv: [a, b],
                });
            }
            let part = &mut indices[usize::from(axis == 1)];
            part.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        }
    }
    let [sides, ends] = indices;
    Mesh {
        vertices,
        primitives: vec![
            Primitive {
                indices: sides,
                material: materials[0],
            },
            Primitive {
                indices: ends,
                material: materials[1],
            },
        ],
    }
}

fn color(r: f32, g: f32, b: f32) -> Material {
    Material {
        base_color: [r, g, b, 1.0],
        ..Material::default()
    }
}

fn app(gpu: &Gpu) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, gpu);
    // Exact colours.
    app.insert_resource(Look {
        tone: Tone::Plain,
        ..Look::default()
    });
    app
}

const SIZE: [u32; 2] = [1024, 1024];

/// 100,000 cubes of two kinds on a grid, seen from above so that none hides another.
fn field(app: &mut App) -> Vec<Entity> {
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let one = cube(color(1.0, 0.0, 0.0), color(0.0, 1.0, 0.0), &mut scene);
    let one = scene.add_mesh(&one).unwrap();
    let two = cube(color(0.0, 0.0, 1.0), color(1.0, 1.0, 0.0), &mut scene);
    let two = scene.add_mesh(&two).unwrap();
    let world = app.world_mut();
    world.spawn((
        Camera::default(),
        Transform::at(Vec3::new(400.0, 500.0, 500.0)).looking_at(Vec3::new(400.0, 0.0, 499.0)),
    ));
    (0..100_000)
        .map(|i| {
            let mesh = if i % 3 == 0 { one } else { two };
            let place = Vec3::new((i % 400) as f32 * 4.0, 0.0, (i / 400) as f32 * 4.0);
            let turn = Quat::from_rotation_y(i as f32);
            let transform = Transform {
                translation: place,
                rotation: turn,
                scale: Vec3::new(2.0, 1.0 + (i % 7) as f32, 2.0),
            };
            world.spawn((MeshInstance(mesh), transform)).id()
        })
        .collect()
}

fn current_view(app: &mut App) -> View {
    let mut cameras = app.world_mut().query::<(&Camera, &Sector, &Transform)>();
    let (camera, &sector, transform) = cameras.single(app.world()).unwrap();
    View::new(
        camera,
        (sector, transform),
        app.world().resource::<Sun>(),
        SIZE,
    )
}

/// How many instances the CPU finds in the picture.
fn visible_on_cpu(app: &mut App) -> u32 {
    let view = current_view(app);
    let mut instances = app
        .world_mut()
        .query_filtered::<&Transform, With<MeshInstance>>();
    let radius = |t: &Transform| Vec3::splat(0.5).length() * t.scale.max_element();
    let visible = instances
        .iter(app.world())
        .filter(|t| view.sees(Sector::ORIGIN, t.translation, radius(t)));
    visible.count() as u32
}

/// Each cube has two primitives, so each instance is counted in two draws.
fn visible_on_gpu(app: &App, gpu: &Gpu) -> u32 {
    let counts = app
        .world()
        .resource::<SceneBuffers>()
        .read_instance_counts(gpu);
    assert_eq!(counts.len(), 4);
    assert_eq!((counts[0], counts[2]), (counts[1], counts[3]));
    counts[0] + counts[2]
}

#[test]
fn the_gpu_finds_the_same_instances_as_the_cpu() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu);
    let entities = field(&mut app);
    let camera = app
        .world_mut()
        .query_filtered::<Entity, With<Camera>>()
        .single(app.world())
        .unwrap();

    // Spheres that touch a plane may go either way, as the two round differently.
    let compare = |app: &mut App| {
        Picture::take(app, SIZE);
        let (cpu, gpu) = (visible_on_cpu(app), visible_on_gpu(app, &gpu));
        assert!(cpu.abs_diff(gpu) <= 2, "CPU {cpu}, GPU {gpu}");
        gpu
    };
    let some = compare(&mut app);
    assert!((5_000..50_000).contains(&some), "{some}");

    let look = |app: &mut App, from: Vec3, to: Vec3| {
        let transform = Transform::at(from).looking_at(to);
        app.world_mut().entity_mut(camera).insert(transform);
    };
    look(&mut app, Vec3::new(-100.0, 5.0, 500.0), Vec3::NEG_X * 1e5);
    assert_eq!(compare(&mut app), 0);
    look(
        &mut app,
        Vec3::new(800.0, 4_000.0, 500.0),
        Vec3::new(800.0, 0.0, 499.0),
    );
    assert_eq!(compare(&mut app), 100_000);

    // Moving, removing and adding all arrive, a few or most at a time.
    for few_or_many in [10, 90_000] {
        for &entity in &entities[..few_or_many] {
            let mut transform = app.world_mut().get_mut::<Transform>(entity).unwrap();
            transform.translation.x = -1e6;
        }
        assert_eq!(compare(&mut app), 100_000 - few_or_many as u32);
    }
    for &entity in &entities[95_000..] {
        app.world_mut().despawn(entity);
    }
    assert_eq!(compare(&mut app), 5_000);
    let mesh = *app.world().get::<MeshInstance>(entities[0]).unwrap();
    app.world_mut()
        .spawn((mesh, Transform::at(Vec3::new(800.0, 0.0, 500.0))));
    assert_eq!(compare(&mut app), 5_001);
}

/// Draws the slot of each instance as a number and reads which ones arrive.
#[test]
fn every_visible_instance_reaches_the_picture() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu);
    field(&mut app);
    Picture::take(&mut app, SIZE);

    let view = current_view(&mut app);
    // Well inside the picture, so that at least a pixel's centre is covered for certain.
    let mut inside = HashSet::new();
    let mut touching = HashSet::new();
    let mut query = app
        .world_mut()
        .query_filtered::<&Transform, With<MeshInstance>>();
    // The first frame gives out slots in the order of spawning.
    for (slot, transform) in query.iter(app.world()).enumerate() {
        if view.sees(Sector::ORIGIN, transform.translation, -5.0) {
            inside.insert(slot as u32);
        }
        if view.sees(Sector::ORIGIN, transform.translation, 10.0) {
            touching.insert(slot as u32);
        }
    }
    let drawn = draw_slots(&gpu, app.world().resource::<SceneBuffers>());
    assert!(inside.len() > 5_000, "{}", inside.len());
    let lost = inside.difference(&drawn).count();
    let invented = drawn.difference(&touching).count();
    assert_eq!((lost, invented), (0, 0), "of {} inside", inside.len());
}

fn draw_slots(gpu: &Gpu, buffers: &SceneBuffers) -> HashSet<u32> {
    let slots = Wgsl {
        name: "slots",
        source: "@group(0) @binding(0) var<uniform> view: View;
        @group(0) @binding(1) var<storage, read> instances: array<Instance>;
        @group(0) @binding(3) var<storage, read> sectors: array<vec2f>;
        struct Out { @builtin(position) position: vec4f, @location(0) @interpolate(flat) slot: u32 }
        @vertex fn vertex(@location(0) position: vec3f, @location(3) visible: vec2u) -> Out {
            let place = place(instances[visible.x], sectors[instances[visible.x].sector], position, view.camera);
            return Out(view.view_projection * vec4f(place, 1.0), visible.x + 1u);
        }
        @fragment fn fragment(in: Out) -> @location(0) u32 { return in.slot; }",
    };
    let device = &gpu.device;
    let module = gpu.shader("slots", &[SCENE_WGSL, SHADE_WGSL, slots]);
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        bind_group_layouts: &buffers.draw_layouts().map(Some),
        ..Default::default()
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vertex"),
            compilation_options: Default::default(),
            buffers: &SceneBuffers::VERTEX_BUFFERS.map(Some),
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fragment"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::TextureFormat::R32Uint.into())],
        }),
        multiview_mask: None,
        cache: None,
    });
    let size = wgpu::Extent3d {
        width: SIZE[0],
        height: SIZE[1],
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R32Uint,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let copy = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(SIZE[0] * SIZE[1] * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    buffers.cull(&mut encoder, None);
    let view = texture.create_view(&Default::default());
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: Default::default(),
        })],
        ..Default::default()
    });
    pass.set_pipeline(&pipeline);
    buffers.draw(&mut pass);
    drop(pass);
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &copy,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE[0] * 4),
                rows_per_image: None,
            },
        },
        size,
    );
    gpu.queue.submit([encoder.finish()]);
    let bytes = gpu.read(&copy);
    let slots = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b));
    slots
        .filter(|&slot| slot != 0)
        .map(|slot| slot - 1)
        .collect()
}

#[test]
fn an_unchanged_scene_sends_nothing_and_draw_calls_do_not_grow() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu);
    let entities = field(&mut app);
    Picture::take(&mut app, SIZE);
    let sent = |app: &App| app.world().resource::<SceneBuffers>().bytes_sent();
    let first = sent(&app);
    Picture::take(&mut app, SIZE);
    assert_eq!(sent(&app), first);

    // Two moved instances: a slot and a record of 64 bytes for each.
    for &entity in &entities[..2] {
        let mut transform = app.world_mut().get_mut::<Transform>(entity).unwrap();
        transform.translation.y += 1.0;
    }
    Picture::take(&mut app, SIZE);
    assert_eq!(sent(&app) - first, 2 * 68);
    assert_eq!(app.world().resource::<Scene>().draw_count(), 4);
}

#[test]
fn surfaces_have_their_material_and_hide_what_is_behind() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu);
    app.insert_resource(Sun {
        direction: Vec3::Z,
        color: [1.0; 3],
        ambient: [0.0; 3],
    });
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let [red, blue] = [color(1.0, 0.0, 0.0), color(0.0, 0.0, 1.0)].map(|c| {
        let mesh = cube(c, c, &mut scene);
        scene.add_mesh(&mesh).unwrap()
    });
    let world = app.world_mut();
    world.spawn((Camera::default(), Transform::at(Vec3::Z * 5.0)));
    // The near one first, so that the order of drawing cannot give the right result.
    world.spawn((MeshInstance(red), Transform::IDENTITY));
    let behind = Transform {
        translation: Vec3::Z * -3.0,
        scale: Vec3::new(8.0, 1.0, 1.0),
        ..Transform::IDENTITY
    };
    world.spawn((MeshInstance(blue), behind));
    let picture = Picture::take(&mut app, [101, 101]);
    // Facing sun and eye. A little white shine is on top of the colour.
    let is = |pixel: [u8; 4], strong: usize| {
        (0..3).all(|c| {
            if c == strong {
                pixel[c] > 245
            } else {
                pixel[c] < 60
            }
        })
    };
    assert!(is(picture.at(50, 50), 0), "{:?}", picture.at(50, 50));
    assert!(is(picture.at(10, 50), 2), "{:?}", picture.at(10, 50));
    assert_eq!(picture.at(50, 5), [0, 0, 0, 0]);
}

#[test]
fn textures_arrive_the_right_way_up_and_blend_when_small() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu);
    // Only light from everywhere, so that colours arrive as they are.
    app.insert_resource(Sun {
        color: [0.0; 3],
        ambient: [1.0; 3],
        ..Sun::default()
    });
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let [red, green, blue, white] = [
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 255, 255],
    ];
    // Several textures, so that the test sees whether each material gets its own.
    for color in [red, green, blue] {
        let image = Image {
            size: [1, 1],
            pixels: vec![color],
            kind: ImageKind::Color,
        };
        scene.add_texture(image).unwrap();
    }
    let image = Image {
        size: [2, 2],
        pixels: vec![red, green, blue, white],
        kind: ImageKind::Color,
    };
    let texture = scene.add_texture(image).unwrap();
    let material = scene.add_material(Material {
        base_color_texture: Some(texture),
        ..Material::default()
    });
    let mesh = scene.add_mesh(&Mesh::cuboid(Vec3::ONE, material)).unwrap();
    let world = app.world_mut();
    world.spawn((MeshInstance(mesh), Transform::at(Vec3::Z * -0.5)));
    let camera = world
        .spawn((Camera::default(), Transform::at(Vec3::Z * 1.5)))
        .id();
    let picture = Picture::take(&mut app, [200, 200]);
    // The square covers 161 pixels in the middle; its quarters' centres are 40 away.
    let corners = [(60, 60), (140, 60), (60, 140), (140, 140)];
    let found = corners.map(|(x, y)| picture.at(x, y));
    // The pixels are half a pixel beside the middle of a quarter, so about 1% of the light
    // comes from its neighbours. That is 22 of 255 in sRGB.
    for (found, wanted) in found.iter().zip([red, green, blue, white]) {
        let near = found.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) < 32);
        assert!(near, "{found:?} is not {wanted:?}");
    }

    // From far away it is the average: half the light in each channel, 188 in sRGB.
    let mut transform = app.world_mut().get_mut::<Transform>(camera).unwrap();
    transform.translation.z = 200.0;
    let picture = Picture::take(&mut app, [201, 201]);
    let center = picture.at(100, 100);
    assert!(
        center[..3].iter().all(|c| c.abs_diff(188) < 3),
        "{center:?}"
    );
}

#[test]
fn smooth_things_are_drawn_between_ticks() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = App::new();
    // 4 metres to the right in the first tick, and then nothing.
    app.add_gem(SceneGem).add_systems(
        FixedUpdate,
        |mut boxes: Query<&mut Transform, With<Smooth>>| {
            for mut transform in &mut boxes {
                if transform.translation.x < 2.0 {
                    transform.translation.x += 4.0;
                }
            }
        },
    );
    Picture::set_up(&mut app, &gpu);
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let mesh = Mesh::cuboid(Vec3::ONE, Default::default());
    let mesh = scene.add_mesh(&mesh).unwrap();
    let world = app.world_mut();
    let start = Transform::at(Vec3::new(-6.0, 0.0, 0.0));
    let entity = world
        .spawn((MeshInstance(mesh), start, Smooth::default()))
        .id();
    let camera = Camera {
        fov_y: 90_f32.to_radians(),
        ..Camera::default()
    };
    // 20 metres across 100 pixels at the box.
    world.spawn((camera, Transform::at(Vec3::Z * 10.0)));

    // Where the box is, in metres.
    let place = |app: &mut App, fraction: f32| {
        app.world_mut().resource_mut::<FrameTime>().fraction = fraction;
        let picture = Picture::take(app, [100, 100]);
        let filled: Vec<u32> = (0..100).filter(|&x| picture.at(x, 50)[3] > 0).collect();
        let (first, last) = (filled[0], filled[filled.len() - 1]);
        ((first + last + 1) as f32 / 2.0 - 50.0) / 5.0
    };
    let near = |a: f32, b: f32| assert!((a - b).abs() < 0.3, "{a} is not {b}");
    app.run_ticks(1).unwrap();
    // The first tick only shows it where it is, since it was nowhere before.
    near(place(&mut app, 0.0), -2.0);
    app.run_ticks(1).unwrap();
    near(place(&mut app, 0.0), -2.0);
    near(place(&mut app, 0.5), 0.0);
    near(place(&mut app, 0.9), 1.6);
    // It has arrived, and stays there at any fraction.
    app.run_ticks(1).unwrap();
    near(place(&mut app, 0.1), 2.0);
    near(place(&mut app, 0.6), 2.0);
    let sent = |app: &App| app.world().resource::<SceneBuffers>().bytes_sent();
    let before = sent(&app);
    place(&mut app, 0.7);
    assert_eq!(sent(&app), before);

    // A new one jumps.
    let mut entity = app.world_mut().entity_mut(entity);
    entity.insert((Transform::at(Vec3::X * 6.0), Smooth::default()));
    app.run_ticks(1).unwrap();
    near(place(&mut app, 0.1), 6.0);
}

/// More draws than fit into one step of wgpu's checks of indirect draws.
#[test]
fn many_meshes_are_all_drawn() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu);
    const SIDE: u32 = 32;
    for i in 0..SIDE * SIDE {
        let mut scene = app.world_mut().resource_mut::<Scene>();
        let mesh = Mesh::cuboid(Vec3::ONE, Default::default());
        let mesh = scene.add_mesh(&mesh).unwrap();
        let place = Vec3::new((i % SIDE) as f32, (i / SIDE) as f32, 0.0) * 2.0;
        app.world_mut()
            .spawn((MeshInstance(mesh), Transform::at(place)));
    }
    let middle = (SIDE - 1) as f32;
    let camera = Transform::at(Vec3::new(middle, middle, 100.0));
    app.world_mut().spawn((Camera::default(), camera));
    Picture::take(&mut app, SIZE);
    let drawn = draw_slots(&gpu, app.world().resource::<SceneBuffers>());
    assert_eq!(drawn.len(), (SIDE * SIDE) as usize);
}

/// Boxes over several sectors, one of which moves smoothly over an edge, around `middle`.
fn picture_at(gpu: &Gpu, middle: Sector) -> Picture {
    let mut app = App::new();
    app.add_gem(SceneGem).add_systems(
        FixedUpdate,
        |mut boxes: Query<&mut Transform, With<Smooth>>| {
            for mut transform in &mut boxes {
                transform.translation += Vec3::new(7.3, 0.0, 0.7);
            }
        },
    );
    Picture::set_up(&mut app, gpu);
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let mesh = cube(color(1.0, 0.2, 0.1), color(0.1, 0.8, 0.3), &mut scene);
    let mesh = MeshInstance(scene.add_mesh(&mesh).unwrap());
    let world = app.world_mut();
    for i in 0..2_500 {
        let place = Vec3::new((i % 50 - 25) as f32, 0.0, (i / 50 - 25) as f32) * 40.7;
        let transform = Transform {
            translation: place,
            rotation: Quat::from_rotation_y(i as f32),
            scale: Vec3::new(9.0, 1.0 + (i % 23) as f32, 9.0),
        };
        world.spawn((mesh, middle, transform));
    }
    let start = Transform {
        scale: Vec3::splat(20.0),
        ..Transform::at(Vec3::new(500.0, 30.0, 500.0))
    };
    world.spawn((mesh, middle, start, Smooth::default()));
    // It looks back over the edge of the sector.
    let camera = Transform::at(Vec3::new(700.0, 90.0, 800.0)).looking_at(Vec3::ZERO);
    world.spawn((middle, camera, Camera::default(), Smooth::default()));
    app.run_ticks(2).unwrap();
    app.world_mut().resource_mut::<FrameTime>().fraction = 0.6;
    Picture::take(&mut app, [800, 450])
}

#[test]
fn a_scene_is_the_same_a_million_kilometres_away() {
    let Some(gpu) = Gpu::for_test() else { return };
    let here = picture_at(&gpu, Sector::ORIGIN);
    let filled = here.pixels.iter().filter(|p| p[3] > 0).count();
    assert!(filled > here.pixels.len() / 20, "{filled} pixels");
    // The last is close to the edge of what the numbers can hold.
    for middle in [
        Sector::new(-3, 8),
        Sector::new(976_563, -976_563),
        Sector::new(i32::MAX - 9, i32::MIN + 9),
    ] {
        let there = picture_at(&gpu, middle);
        let different = here.pixels.iter().zip(&there.pixels);
        let different = different.filter(|(a, b)| a != b).count();
        assert_eq!(different, 0, "{middle:?}");
    }
}

#[test]
fn the_picker_names_what_is_drawn_in_every_pixel() {
    let Some(gpu) = Gpu::for_test() else { return };
    const SIZE: [u32; 2] = [320, 180];
    let far = Sector::new(976_563, -976_563);
    let mut app = App::new();
    app.add_gem(SceneGem).add_systems(
        FixedUpdate,
        |mut boxes: Query<&mut Transform, With<Smooth>>| {
            for mut transform in &mut boxes {
                transform.translation.x += 3.0;
            }
        },
    );
    Picture::set_up(&mut app, &gpu);
    // Exact colours.
    app.insert_resource(Look {
        tone: Tone::Plain,
        ..Look::default()
    });
    // Only the light from everywhere, so that a colour says which box it is.
    app.insert_resource(Sun {
        color: [0.0; 3],
        ambient: [1.0; 3],
        ..Sun::default()
    });
    let levels = [0.0, 0.1, 0.3, 0.6, 1.0];
    let mut boxes = std::collections::HashMap::new();
    for i in 0..124_usize {
        let color = [i % 5, i / 5 % 5, i / 25];
        let [r, g, b] = color.map(|c| levels[c]);
        let mut scene = app.world_mut().resource_mut::<Scene>();
        let material = scene.add_material(Material {
            base_color: [r, g, b, 1.0],
            ..Material::default()
        });
        let mesh = scene
            .add_mesh(&Mesh::cuboid(Vec3::new(1.0, 2.0, 3.0), material))
            .unwrap();
        let spread = |step: usize| ((i * step) % 101) as f32 / 101.0 - 0.5;
        let transform = Transform {
            translation: Vec3::new(
                500.0 + spread(37) * 90.0,
                spread(59) * 50.0,
                spread(83) * 60.0,
            ),
            rotation: Quat::from_rotation_y(i as f32) * Quat::from_rotation_x(i as f32 * 0.7),
            scale: Vec3::new(3.0, 1.0 + (i % 4) as f32, 2.0),
        };
        let entity = app
            .world_mut()
            .spawn((MeshInstance(mesh), far, transform))
            .id();
        if i % 3 == 0 {
            app.world_mut().entity_mut(entity).insert(Smooth::default());
        }
        let shown = color.map(|c| {
            let linear = levels[c];
            let curve = |v: f32| {
                if v < 0.003_130_8 {
                    v * 12.92
                } else {
                    1.055 * v.powf(1.0 / 2.4) - 0.055
                }
            };
            (curve(linear) * 255.0).round() as u8
        });
        boxes.insert(shown, entity);
    }
    let camera = Transform::at(Vec3::new(500.0, 20.0, 90.0)).looking_at(Vec3::X * 500.0);
    app.world_mut().spawn((far, camera, Camera::default()));
    app.run_ticks(3).unwrap();
    app.world_mut().resource_mut::<FrameTime>().fraction = 0.4;
    let picture = Picture::take(&mut app, SIZE);

    let pick = move |picker: Picker| -> Vec<Option<Entity>> {
        let pixels = (0..SIZE[1]).flat_map(|y| (0..SIZE[0]).map(move |x| [x, y]));
        let picked = pixels.map(|pixel| {
            let (from, direction) = picker.ray(SIZE, pixel.map(|p| p as f32 + 0.5))?;
            picker.cast(from, direction, 1e4).map(|hit| hit.entity)
        });
        picked.collect()
    };
    let picked = app.world_mut().run_system_cached(pick).unwrap();
    let mut wrong = 0;
    for (pixel, picked) in picture.pixels.iter().zip(&picked) {
        let [r, g, b, a] = *pixel;
        let near = |(color, _): &(&[u8; 3], &Entity)| {
            color
                .iter()
                .zip([r, g, b])
                .all(|(&one, two)| one.abs_diff(two) <= 2)
        };
        let drawn = (a > 0).then(|| *boxes.iter().find(near).expect("the colour of a box").1);
        wrong += usize::from(drawn != *picked);
    }
    let hits = picked.iter().flatten().count();
    assert!(hits > picked.len() / 5, "{hits}");
    // The middle of a pixel can lie on an edge, where rounding decides.
    assert!(wrong <= picked.len() / 2_000, "{wrong} of {}", picked.len());

    // What is gone cannot be picked, and its slot can be used again.
    let gone = picked[picked.len() / 2 + 160].or(picked.iter().flatten().next().copied());
    app.world_mut().despawn(gone.unwrap());
    Picture::take(&mut app, SIZE);
    let picked = app.world_mut().run_system_cached(pick).unwrap();
    assert!(!picked.contains(&gone));
}

/// A sheet with waves, which needs many triangles close by.
fn sheet(material: ae_render::MaterialId) -> Mesh {
    let mut mesh = Mesh::default();
    let mut indices = Vec::new();
    for i in 0..=40_u32 {
        for k in 0..=40_u32 {
            let [x, y] = [k, i].map(|n| n as f32 / 40.0 - 0.5);
            mesh.vertices.push(Vertex {
                position: [x, y, ((x * 20.0).sin() + (y * 20.0).sin()) * 0.05],
                normal: [0.0, 0.0, 1.0],
                uv: [0.0; 2],
            });
            if i < 40 && k < 40 {
                let a = i * 41 + k;
                indices.extend([a, a + 1, a + 41, a + 1, a + 42, a + 41]);
            }
        }
    }
    mesh.primitives.push(Primitive { indices, material });
    mesh
}

#[test]
fn what_is_small_in_the_picture_has_fewer_triangles() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu);
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let red = scene.add_material(color(1.0, 0.0, 0.0));
    let mesh = scene.add_mesh(&sheet(red)).unwrap();
    app.world_mut()
        .spawn((Camera::default(), Transform::IDENTITY));
    let sheet = app.world_mut().spawn(MeshInstance(mesh)).id();
    let mut levels = Vec::new();
    for (distance, scale) in [(1.0, 1.0), (40.0, 1.0), (300.0, 1.0), (300.0, 300.0)] {
        let place = Transform {
            translation: Vec3::NEG_Z * distance,
            scale: Vec3::splat(scale),
            ..Transform::IDENTITY
        };
        app.world_mut().entity_mut(sheet).insert(place);
        let picture = Picture::take(&mut app, SIZE);
        let counts = app.world().resource::<SceneBuffers>();
        let counts = counts.read_instance_counts(&gpu);
        assert_eq!(counts.iter().sum::<u32>(), 1);
        levels.push(counts.iter().position(|count| *count == 1).unwrap());
        // It is there, whichever it is.
        assert!(picture.at(512, 512)[0] > 20, "{distance}");
    }
    // What is far but large needs all of them.
    assert!(levels[0] == 0 && levels[3] == 0, "{levels:?}");
    assert!(levels[1] > 0 && levels[2] > levels[1], "{levels:?}");
}
