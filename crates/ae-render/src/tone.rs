//! From the light of the scene to the colours of the screen.

use ae_ecs::prelude::*;
use bytemuck::{Pod, Zeroable};

use crate::{COLOR_TEXTURE, Gpu, Pass, RenderGraph, wgsl};

/// The name of the pass that turns the light of the scene into colours of the screen. What
/// belongs to the scene is drawn before it, and what lies over the picture after it.
pub const TONE_PASS: &str = "tone";

/// How the light of the scene becomes a picture.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// All light is multiplied by this. With 1, a white surface that faces a sun of
    /// brightness 1 is white.
    pub exposure: f32,
    /// How light is treated that is too bright for a screen.
    pub tone: Tone,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            exposure: 1.0,
            tone: Tone::Neutral,
        }
    }
}

/// What happens to light that is too bright for a screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// It is pressed together at the bright end and turns white. Other colours stay nearly
    /// as they are.
    #[default]
    Neutral,
    /// It is cut off. For tools that need exact colours.
    Plain,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    exposure: f32,
    is_plain: u32,
    padding: [u32; 2],
}

/// Adds the pass. The texture of the scene has to be there.
pub(crate) fn add_pass(gpu: &Gpu, graph: &mut RenderGraph) {
    let screen = graph.screen();
    let color = graph
        .find(COLOR_TEXTURE)
        .expect("the scene has a color texture");
    let pipeline = pipeline(gpu, graph.screen_format());
    let uniform = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(TONE_PASS),
        size: size_of::<Uniform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let draw = move |world: &World, cx: &mut crate::PassContext<'_>| {
        let look = world.get_resource::<Look>().copied().unwrap_or_default();
        let values = Uniform {
            exposure: look.exposure,
            is_plain: u32::from(look.tone == Tone::Plain),
            padding: [0; 2],
        };
        let bytes = bytemuck::bytes_of(&values);
        cx.gpu.queue.write_buffer(&uniform, 0, bytes);
        // The texture is another one after the window has changed its size.
        let group = cx.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(TONE_PASS),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(cx.view(color)),
                },
            ],
        });
        let view = cx.view(screen).clone();
        let timing = cx.timing();
        let mut pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(TONE_PASS),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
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
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    };
    graph.add(
        Pass::new(TONE_PASS)
            .reads(color)
            .writes(screen)
            .after("clear")
            .run(draw),
    );
}

fn pipeline(gpu: &Gpu, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let module = gpu.shader(TONE_PASS, &[wgsl!("tone.wgsl")]);
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(TONE_PASS),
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
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    // Where nothing was drawn, the background stays.
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
}
