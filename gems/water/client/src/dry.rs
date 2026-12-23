//! Keeps the sea out of open boats.

use astra_engine_client::prelude::*;
use astra_engine_client::render::{COLOR_FORMAT, SCENE_WGSL, SHADE_WGSL, Smooth, wgpu, wgsl};

use crate::KeepsWaterOut;

/// The most corners that all boats in a frame have together, as triangles.
const MOST: usize = 12_288;

/// Closes the hulls of open boats for the depth of the picture before water is drawn.
pub struct Dry {
    pipeline: wgpu::RenderPipeline,
    points: wgpu::Buffer,
    list: Vec<[f32; 3]>,
}

impl Dry {
    pub fn new(gpu: &Gpu, groups: &[Option<&wgpu::BindGroupLayout>]) -> Self {
        let module = gpu.shader(
            "dry",
            &[
                SHADE_WGSL,
                SCENE_WGSL,
                wgsl!("layout.wgsl"),
                wgsl!("common.wgsl"),
                wgsl!("dry.wgsl"),
            ],
        );
        let layout = gpu
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("dry"),
                bind_group_layouts: groups,
                immediate_size: 0,
            });
        let pipeline = gpu
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("dry"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 12,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x3],
                    })],
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::empty(),
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });
        Self {
            pipeline,
            points: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("dry"),
                size: (MOST * 12) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            list: Vec::new(),
        }
    }

    /// Lists the boats around `eye`.
    pub fn prepare(&mut self, world: &World, gpu: &Gpu, eye: Position) {
        self.list.clear();
        type Parts<'a> = (
            &'a KeepsWaterOut,
            &'a Sector,
            &'a Transform,
            Option<&'a Smooth>,
        );
        let Some(mut boats) = world.try_query::<Parts<'_>>() else {
            return;
        };
        let fraction = world.resource::<FrameTime>().fraction;
        for (boat, &sector, &transform, smooth) in boats.iter(world) {
            let now = (sector, transform);
            let (sector, transform) = smooth.map_or(now, |smooth| smooth.seen(now, fraction));
            let middle = Position::new(sector, transform.translation) - eye;
            let count = boat.outline.len().saturating_sub(2) * 3;
            // Further away nobody sees into a boat.
            if middle.length() > 2_000.0 || self.list.len() + count > MOST {
                continue;
            }
            let place = |p: Vec3| (middle + transform.rotation * (p * transform.scale)).to_array();
            if let [first, rest @ ..] = &boat.outline[..] {
                for pair in rest.windows(2) {
                    self.list.extend([*first, pair[0], pair[1]].map(place));
                }
            }
        }
        if !self.list.is_empty() {
            let bytes = bytemuck::cast_slice(&self.list);
            gpu.queue.write_buffer(&self.points, 0, bytes);
        }
    }

    /// Draws into the pass of the water, which has its groups set.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if !self.list.is_empty() {
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, self.points.slice(..));
            pass.draw(0..self.list.len() as u32, 0..1);
        }
    }
}
