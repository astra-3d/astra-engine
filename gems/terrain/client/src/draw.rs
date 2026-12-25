//! The pass that draws the land.

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

use ae_gem_terrain::{PAGE_QUADS, Relief};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    COLOR_FORMAT, COLOR_TEXTURE, DEPTH_TEXTURE, KIND_WGSL, Kind, LIGHT_WGSL, LIGHTS_WGSL,
    LocalLights, NO_LIGHTS_WGSL, OPAQUE_PASS, REST_PASS, SCENE_WGSL, SEE_THROUGH_PASS, SHADE_WGSL,
    SHADOW_WGSL, SURFACE_WGSL, SceneBuffers, SunShade, SunShadow, View, WaitsForKinds, wgpu, wgsl,
};

use crate::select::{Patch, select};
use crate::stream::{Pool, Terrain, eye};
use crate::{LandMaterial, Settings};

/// More are never needed: the test in `select.rs` finds fewer in all directions together.
const MAX_PATCHES: usize = 2_000;

/// Points along a side of the grid, with the skirt.
const SIDE: u16 = PAGE_QUADS as u16 / 2 + 3;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    colors: [[f32; 4]; 8],
    floor: f32,
    step: f32,
    above: f32,
    wet_level: f32,
    wet_reach: f32,
    material: u32,
    padding: [f32; 2],
}

pub struct Drawing {
    pipeline: wgpu::RenderPipeline,
    /// For pictures in which there are lamps.
    with_lamps: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    view: wgpu::Buffer,
    uniform: wgpu::Buffer,
    patches: wgpu::Buffer,
    /// The numbers from 0 on, one for each patch.
    numbers: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    list: Vec<Patch>,
    values: Uniform,
    layout: wgpu::BindGroupLayout,
    /// What it needs to be drawn with a material.
    looks: Looks,
}

fn indices() -> Vec<u16> {
    let quad = |x: u16, z: u16| {
        let a = z * SIDE + x;
        let (b, c, d) = (a + 1, a + SIDE, a + SIDE + 1);
        // Joined from `a` to `d`, as `Relief` expects.
        [a, c, d, a, d, b]
    };
    let quads = (0..SIDE - 1).flat_map(|z| (0..SIDE - 1).map(move |x| (x, z)));
    quads.flat_map(|(x, z)| quad(x, z)).collect()
}

