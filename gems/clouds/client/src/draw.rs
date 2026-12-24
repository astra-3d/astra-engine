//! The textures and passes of clouds.

use std::sync::{Arc, Mutex};

use ae_gem_atmosphere_client::{AIR_PASS, AIR_WGSL, AirOnGpu, ClearLight, SKY_PASS};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    COLOR_FORMAT, COLOR_TEXTURE, DEPTH_TEXTURE, OPAQUE_PASS, PassContext, Rays, SEE_THROUGH_PASS,
    SunShade, View, Wgsl, wgpu, wgsl,
};
use astra_engine_client::world::SECTOR_SIZE;

use crate::reflect::{REFLECT_PASS, REFLECT_RAYS_PASS, Reflection};
use crate::{CloudDrift, CloudMap, CloudQuality, Clouds, SPREAD};

/// As in `shape.wgsl`.
const PERIOD: f64 = 131_072.0;
const SHAPE: Wgsl = wgsl!("shape.wgsl");
/// Follows a ray.
const MARCH: Wgsl = wgsl!("march.wgsl");
pub const LIGHT_SIZE: [u32; 3] = [128 * SunShade::LEVELS, 128, 32];
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// In high quality, the kept picture of the clouds has no more pixels than this.
const KEPT_PIXELS: f32 = 1520.0 * 855.0;
/// And in low quality.
const LOW_PIXELS: f32 = 960.0 * 540.0;
/// Screens up to this size get more rays per pixel.
const SMALL_PICTURE: f32 = 1_100_000.0;
/// How much longer steps are in high quality. Frames start them at other places, so what one
/// misses the next ones find.
const ROUGH: f32 = 2.0;
/// Of how many rays a pixel is the average, if nothing moves.
const PATIENCE: f32 = 16.0;

/// Clouds rise through their pattern so fast, in metres per second, which changes their shape.
const RISE: f64 = 1.5;

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Uniform {
    origin: [f32; 3],
    altitude: f32,
    bottom: f32,
    thick: f32,
    coverage: f32,
    kind: f32,
    density: f32,
    rain: f32,
    high: f32,
    high_altitude: f32,
    step: f32,
    steps: u32,
    pub frame: u32,
    rough: f32,
    sky: [f32; 3],
    spread: f32,
    pub offset: [u32; 2],
    is_kept: u32,
    has_map: u32,
    moved: [f32; 3],
    map_size: f32,
    last_corner: [f32; 3],
    map_x: f32,
    last_across: [f32; 3],
    map_z: f32,
    last_down: [f32; 3],
    pub pixel: f32,
    ground: [f32; 3],
    pub cell: u32,
    high_heaps: f32,
    high_veil: f32,
    high_dense: f32,
    high_count: f32,
    level: u32,
    high_rows: f32,
    kept_size: [f32; 2],
    patience: f32,
    travels: f32,
    padding: [f32; 2],
}

/// The textures that a size of the screen needs.
struct Targets {
    /// Of the kept picture.
    size: [u32; 2],
    cell: u32,
    /// Light and distances of the new rays.
    new: [wgpu::TextureView; 2],
    /// The same for the kept picture, which is read from one and written to the other. Its
    /// distances have one pixel for each ray, and so has what is known about them.
    kept: [[wgpu::TextureView; 3]; 2],
}

/// The last picture.
#[derive(Clone, Copy)]
struct Last {
    camera: Position,
    rays: Rays,
    drift: CloudDrift,
    clouds: Clouds,
    sun: Vec3,
    /// How many frames ago the weather or the sun changed.
    calm_for: u32,
}

/// What the light in the clouds was made for.
#[derive(Clone, Copy, PartialEq)]
struct Lit {
    clouds: Clouds,
    map: Option<(Position, f32)>,
    /// The middle of its volume, counted in the clouds, in steps of the widest level.
    step: [i64; 2],
}

#[derive(Default)]
struct State {
    lit: Option<Lit>,
    /// The level of the light that is made in this frame, or their number for all.
    level: u32,
    targets: Option<Targets>,
    last: Option<Last>,
    frame: u32,
    /// Whether there is anything to draw in this frame.
    is_on: bool,
}

