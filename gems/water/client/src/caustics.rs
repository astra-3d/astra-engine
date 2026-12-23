//! Where waves gather the light of the sun below the water, as a picture that repeats.

use astra_engine_client::prelude::*;
use astra_engine_client::render::{SunShade, wgpu, wgsl};

use crate::slopes::{FORMAT, Smaller, level, picture};

const SIZE: u32 = 512;
/// Quads along a side of the net. As in `caustics.wgsl`.
const NET: u32 = 224;

/// The brightness of the sun at 1, 4 and 12 m under the ripples, as red, green and blue. It is
/// 1 on average.
pub struct Caustics {
    pub view: wgpu::TextureView,
    first: wgpu::TextureView,
    wind: wgpu::Buffer,
    group: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
    smaller: Smaller,
}

impl Caustics {
    pub fn new(gpu: &Gpu, slopes: &wgpu::TextureView, sampler: &wgpu::Sampler) -> Self {
        use wgpu::ShaderStages;
        let texture = picture(
            gpu,
            "caustics",
            SIZE,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let wind = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("caustics"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut entries = SunShade::layout(0, ShaderStages::VERTEX).to_vec();
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 2,
            visibility: ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        });
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("caustics"),
                entries: &entries,
            });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("caustics"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(slopes),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wind.as_entire_binding(),
                },
            ],
        });
        let module = gpu.shader("caustics", &[wgsl!("caustics.wgsl")]);
        let layout = gpu
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("caustics"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = gpu
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("caustics"),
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
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FORMAT,
                        blend: Some(wgpu::BlendState {
                            color: add,
                            alpha: add,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });
        Self {
            view: texture.create_view(&Default::default()),
            first: level(&texture, 0),
            wind,
            group,
            pipeline,
            smaller: Smaller::new(gpu, &texture),
        }
    }

    /// Computes the picture from the ripples of this frame.
    pub fn run(&self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, wind: Vec2) {
        let bytes = [wind.x, wind.y, 0.0, 0.0];
        gpu.queue
            .write_buffer(&self.wind, 0, bytemuck::bytes_of(&bytes));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("caustics"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.first,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..NET * NET * 6, 0..3);
        drop(pass);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("caustics"),
            timestamp_writes: None,
        });
        self.smaller.run(&mut pass);
    }
}
