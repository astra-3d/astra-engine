//! Shore impacts collected while moving the water grid. Only the short time
//! around contact needs any geometry. Nothing survives from the last frame.

use ae_gem_atmosphere_client::AIR_WGSL;
use ae_gem_water::Bed;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{COLOR_FORMAT, SCENE_WGSL, wgpu, wgsl};

use crate::{slopes, under};

pub struct Spray {
    depth: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    /// Draw arguments followed by one 32-byte instance per impact.
    pub impacts: wgpu::Buffer,
    pub enabled: bool,
}

// One source per half-metre cell within 30 m, including the edges.
const MOST: u64 = 121 * 121;
// Only individual drops leave the surface. All white water is on the moving grid.
const VERTICES: u32 = 48 * 6;

impl Spray {
    pub fn new(gpu: &Gpu, air: &wgpu::BindGroupLayout, water: &wgpu::BindGroupLayout) -> Self {
        use wgpu::BufferUsages as Usage;
        let impacts = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shore impacts"),
            size: 16 + MOST * 32,
            usage: Usage::STORAGE | Usage::COPY_DST | Usage::VERTEX | Usage::INDIRECT,
            mapped_at_creation: false,
        });
        let [shade, air_wgsl, read] = AIR_WGSL;
        let module = gpu.shader(
            "shore spray",
            &[
                shade,
                air_wgsl,
                read,
                SCENE_WGSL,
                wgsl!("layout.wgsl"),
                wgsl!("common.wgsl"),
                wgsl!("spray.wgsl"),
            ],
        );
        let depth =
            slopes::layout_for(gpu, wgpu::ShaderStages::FRAGMENT, &[under::depth_picture()]);
        let layout = gpu
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("shore spray"),
                bind_group_layouts: &[Some(air), Some(water), Some(&depth)],
                immediate_size: 0,
            });
        let pipeline = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shore spray"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 32,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2, 2 => Uint32, 3 => Uint32],
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            impacts,
            depth,
            enabled: false,
        }
    }

    /// Only let the grid append impacts if the count has been reset for this frame.
    pub fn prepare(&mut self, gpu: &Gpu, bed: &Bed, above: f64, strength: f32) -> f32 {
        self.enabled = strength > 0.0 && above < 30.0 && bed.pages().next().is_some();
        if !self.enabled {
            return 0.0;
        }
        gpu.queue
            .write_buffer(&self.impacts, 0, bytemuck::cast_slice(&[VERTICES, 0, 0, 0]));
        strength.min(2.0)
    }

    pub fn draw(&self, gpu: &Gpu, pass: &mut wgpu::RenderPass<'_>, depth: &wgpu::TextureView) {
        let group = slopes::group(
            gpu,
            &self.depth,
            &[wgpu::BindingResource::TextureView(depth)],
        );
        pass.set_bind_group(2, &group, &[]);
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, self.impacts.slice(16..));
        pass.draw_indirect(&self.impacts, 0);
    }
}