/// A painted map on the GPU.
#[derive(Resource)]
pub struct MapOnGpu(pub wgpu::TextureView);

pub struct Drawing {
    uniform: wgpu::Buffer,
    repeat: wgpu::Sampler,
    clamp: wgpu::Sampler,
    shapes: wgpu::TextureView,
    details: wgpu::TextureView,
    weathers: wgpu::TextureView,
    sheets: wgpu::TextureView,
    pub lights: wgpu::TextureView,
    light: wgpu::ComputePipeline,
    shade: wgpu::RenderPipeline,
    /// For weather with nothing but ice, and with 1 for a volume and 2 for small heaps added.
    trace: [wgpu::ComputePipeline; 4],
    keep: wgpu::ComputePipeline,
    show: wgpu::RenderPipeline,
    reflection: Reflection,
    state: Mutex<State>,
}

pub fn start(
    mut commands: Commands,
    gpu: Res<Gpu>,
    air: Res<AirOnGpu>,
    mut graph: ResMut<RenderGraph>,
) {
    let [color, depth] = [COLOR_TEXTURE, DEPTH_TEXTURE]
        .map(|name| graph.find(name).expect("the scene has this texture"));
    let nothing = texture(
        &gpu,
        "no map",
        [1, 1, 1],
        wgpu::TextureFormat::Rgba8Unorm,
        1,
    );
    commands.insert_resource(MapOnGpu(whole(&nothing)));
    let drawing = Arc::new(Drawing::new(&gpu, &air));
    let mine = drawing.clone();
    graph.add(
        Pass::new("cloud light")
            .before(AIR_PASS)
            .before(OPAQUE_PASS)
            .always()
            .run(move |world, cx| {
                if mine.prepare(world, cx) {
                    mine.light(world, cx);
                }
            }),
    );
    let mine = drawing.clone();
    graph.add(
        Pass::new(REFLECT_PASS)
            .after("cloud light")
            .before(AIR_PASS)
            .always()
            .run(move |world, cx| mine.reflection.show(&mine, world, cx)),
    );
    let mine = drawing.clone();
    graph.add(
        Pass::new("cloud rays")
            .after(AIR_PASS)
            .reads(depth)
            .always()
            .run(move |world, cx| mine.trace(world, cx, depth)),
    );
    let mine = drawing.clone();
    graph.add(
        Pass::new(REFLECT_RAYS_PASS)
            .after("cloud rays")
            .always()
            .run(move |world, cx| mine.reflection.trace(&mine, world, cx)),
    );
    let mine = drawing.clone();
    graph.add(
        Pass::new("cloud picture")
            .after("cloud rays")
            .always()
            .run(move |world, cx| mine.keep(world, cx)),
    );
    graph.add(
        Pass::new("clouds")
            .after(SKY_PASS)
            .after("cloud picture")
            .before(SEE_THROUGH_PASS)
            .reads(depth)
            .writes(color)
            .run(move |world, cx| {
                let targets = [color, depth].map(|id| cx.view(id).clone());
                drawing.show(world, cx, &targets);
            }),
    );
}

/// Sends a painted map when it has changed.
pub fn bring_map(gpu: Res<Gpu>, map: Option<Res<CloudMap>>, mut on_gpu: ResMut<MapOnGpu>) {
    let Some(map) = map.filter(|map| map.is_changed()) else {
        return;
    };
    let [width, height] = map.image.size;
    let is_whole = map.image.pixels.len() == width as usize * height as usize;
    let most = gpu.device.limits().max_texture_dimension_2d;
    if !is_whole || !(1..=most).contains(&width) || !(1..=most).contains(&height) {
        return log::error!("a cloud map of {width} x {height} pixels cannot be used");
    }
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = texture(&gpu, "cloud map", [width, height, 1], format, 1);
    gpu.queue.write_texture(
        texture.as_image_copy(),
        bytemuck::cast_slice(&map.image.pixels),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: None,
        },
        texture.size(),
    );
    on_gpu.0 = whole(&texture);
}

