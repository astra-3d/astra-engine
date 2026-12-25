//! The soft glow round bright things, as every lens and every eye has it.

use std::sync::{Mutex, PoisonError};

use crate::{COLOR_FORMAT, Gpu, wgsl};

/// So many sizes, each half of the one before it. The smallest makes the glow as wide as the
/// picture, however many pixels that has.
const SIZES: usize = 7;

pub(crate) struct Glow {
    first: wgpu::RenderPipeline,
    smaller: wgpu::RenderPipeline,
    larger: wgpu::RenderPipeline,
    pub(crate) sampler: wgpu::Sampler,
    /// Black, for when there is none.
    pub(crate) none: wgpu::TextureView,
    now: Mutex<Option<([u32; 2], Vec<wgpu::TextureView>)>>,
}

fn texture(gpu: &Gpu, [width, height]: [u32; 2]) -> wgpu::TextureView {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("glow"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: COLOR_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&Default::default())
}

impl Glow {
    pub(crate) fn new(gpu: &Gpu) -> Self {
        let module = gpu.shader("glow", &[wgsl!("glow.wgsl")]);
        // Half of the next smaller size and half of its own, so all sizes together are one picture.
        let half = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Constant,
            dst_factor: wgpu::BlendFactor::OneMinusConstant,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = |fragment, blend| {
            let device = &gpu.device;
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("glow"),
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
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            first: pipeline("first", None),
            smaller: pipeline("smaller", None),
            larger: pipeline(
                "larger",
                Some(wgpu::BlendState {
                    color: half,
                    alpha: half,
                }),
            ),
            sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("glow"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            none: texture(gpu, [1, 1]),
            now: Mutex::new(None),
        }
    }

    /// Frees what it needs while it is on.
    pub(crate) fn forget(&self) {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Spreads a picture, and returns the result at half its size. `timing` is for the first pass.
    pub(crate) fn spread(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        picture: &wgpu::TextureView,
        size: [u32; 2],
        mut timing: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) -> wgpu::TextureView {
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        if now.as_ref().is_none_or(|(known, _)| *known != size) {
            let sizes = (1..=SIZES).map(|i| texture(gpu, size.map(|side| side >> i)));
            *now = Some((size, sizes.collect()));
        }
        let sizes = &now.as_ref().expect("it was just made").1;
        let mut draw =
            |pipeline: &wgpu::RenderPipeline, from: &wgpu::TextureView, to: &wgpu::TextureView| {
                use wgpu::BindingResource::{Sampler, TextureView};
                let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
                let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("glow"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &[
                        entry(0, TextureView(from)),
                        entry(1, Sampler(&self.sampler)),
                    ],
                });
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("glow"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: to,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    timestamp_writes: timing.take(),
                    ..Default::default()
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &group, &[]);
                let half = 0.6;
                pass.set_blend_constant(wgpu::Color {
                    r: half,
                    g: half,
                    b: half,
                    a: half,
                });
                pass.draw(0..3, 0..1);
            };
        draw(&self.first, picture, &sizes[0]);
        for pair in sizes.windows(2) {
            draw(&self.smaller, &pair[0], &pair[1]);
        }
        for pair in sizes.windows(2).rev() {
            draw(&self.larger, &pair[1], &pair[0]);
        }
        sizes[0].clone()
    }
}