impl Drawing {
    pub fn new(
        gpu: &Gpu,
        (shade, shadow): (&SunShade, &SunShadow),
        lights: &LocalLights,
        pool: &Pool,
        colors: &[[f32; 3]; 8],
    ) -> Self {
        use wgpu::BufferUsages as Usage;
        let buffer = |label, size: usize, usage| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: usage | Usage::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let filled = |label, bytes: &[u8], usage| {
            let buffer = buffer(label, bytes.len(), usage);
            gpu.queue.write_buffer(&buffer, 0, bytes);
            buffer
        };
        let numbers: Vec<u32> = (0..MAX_PATCHES as u32).collect();
        let indices = indices();
        let layout = layout(gpu);
        let [pipeline, with_lamps] = [None, Some(lights.layout())].map(|lamps| {
            let groups = [Some(&layout), None, None, lamps];
            let module = gpu.shader(
                "terrain",
                &[
                    SCENE_WGSL,
                    SHADE_WGSL,
                    SHADOW_WGSL,
                    LIGHT_WGSL,
                    lamps.map_or(NO_LIGHTS_WGSL, |_| LIGHTS_WGSL),
                    wgsl!("terrain.wgsl"),
                ],
            );
            pipeline(gpu, &module, "fragment", groups)
        });
        let view = buffer("terrain view", size_of_view(), Usage::UNIFORM);
        let uniform = buffer("terrain", size_of::<Uniform>(), Usage::UNIFORM);
        let size = MAX_PATCHES * size_of::<Patch>();
        let patches = buffer("terrain patches", size, Usage::STORAGE);
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("terrain"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let views = pool.views();
        let mut entries = vec![
            view.as_entire_binding(),
            uniform.as_entire_binding(),
            patches.as_entire_binding(),
        ];
        entries.extend(views.iter().map(wgpu::BindingResource::TextureView));
        entries.push(wgpu::BindingResource::Sampler(&sampler));
        let entries: Vec<_> = (0..)
            .zip(entries)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .chain(shade.entries(8))
            .chain(shadow.entries(10))
            .collect();
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain"),
            layout: &layout,
            entries: &entries,
        });
        Self {
            layout,
            looks: Looks::default(),
            group,
            view,
            uniform,
            patches,
            numbers: filled(
                "terrain numbers",
                bytemuck::cast_slice(&numbers),
                Usage::VERTEX,
            ),
            index_count: indices.len() as u32,
            indices: filled(
                "terrain indices",
                bytemuck::cast_slice(&indices),
                Usage::INDEX,
            ),
            pipeline,
            with_lamps,
            list: Vec::with_capacity(MAX_PATCHES),
            values: Uniform {
                colors: colors.map(|[r, g, b]| [r, g, b, 0.0]),
                floor: 0.0,
                step: 0.0,
                above: 0.0,
                wet_level: 0.0,
                wet_reach: 0.0,
                material: 0,
                padding: [0.0; 2],
            },
        }
    }

    /// Chooses what is drawn, and sends it to the GPU.
    fn prepare(&mut self, world: &World, gpu: &Gpu, view: &View) {
        let terrain = world.resource::<Terrain>();
        let scale = terrain.scale();
        (self.values.floor, self.values.step) = (scale.floor, scale.step);
        let eye = eye(view, world.resource::<Relief>(), scale.empty);
        select(eye, Some(view), &|id| terrain.page(id), &mut self.list);
        self.list.truncate(MAX_PATCHES);
        self.values.above = eye.above;
        let wet = world.resource::<crate::WetGround>();
        // Relative to the camera, like places in the shader.
        self.values.wet_level = wet.level - view.position().local.y;
        self.values.wet_reach = wet.reach.max(0.0);
        self.values.material = self.looks.update(world, gpu, &self.layout);
        let write = |buffer, bytes: &[u8]| gpu.queue.write_buffer(buffer, 0, bytes);
        write(&self.view, view.uniform());
        write(&self.uniform, bytemuck::bytes_of(&self.values));
        write(&self.patches, bytemuck::cast_slice(&self.list));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, world: &World, gpu: &Gpu) {
        let lights = world.resource::<LocalLights>();
        let mut pipelines = [&self.pipeline, &self.with_lamps];
        if let Some(own) = &self.looks.ready
            && let Some([materials, textures]) =
                world.resource::<SceneBuffers>().material_groups(gpu)
        {
            pipelines = own.each_ref();
            pass.set_bind_group(1, &textures, &[]);
            pass.set_bind_group(2, &materials, &[]);
        }
        let has_lamps = lights.count() > 0;
        pass.set_pipeline(pipelines[usize::from(has_lamps)]);
        if has_lamps {
            pass.set_bind_group(LocalLights::GROUP, lights.group(), &[]);
        }
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_vertex_buffer(0, self.numbers.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..self.index_count, 0, 0..self.list.len() as u32);
    }
}

fn size_of_view() -> usize {
    let nowhere = (Sector::ORIGIN, &Transform::IDENTITY);
    let view = View::new(&Camera::default(), nowhere, &Sun::default(), [1, 1]);
    view.uniform().len()
}

pub fn add_pass(graph: &mut RenderGraph) {
    // Made once there is some land.
    let drawing: Mutex<Option<Drawing>> = Mutex::new(None);
    let color = graph
        .find(COLOR_TEXTURE)
        .expect("the scene has a color texture");
    let depth = graph
        .find(DEPTH_TEXTURE)
        .expect("the scene has a depth texture");
    graph.add(
        Pass::new("terrain")
            .writes(color)
            .writes(depth)
            .after(OPAQUE_PASS)
            .before(REST_PASS)
            .before(SEE_THROUGH_PASS)
            .run(move |world, cx| {
                let Some(view) = View::of_frame(world, cx.size) else {
                    return;
                };
                let Some(pool) = world.resource::<Terrain>().shown_pool() else {
                    return;
                };
                let mut drawing = drawing.lock().expect("no panic while held");
                let drawing = drawing.get_or_insert_with(|| {
                    let shade = world.resource::<SunShade>();
                    let shadow = world.resource::<SunShadow>();
                    let lights = world.resource::<LocalLights>();
                    let colors = &world.resource::<Settings>().0.colors;
                    Drawing::new(cx.gpu, (shade, shadow), lights, pool, colors)
                });
                drawing.prepare(world, cx.gpu, &view);
                let (color, depth) = (cx.view(color).clone(), cx.view(depth).clone());
                let timing = cx.timing();
                let mut pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("terrain"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &color,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: timing,
                    ..Default::default()
                });
                drawing.draw(&mut pass, world, cx.gpu);
            }),
    );
}