/// Which pixel of a cell gets its ray in this frame. Pixels that follow each other are far
/// apart, so that the picture is even at any time.
fn place_in_cell(frame: u32, cell: u32) -> [u32; 2] {
    const THREE: [u32; 9] = [4, 0, 8, 2, 6, 1, 7, 3, 5];
    const FOUR: [u32; 16] = [0, 10, 2, 8, 5, 15, 7, 13, 1, 11, 3, 9, 4, 14, 6, 12];
    let i = frame % (cell * cell);
    let place = match cell {
        3 => THREE[i as usize],
        4 => FOUR[i as usize],
        _ => i,
    };
    [place % cell, place / cell]
}

/// Whether there is anything to draw.
pub fn has_clouds(world: &World) -> bool {
    let clouds = world.resource::<Clouds>();
    clouds.coverage > 0.0 || clouds.high.coverage > 0.0 || world.contains_resource::<CloudMap>()
}

/// Which of the four programs that follow rays is right for the weather.
pub fn kind_of_rays(world: &World) -> usize {
    let clouds = world.resource::<Clouds>();
    let has_volume = clouds.coverage > 0.0 || world.contains_resource::<CloudMap>();
    let has_heaps = clouds.high.coverage > 0.0 && clouds.high.heaps > 0.0;
    usize::from(has_volume) + 2 * usize::from(has_heaps)
}

impl Uniform {
    /// The weather and the light of now around an eye, for exact rays.
    pub fn new(world: &World, eye: Position) -> Self {
        let clouds = world.resource::<Clouds>();
        let drift = world.resource::<CloudDrift>();
        let clear = world.resource::<ClearLight>();
        let map = world.get_resource::<CloudMap>();
        let sun = world.resource::<Sun>().direction.normalize_or(Vec3::Y);
        let (sky, bright) = (Vec3::from(clear.sky), Vec3::from(clear.sun));
        let hidden = clouds.hidden();
        let lit = 1.0 - 0.8 * hidden;
        let ground = Vec3::new(0.13, 0.14, 0.11) * (bright * sun.y.max(0.0) + sky) * lit;
        let origin = |sector: i32, local: f32, moved: f64| {
            (f64::from(sector) * f64::from(SECTOR_SIZE) + f64::from(local) - moved)
                .rem_euclid(PERIOD) as f32
        };
        let map_way = map.map_or(Vec3::ZERO, |map| map.middle - eye);
        Self {
            origin: [
                origin(eye.sector.x, eye.local.x, drift.moved[0]),
                (-drift.age * RISE).rem_euclid(PERIOD) as f32,
                origin(eye.sector.z, eye.local.z, drift.moved[1]),
            ],
            altitude: eye.local.y,
            bottom: clouds.bottom.max(10.0),
            thick: clouds.thick.max(50.0),
            coverage: clouds.coverage.clamp(0.0, 1.0),
            kind: clouds.kind.clamp(0.0, 1.0),
            density: clouds.density.max(0.0),
            rain: clouds.rain.clamp(0.0, 1.0),
            high: clouds.high.coverage.clamp(0.0, 1.0),
            high_altitude: clouds.high.altitude.max(100.0),
            step: (clouds.thick / 40.0).clamp(25.0, 60.0),
            steps: 200,
            rough: 1.4,
            // Between closed clouds, light has lost the blue of the sky.
            sky: sky
                .lerp(Vec3::splat(sky.element_sum() / 3.0), hidden * 0.7)
                .to_array(),
            spread: SPREAD,
            has_map: u32::from(map.is_some()),
            map_size: map.map_or(1.0, |map| map.size.max(1.0)),
            map_x: map_way.x,
            map_z: map_way.z,
            ground: ground.to_array(),
            cell: 1,
            high_heaps: clouds.high.heaps.clamp(0.0, 1.0),
            high_veil: clouds.high.veil.clamp(0.0, 1.0),
            high_dense: clouds.high.density.max(0.0),
            // The texture has 16 heaps along a side.
            high_count: (PERIOD as f32 / (clouds.high.size.max(20.0) * 16.0))
                .round()
                .max(1.0),
            high_rows: clouds.high.rows.clamp(0.0, 1.0),
            ..Self::default()
        }
    }
}

