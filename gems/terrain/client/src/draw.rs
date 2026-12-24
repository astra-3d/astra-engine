//! The pass that draws the land.

use std::sync::Mutex;

use ae_gem_terrain::{PAGE_QUADS, Relief, Scale};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    COLOR_FORMAT, COLOR_TEXTURE, DEPTH_TEXTURE, LIGHT_WGSL, LIGHTS_WGSL, LocalLights,
    NO_LIGHTS_WGSL, OPAQUE_PASS, SCENE_WGSL, SEE_THROUGH_PASS, SHADE_WGSL, SunShade, View, wgpu,
    wgsl,
};

use crate::TerrainGem;
use crate::select::{Patch, select};
use crate::stream::{Pool, Terrain, eye};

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
    padding: [f32; 3],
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
    scale: Scale,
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
        shade: &SunShade,
        lights: &LocalLights,
        pool: &Pool,
        settings: &TerrainGem,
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
        let pipeline = pipeline(gpu, &layout, None, COLOR_FORMAT);
        let with_lamps = self::pipeline(gpu, &layout, Some(lights), COLOR_FORMAT);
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
            .collect();
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain"),
            layout: &layout,
            entries: &entries,
        });
        let scale = settings.land.scale();
        Self {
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
                colors: settings.colors.map(|[r, g, b]| [r, g, b, 0.0]),
                floor: scale.floor,
                step: scale.step,
                above: 0.0,
                wet_level: 0.0,
                wet_reach: 0.0,
                padding: [0.0; 3],
            },
            scale,
        }
    }

    /// Chooses what is drawn, and sends it to the GPU.
    fn prepare(&mut self, world: &World, gpu: &Gpu, view: &View) {
        let terrain = world.resource::<Terrain>();
        let eye = eye(view, world.resource::<Relief>(), self.scale.empty);
        select(eye, Some(view), &|id| terrain.page(id), &mut self.list);
        self.list.truncate(MAX_PATCHES);
        self.values.above = eye.above;
        let wet = world.resource::<crate::WetGround>();
        // Relative to the camera, like places in the shader.
        self.values.wet_level = wet.level - view.position().local.y;
        self.values.wet_reach = wet.reach.max(0.0);
        let write = |buffer, bytes: &[u8]| gpu.queue.write_buffer(buffer, 0, bytes);
        write(&self.view, view.uniform());
        write(&self.uniform, bytemuck::bytes_of(&self.values));
        write(&self.patches, bytemuck::cast_slice(&self.list));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, lights: &LocalLights) {
        if lights.count() > 0 {
            pass.set_pipeline(&self.with_lamps);
            pass.set_bind_group(LocalLights::GROUP, lights.group(), &[]);
        } else {
            pass.set_pipeline(&self.pipeline);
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

pub fn add_pass(graph: &mut RenderGraph, drawing: Mutex<Drawing>) {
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
            .before(SEE_THROUGH_PASS)
            .run(move |world, cx| {
                let Some(view) = View::of_frame(world, cx.size) else {
                    return;
                };
                let mut drawing = drawing.lock().expect("no panic while held");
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
                drawing.draw(&mut pass, world.resource::<LocalLights>());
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
    gpu.device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain"),
            entries: &entries,
        })
}

fn pipeline(
    gpu: &Gpu,
    group: &wgpu::BindGroupLayout,
    lights: Option<&LocalLights>,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let module = &gpu.shader(
        "terrain",
        &[
            SCENE_WGSL,
            SHADE_WGSL,
            LIGHT_WGSL,
            lights.map_or(NO_LIGHTS_WGSL, |_| LIGHTS_WGSL),
            wgsl!("terrain.wgsl"),
        ],
    );
    let groups = [Some(group), None, None, lights.map(LocalLights::layout)];
    let used = if lights.is_some() { 4 } else { 1 };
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
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        })
}