fn layout(gpu: &Gpu) -> wgpu::BindGroupLayout {
    use wgpu::{BindingType, BufferBindingType, ShaderStages, TextureSampleType};
    let buffer = |ty| BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let texture = |sample_type| BindingType::Texture {
        sample_type,
        view_dimension: wgpu::TextureViewDimension::D2Array,
        multisampled: false,
    };
    let smooth = TextureSampleType::Float { filterable: true };
    let types = [
        buffer(BufferBindingType::Uniform),
        buffer(BufferBindingType::Uniform),
        buffer(BufferBindingType::Storage { read_only: true }),
        texture(TextureSampleType::Uint),
        texture(smooth),
        texture(smooth),
        texture(smooth),
        BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
    ];
    let mut binding = 0;
    let mut entries = Vec::from(types.map(|ty| {
        binding += 1;
        wgpu::BindGroupLayoutEntry {
            binding: binding - 1,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        }
    }));
    entries.extend(SunShade::layout(8, ShaderStages::FRAGMENT));
    entries.extend(SunShadow::layout(10, ShaderStages::FRAGMENT));
    gpu.device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain"),
            entries: &entries,
        })
}

/// Without lamps, and with them.
type Pair = [wgpu::RenderPipeline; 2];

/// The pipelines for land with a material. They are made beside the game, and until they are
/// ready, the land looks as before.
#[derive(Default)]
struct Looks {
    ready: Option<Pair>,
    /// The code that they were asked for with last.
    asked: Option<Arc<str>>,
    comes: Option<Mutex<Receiver<Result<Pair, String>>>>,
}

impl Looks {
    /// Asks for what is new, and takes what is ready. Returns the number of the material.
    fn update(&mut self, world: &World, gpu: &Gpu, own: &wgpu::BindGroupLayout) -> u32 {
        let material = world.resource::<LandMaterial>().0;
        let Some(material) = material else {
            *self = Self::default();
            return 0;
        };
        let (_, kind) = world.resource::<Scene>().look_of(material);
        let is_same = |asked: &Arc<str>| Arc::ptr_eq(asked, &kind.wgsl);
        // Only one at a time, as somebody may be pulling at a value.
        if self.comes.is_none() && !self.asked.as_ref().is_some_and(is_same) {
            self.asked = Some(Arc::clone(&kind.wgsl));
            let [_, textures] = world.resource::<SceneBuffers>().draw_layouts();
            let materials = world.resource::<SceneBuffers>().material_layout();
            let lamps = world.resource::<LocalLights>().layout();
            let groups = [own, textures, materials, lamps].map(Clone::clone);
            let (gpu, kind) = (gpu.clone(), kind.clone());
            let (ready, comes) = channel();
            let make = move || {
                // Nobody may want it any more.
                _ = ready.send(with_material(&gpu, &kind, &groups));
            };
            let thread = std::thread::Builder::new().name("land material".into());
            if thread.spawn(make).is_ok() {
                self.comes = Some(Mutex::new(comes));
            }
        }
        if let Some(comes) = &self.comes {
            let comes = comes.lock().expect("no panic while held");
            let made = if world.contains_resource::<WaitsForKinds>() {
                comes.recv().ok()
            } else {
                comes.try_recv().ok()
            };
            drop(comes);
            if let Some(made) = made {
                self.comes = None;
                match made {
                    Ok(pair) => self.ready = Some(pair),
                    Err(error) => log::error!("the material of the land: {error}"),
                }
            }
        }
        material.word()
    }
}

fn with_material(
    gpu: &Gpu,
    kind: &Kind,
    groups: &[wgpu::BindGroupLayout; 4],
) -> Result<Pair, String> {
    let wgsl = kind.solid_wgsl();
    let make = |has_lamps: bool| -> Result<_, String> {
        let lamps = if has_lamps {
            LIGHTS_WGSL
        } else {
            NO_LIGHTS_WGSL
        };
        let parts = [
            SCENE_WGSL,
            SHADE_WGSL,
            SHADOW_WGSL,
            LIGHT_WGSL,
            lamps,
            SURFACE_WGSL,
            KIND_WGSL,
            wgsl!("terrain.wgsl"),
            wgsl!("look.wgsl"),
        ];
        let module = gpu.try_shader("terrain", &parts, &wgsl)?;
        let mut groups = groups.each_ref().map(Some);
        groups[3] = groups[3].filter(|_| has_lamps);
        Ok(pipeline(gpu, &module, "fragment_look", groups))
    };
    Ok([make(false)?, make(true)?])
}

fn pipeline(
    gpu: &Gpu,
    module: &wgpu::ShaderModule,
    fragment: &str,
    groups: [Option<&wgpu::BindGroupLayout>; 4],
) -> wgpu::RenderPipeline {
    let used = groups
        .iter()
        .rposition(Option::is_some)
        .map_or(0, |i| i + 1);
    let layout = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("terrain"),
            bind_group_layouts: &groups[..used],
            immediate_size: 0,
        });
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("terrain"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 4,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Uint32],
                })],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(fragment),
                compilation_options: Default::default(),
                targets: &[Some(COLOR_FORMAT.into())],
            }),
            multiview_mask: None,
            cache: None,
        })
}