/// How long the ray through the middle of the screen is.
fn size_of_middle(rays: &Rays) -> f32 {
    (rays.corner + (rays.across + rays.down) * 0.5).length()
}

/// What a shader binds.
#[derive(Clone, Copy)]
pub enum Slot {
    Uniform,
    Sampler,
    Flat,
    Volume,
    Depth,
    FlatOut,
    VolumeOut,
}

pub fn layout(
    gpu: &Gpu,
    label: &str,
    visibility: wgpu::ShaderStages,
    slots: &[Slot],
) -> wgpu::BindGroupLayout {
    use wgpu::{BindingType, TextureViewDimension as Dimension};
    let smooth = wgpu::TextureSampleType::Float { filterable: true };
    let read = |sample_type, view_dimension| BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled: false,
    };
    let write = |view_dimension| BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format: FORMAT,
        view_dimension,
    };
    let entries: Vec<_> = (0..)
        .zip(slots)
        .map(|(binding, slot)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: match slot {
                Slot::Uniform => BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                Slot::Sampler => BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                Slot::Flat => read(smooth, Dimension::D2),
                Slot::Volume => read(smooth, Dimension::D3),
                Slot::Depth => read(wgpu::TextureSampleType::Depth, Dimension::D2),
                Slot::FlatOut => write(Dimension::D2),
                Slot::VolumeOut => write(Dimension::D3),
            },
            count: None,
        })
        .collect();
    gpu.device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &entries,
        })
}

pub fn group(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    resources: Vec<wgpu::BindingResource<'_>>,
) -> wgpu::BindGroup {
    let entries: Vec<_> = (0..)
        .zip(resources)
        .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
        .collect();
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("clouds"),
        layout,
        entries: &entries,
    })
}

pub fn texture(
    gpu: &Gpu,
    label: &str,
    [width, height, depth]: [u32; 3],
    format: wgpu::TextureFormat,
    levels: u32,
) -> wgpu::Texture {
    use wgpu::TextureUsages as Usage;
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: depth,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: match depth {
            1 => wgpu::TextureDimension::D2,
            _ => wgpu::TextureDimension::D3,
        },
        format,
        usage: Usage::STORAGE_BINDING | Usage::TEXTURE_BINDING | Usage::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

pub fn whole(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&Default::default())
}

/// Fills a texture with a shader, and its smaller versions with another one.
fn make_noise(
    gpu: &Gpu,
    module: &wgpu::ShaderModule,
    encoder: &mut wgpu::CommandEncoder,
    (label, shrink): (&str, &str),
    size: [u32; 3],
) -> wgpu::TextureView {
    let is_flat = size[2] == 1;
    let levels = size[0].ilog2() + 1;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = texture(gpu, label, size, format, levels);
    let level_view = |level| {
        texture.create_view(&wgpu::TextureViewDescriptor {
            base_mip_level: level,
            mip_level_count: Some(1),
            ..Default::default()
        })
    };
    let pipeline = |entry| {
        gpu.device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
    };
    let (first, next) = (pipeline(label), pipeline(shrink));
    let (out, input) = if is_flat { (1, 3) } else { (0, 2) };
    for level in 0..levels {
        let pipeline = if level == 0 { &first } else { &next };
        let views = [level_view(level), level_view(level.saturating_sub(1))];
        let entry = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let entries = [entry(out, &views[0]), entry(input, &views[1])];
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &pipeline.get_bind_group_layout(0),
            entries: if level == 0 { &entries[..1] } else { &entries },
        });
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        let side = size[0] >> level;
        if is_flat {
            pass.dispatch_workgroups(side.div_ceil(8), side.div_ceil(8), 1);
        } else {
            let count = side.div_ceil(4);
            pass.dispatch_workgroups(count, count, count);
        }
    }
    whole(&texture)
}

impl Drawing {
    fn new(gpu: &Gpu, air: &AirOnGpu) -> Self {
        let device = &gpu.device;
        let module = gpu.shader("cloud noise", &[wgsl!("noise.wgsl")]);
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut noise = |names, size| make_noise(gpu, &module, &mut encoder, names, size);
        let shapes = noise(("shape", "shrink_volume"), [128; 3]);
        let details = noise(("detail", "shrink_volume"), [64; 3]);
        let weathers = noise(("weather", "shrink_map"), [512, 512, 1]);
        let sheets = noise(("sheet", "shrink_map"), [1024, 1024, 1]);
        gpu.queue.submit([encoder.finish()]);

        let sampler = |label, address| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(label),
                address_mode_u: address,
                address_mode_v: address,
                address_mode_w: address,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            })
        };
        let compute_with =
            |name: &'static str, last: &[Wgsl], more: &[Slot], constants: &[(&str, f64)]| {
                let slots = [&SHAPE_SLOTS[..], more].concat();
                let own = layout(gpu, name, wgpu::ShaderStages::COMPUTE, &slots);
                let parts = [&AIR_WGSL[..], &[SHAPE], last].concat();
                let module = gpu.shader(name, &parts);
                let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some(name),
                    bind_group_layouts: &[Some(&air.layout), Some(&own)],
                    immediate_size: 0,
                });
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(name),
                    layout: Some(&layout),
                    module: &module,
                    entry_point: Some(name),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants,
                        ..Default::default()
                    },
                    cache: None,
                })
            };
        let compute = |name, last, more: &[Slot]| compute_with(name, &[last], more, &[]);
        // For weather with nothing but ice, and with 1 for a volume and 2 for small heaps added.
        let rays = |name, last, more: &[Slot], grows| {
            [0, 1, 2, 3].map(|kind| {
                let constants = [
                    ("HAS_VOLUME", f64::from(kind & 1)),
                    ("HAS_HEAPS", f64::from(kind >> 1)),
                    ("GROWS", grows),
                ];
                compute_with(name, &[MARCH, last], more, &constants)
            })
        };
        let draw = |name, parts: &[Wgsl], groups: &[Option<&wgpu::BindGroupLayout>], target| {
            let module = gpu.shader(name, parts);
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(name),
                bind_group_layouts: groups,
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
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
                    targets: &[Some(target)],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let seen = wgpu::ShaderStages::FRAGMENT;
        let shade_layout = layout(gpu, "cloud shade", seen, &[Slot::Volume, Slot::Sampler]);
        let shade = draw(
            "cloud shade",
            &[wgsl!("shade_map.wgsl")],
            &[Some(&shade_layout)],
            SunShade::FORMAT.into(),
        );
        let slots = [Slot::Flat, Slot::Flat, Slot::Depth];
        let show_layout = layout(gpu, "clouds", seen, &slots);
        let over = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::SrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let show = draw(
            "clouds",
            &[&AIR_WGSL[..], &[wgsl!("show.wgsl")]].concat(),
            &[Some(&air.layout), Some(&show_layout)],
            wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend: Some(wgpu::BlendState {
                    color: over,
                    alpha: over,
                }),
                write_mask: wgpu::ColorWrites::COLOR,
            },
        );
        Self {
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("clouds"),
                size: size_of::<Uniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            repeat: sampler("cloud noise", wgpu::AddressMode::Repeat),
            clamp: sampler("cloud light", wgpu::AddressMode::ClampToEdge),
            shapes,
            details,
            weathers,
            sheets,
            lights: whole(&texture(gpu, "cloud light", LIGHT_SIZE, FORMAT, 1)),
            light: compute("light", wgsl!("light.wgsl"), &[Slot::VolumeOut]),
            shade,
            trace: rays(
                "trace",
                wgsl!("trace.wgsl"),
                &[Slot::Volume, Slot::Depth, Slot::FlatOut, Slot::FlatOut],
                0.0,
            ),
            reflection: Reflection::new(
                gpu,
                air,
                rays(
                    "reflected",
                    wgsl!("reflect.wgsl"),
                    &[Slot::Volume, Slot::Flat, Slot::FlatOut, Slot::FlatOut],
                    0.0,
                ),
            ),
            keep: compute(
                "keep",
                wgsl!("keep.wgsl"),
                &[
                    Slot::Flat,
                    Slot::Flat,
                    Slot::Flat,
                    Slot::Flat,
                    Slot::FlatOut,
                    Slot::FlatOut,
                    Slot::Flat,
                    Slot::FlatOut,
                ],
            ),
            show,
            state: Mutex::new(State::default()),
        }
    }

    /// The group of a compute pipeline: what all of them need, and these.
    fn group(
        &self,
        world: &World,
        gpu: &Gpu,
        pipeline: &wgpu::ComputePipeline,
        more: &[&wgpu::TextureView],
    ) -> wgpu::BindGroup {
        self.group_with(world, gpu, &self.uniform, pipeline, more)
    }

    /// The same with other values.
    pub fn group_with(
        &self,
        world: &World,
        gpu: &Gpu,
        uniform: &wgpu::Buffer,
        pipeline: &wgpu::ComputePipeline,
        more: &[&wgpu::TextureView],
    ) -> wgpu::BindGroup {
        let map = &world.resource::<MapOnGpu>().0;
        let mut resources = vec![
            uniform.as_entire_binding(),
            wgpu::BindingResource::Sampler(&self.repeat),
        ];
        let textures = [
            &self.shapes,
            &self.details,
            &self.weathers,
            map,
            &self.sheets,
        ];
        let textures = textures.into_iter().chain(more.iter().copied());
        resources.extend(textures.map(wgpu::BindingResource::TextureView));
        group(gpu, &pipeline.get_bind_group_layout(1), resources)
    }

    /// Writes the values for this frame. Returns whether there are clouds.
    fn prepare(&self, world: &World, cx: &PassContext<'_>) -> bool {
        let mut state = self.state.lock().expect("no panic while held");
        let state = &mut *state;
        let clouds = world.resource::<Clouds>();
        let map = world.get_resource::<CloudMap>();
        let view = View::of_frame(world, cx.size).filter(|_| has_clouds(world));
        state.is_on = view.is_some();
        let Some(view) = view else {
            state.last = None;
            state.lit = None;
            return false;
        };
        let pixels = (cx.size[0] * cx.size[1]) as f32;
        let (part, cell, steps, step, rough) = match world.resource::<CloudQuality>() {
            CloudQuality::Low => ((LOW_PIXELS / pixels).sqrt().min(0.5), 3, 64, 1.0, ROUGH),
            // A small picture gets more rays per pixel, for about the same cost. Clouds are
            // soft, so a large one keeps them with fewer pixels than the screen has.
            CloudQuality::High => {
                let cell = if pixels <= SMALL_PICTURE { 3 } else { 4 };
                ((KEPT_PIXELS / pixels).sqrt().min(1.0), cell, 96, 1.0, ROUGH)
            }
            CloudQuality::Film => (1.0, 1, 400, 0.5, 1.0),
        };
        let kept = cx
            .size
            .map(|side| ((side as f32 * part).round() as u32).max(1));
        let is_other = |t: &Targets| t.size != kept || t.cell != cell;
        if state.targets.as_ref().is_none_or(is_other) {
            state.targets = Some(Targets::new(cx.gpu, kept, cell));
            state.last = None;
        }
        let drift = *world.resource::<CloudDrift>();
        let (camera, rays) = (view.position(), view.rays());
        let now = Last {
            camera,
            rays,
            drift,
            clouds: *clouds,
            sun: world.resource::<Sun>().direction.normalize_or(Vec3::Y),
            calm_for: 0,
        };
        let last = state.last.replace(now);
        state.frame = state.frame.wrapping_add(1);
        let blown = |last: &Last| {
            let [x, z] = [0, 1].map(|i| (drift.moved[i] - last.drift.moved[i]) as f32);
            (camera - last.camera) - Vec3::new(x, 0.0, z)
        };
        // After a jump nothing of the last picture fits.
        let last = last.filter(|last| {
            let zoom = rays.down.length() / last.rays.down.length();
            blown(last).length() < 2_000.0 && (0.8..1.25).contains(&zoom)
        });
        let before = last.unwrap_or(now);
        let sun = now.sun;
        // An average of many rays would lag behind a change of the weather or the light.
        // After it, all rays must have looked twice, or what was there before would stay for long.
        let calm_for = match before.clouds == now.clouds && before.sun.distance(sun) < 2e-4 {
            true => before.calm_for.saturating_add(1),
            false => 0,
        };
        if let Some(now) = &mut state.last {
            now.calm_for = calm_for;
        }
        let is_calm = calm_for > 2 * cell * cell;
        let has_light = clouds.makes_shade() || map.is_some();
        let area = world.resource::<SunShade>().area;
        let lit = area.filter(|_| has_light).map(|area| {
            let grid = SunShade::grid(SPREAD, LIGHT_SIZE[1]);
            let step = |sector: i32, local: f32, moved: f64| {
                let place = f64::from(sector) * f64::from(SECTOR_SIZE) + f64::from(local) - moved;
                (place / grid).round() as i64
            };
            let (sector, local) = (area.center.sector, area.center.local);
            Lit {
                clouds: *clouds,
                map: map.map(|map| (map.middle, map.size)),
                step: [
                    step(sector.x, local.x, drift.moved[0]),
                    step(sector.z, local.z, drift.moved[1]),
                ],
            }
        });
        state.level = if lit.is_some() && state.lit == lit {
            state.frame % SunShade::LEVELS
        } else {
            SunShade::LEVELS
        };
        state.lit = lit;
        let pixel = rays.down.length() / size_of_middle(&rays) / kept[1] as f32;
        // By how many pixels it moves something that is a kilometre away.
        let travels = (camera - before.camera).length() / 1_000.0 / pixel;
        let travels = if is_calm {
            (travels * 2.0 - 0.1).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let weather = Uniform::new(world, camera);
        let uniform = Uniform {
            altitude: camera.local.y.clamp(1.0, 90_000.0),
            step: weather.step * step,
            steps,
            frame: state.frame,
            // Flat layers are soft.
            rough: rough * (1.0 + 0.4 * (1.0 - clouds.kind * 3.0).clamp(0.0, 1.0)),
            offset: place_in_cell(state.frame, cell),
            is_kept: u32::from(last.is_some()),
            moved: blown(&before).to_array(),
            last_corner: before.rays.corner.to_array(),
            last_across: before.rays.across.to_array(),
            last_down: before.rays.down.to_array(),
            pixel,
            cell,
            level: state.level,
            kept_size: kept.map(|side| side as f32),
            patience: PATIENCE,
            travels,
            ..weather
        };
        let bytes = bytemuck::bytes_of(&uniform);
        cx.gpu.queue.write_buffer(&self.uniform, 0, bytes);
        has_light
    }

    fn light(&self, world: &World, cx: &mut PassContext<'_>) {
        let own = self.group(world, cx.gpu, &self.light, &[&self.lights]);
        let timing = cx.compute_timing();
        let mut pass = cx.encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("cloud light"),
            timestamp_writes: timing,
        });
        pass.set_pipeline(&self.light);
        pass.set_bind_group(0, &world.resource::<AirOnGpu>().group, &[]);
        pass.set_bind_group(1, &own, &[]);
        // One level is as wide as it is high.
        let level = self.state.lock().expect("no panic while held").level;
        let width = if level == SunShade::LEVELS {
            LIGHT_SIZE[0]
        } else {
            LIGHT_SIZE[1]
        };
        pass.dispatch_workgroups(width.div_ceil(8), LIGHT_SIZE[1].div_ceil(8), 1);
        drop(pass);

        let own = group(
            cx.gpu,
            &self.shade.get_bind_group_layout(0),
            vec![
                wgpu::BindingResource::TextureView(&self.lights),
                wgpu::BindingResource::Sampler(&self.clamp),
            ],
        );
        let mut pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("cloud shade"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &world.resource::<SunShade>().map,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.shade);
        pass.set_bind_group(0, &own, &[]);
        pass.draw(0..3, 0..1);
    }

    fn trace(
        &self,
        world: &World,
        cx: &mut PassContext<'_>,
        depth: astra_engine_client::render::TargetId,
    ) {
        let state = self.state.lock().expect("no panic while held");
        let Some(targets) = state.targets.as_ref().filter(|_| state.is_on) else {
            return;
        };
        let depth = cx.view(depth).clone();
        let more = [&self.lights, &depth, &targets.new[0], &targets.new[1]];
        let trace = &self.trace[kind_of_rays(world)];
        let own = self.group(world, cx.gpu, trace, &more);
        self.dispatch(world, cx, (trace, &own), &targets.new[0]);
    }

    fn keep(&self, world: &World, cx: &mut PassContext<'_>) {
        let state = self.state.lock().expect("no panic while held");
        let Some(targets) = state.targets.as_ref().filter(|_| state.is_on) else {
            return;
        };
        let [new_color, new_ways] = &targets.new;
        let (old, out) = targets.kept(state.frame);
        let more = [
            new_color, new_ways, &old[0], &old[1], &out[0], &out[1], &old[2], &out[2],
        ];
        let own = self.group(world, cx.gpu, &self.keep, &more);
        self.dispatch(world, cx, (&self.keep, &own), new_color);
    }

    /// Runs a shader for all pixels of a target.
    fn dispatch(
        &self,
        world: &World,
        cx: &mut PassContext<'_>,
        (pipeline, own): (&wgpu::ComputePipeline, &wgpu::BindGroup),
        target: &wgpu::TextureView,
    ) {
        let timing = cx.compute_timing();
        let mut pass = cx.encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("clouds"),
            timestamp_writes: timing,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &world.resource::<AirOnGpu>().group, &[]);
        pass.set_bind_group(1, own, &[]);
        let size = target.texture().size();
        pass.dispatch_workgroups(size.width.div_ceil(8), size.height.div_ceil(8), 1);
    }

    fn show(
        &self,
        world: &World,
        cx: &mut PassContext<'_>,
        [color, depth]: &[wgpu::TextureView; 2],
    ) {
        let state = self.state.lock().expect("no panic while held");
        let Some(targets) = state.targets.as_ref().filter(|_| state.is_on) else {
            return;
        };
        let (_, kept) = targets.kept(state.frame);
        let own = group(
            cx.gpu,
            &self.show.get_bind_group_layout(1),
            [&kept[0], &kept[1], depth]
                .map(wgpu::BindingResource::TextureView)
                .into(),
        );
        let timing = cx.timing();
        let mut pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("clouds"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            timestamp_writes: timing,
            ..Default::default()
        });
        pass.set_pipeline(&self.show);
        pass.set_bind_group(0, &world.resource::<AirOnGpu>().group, &[]);
        pass.set_bind_group(1, &own, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// What all compute shaders of clouds bind, as in `shape.wgsl`.
const SHAPE_SLOTS: [Slot; 7] = [
    Slot::Uniform,
    Slot::Sampler,
    Slot::Volume,
    Slot::Volume,
    Slot::Flat,
    Slot::Flat,
    Slot::Flat,
];

impl Targets {
    fn new(gpu: &Gpu, size: [u32; 2], cell: u32) -> Self {
        let make = |label, cell: u32| {
            let [width, height] = size.map(|side| side.div_ceil(cell));
            whole(&texture(gpu, label, [width, height, 1], FORMAT, 1))
        };
        let kept = || {
            [
                make("kept clouds", 1),
                make("kept ways", cell),
                make("kept state", cell),
            ]
        };
        Self {
            size,
            cell,
            new: [make("cloud rays", cell), make("cloud ways", cell)],
            kept: [kept(), kept()],
        }
    }

    /// The last picture, and the one that this frame makes.
    fn kept(&self, frame: u32) -> (&[wgpu::TextureView; 3], &[wgpu::TextureView; 3]) {
        let [a, b] = &self.kept;
        if frame.is_multiple_of(2) {
            (a, b)
        } else {
            (b, a)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pixel_of_a_cell_gets_its_turn() {
        for cell in 1..=4 {
            let mut all: Vec<_> = (7..7 + cell * cell)
                .map(|i| place_in_cell(i, cell))
                .collect();
            all.sort_unstable();
            all.dedup();
            assert_eq!(all.len() as u32, cell * cell);
            assert!(all.iter().flatten().all(|i| *i < cell));
        }
    }
}
