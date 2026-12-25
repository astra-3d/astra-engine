//! From the light of the scene to the colours of the screen.

use ae_ecs::prelude::*;
use bytemuck::{Pod, Zeroable};

use crate::glow::Glow;
use crate::{
    COLOR_TEXTURE, DEPTH_TEXTURE, Gpu, Pass, RenderGraph, TargetId, TextureDescription, wgsl,
};

/// The name of the pass that turns the light of the scene into colours of the screen, and then
/// smooths its edges. What belongs to the scene is drawn before it, and what lies over the
/// picture after it, so that text stays sharp.
pub const TONE_PASS: &str = "tone";

/// How the light of the scene becomes a picture.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// All light is multiplied by this. With 1, a white surface that faces a sun of
    /// brightness 1 is white.
    pub exposure: f32,
    /// How light is treated that is too bright for a screen.
    pub tone: Tone,
    /// How the stairs of edges are smoothed. With [`Tone::Plain`] they stay.
    pub edges: Edges,
    /// How much of the light a lens scatters, so that bright things have a soft glow. 0.05 is a
    /// good camera, 0.2 is a dream, and 0 is nothing and costs nothing. There is none with
    /// [`Tone::Plain`].
    pub glow: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            exposure: 1.0,
            tone: Tone::Neutral,
            edges: Edges::Smooth,
            glow: 0.0,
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

/// How the stairs of edges are smoothed. This looks at the finished picture and its depth, and
/// never at an earlier one, so nothing can trail behind a movement. Pixels away from edges stay
/// exactly as they are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edges {
    /// They stay.
    Off,
    /// Only the outlines of things, followed for a few pixels. For small GPUs.
    Fast,
    /// Also strong edges within a surface, such as those of foam. Lines are followed for 64
    /// pixels, as they are nearly level at crests and at the horizon.
    #[default]
    Smooth,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    exposure: f32,
    is_plain: u32,
    glow: f32,
    padding: u32,
}

/// The finished picture before its edges are smoothed. Reading it gives linear colours, so that
/// they are mixed as light.
const SHOWN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// How bright its pixels look. Edges are found in it.
const BRIGHTNESS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// Adds the pass. The textures of the scene have to be there.
pub(crate) fn add_pass(gpu: &Gpu, graph: &mut RenderGraph) {
    let screen = graph.screen();
    let color = graph
        .find(COLOR_TEXTURE)
        .expect("the scene has a color texture");
    let depth = graph
        .find(DEPTH_TEXTURE)
        .expect("the scene has a depth texture");
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    let mut texture =
        |name, format| -> TargetId { graph.texture(name, TextureDescription { format, usage }) };
    let shown = texture("shown", SHOWN_FORMAT);
    let brightness = texture("brightness", BRIGHTNESS_FORMAT);
    let passes = Passes::new(gpu, graph.screen_format());
    let draw = move |world: &World, cx: &mut crate::PassContext<'_>| {
        let look = world.get_resource::<Look>().copied().unwrap_or_default();
        let glow = if look.tone == Tone::Plain || !look.glow.is_finite() {
            0.0
        } else {
            look.glow.clamp(0.0, 1.0)
        };
        let values = Uniform {
            exposure: look.exposure,
            is_plain: u32::from(look.tone == Tone::Plain),
            glow,
            padding: 0,
        };
        let bytes = bytemuck::bytes_of(&values);
        cx.gpu.queue.write_buffer(&passes.uniform, 0, bytes);
        let uniform = passes.uniform.as_entire_binding();
        let mut timing = cx.timing();
        let spread = if glow > 0.0 {
            // The time begins with the glow.
            let first = timing.clone().map(|t| wgpu::RenderPassTimestampWrites {
                end_of_pass_write_index: None,
                ..t
            });
            timing = timing.map(|t| wgpu::RenderPassTimestampWrites {
                beginning_of_pass_write_index: None,
                ..t
            });
            let picture = cx.view(color).clone();
            passes
                .glow
                .spread(cx.gpu, cx.encoder, &picture, cx.size, first)
        } else {
            passes.glow.forget();
            passes.glow.none.clone()
        };
        let colors = wgpu::BindingResource::TextureView(cx.view(color));
        let spread = wgpu::BindingResource::TextureView(&spread);
        let between = wgpu::BindingResource::Sampler(&passes.glow.sampler);
        let sources = [uniform, colors, spread, between];
        let screen = cx.view(screen).clone();
        let smooth = match look.edges {
            _ if look.tone == Tone::Plain => None,
            Edges::Off => None,
            Edges::Fast => Some(&passes.fast),
            Edges::Smooth => Some(&passes.smooth),
        };
        let Some(smooth) = smooth else {
            let group = group(cx.gpu, &passes.direct, sources);
            let targets = [Some(target(&screen, wgpu::LoadOp::Load))];
            return cover(cx.encoder, &passes.direct, &group, &targets, timing);
        };
        // The time of the pass is from the beginning of the first to the end of the second.
        // With a glow, it has begun already.
        let has_begun =
            |t: &wgpu::RenderPassTimestampWrites<'_>| t.beginning_of_pass_write_index.is_none();
        let first = timing.clone().filter(|t| !has_begun(t));
        let first = first.map(|t| wgpu::RenderPassTimestampWrites {
            end_of_pass_write_index: None,
            ..t
        });
        let second = timing.map(|t| wgpu::RenderPassTimestampWrites {
            beginning_of_pass_write_index: None,
            ..t
        });
        let depth = cx.view(depth).clone();
        let (shown, brightness) = (cx.view(shown).clone(), cx.view(brightness).clone());
        let tone = group(cx.gpu, &passes.stored, sources);
        // Every pixel is written.
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        let targets = [&shown, &brightness].map(|view| Some(target(view, clear)));
        cover(cx.encoder, &passes.stored, &tone, &targets, first);
        let sources = [
            wgpu::BindingResource::TextureView(&shown),
            wgpu::BindingResource::TextureView(&brightness),
            wgpu::BindingResource::TextureView(&depth),
            wgpu::BindingResource::Sampler(&passes.between),
            wgpu::BindingResource::Sampler(&passes.exact),
        ];
        let edges = group(cx.gpu, smooth, sources);
        let targets = [Some(target(&screen, wgpu::LoadOp::Load))];
        cover(cx.encoder, smooth, &edges, &targets, second);
    };
    graph.add(
        Pass::new(TONE_PASS)
            .reads(color)
            .reads(depth)
            .writes(shown)
            .writes(brightness)
            .writes(screen)
            .after("clear")
            .run(draw),
    );
}

struct Passes {
    glow: Glow,
    uniform: wgpu::Buffer,
    between: wgpu::Sampler,
    exact: wgpu::Sampler,
    /// To the screen, if the edges stay as they are.
    direct: wgpu::RenderPipeline,
    /// To textures, for one of the next two.
    stored: wgpu::RenderPipeline,
    fast: wgpu::RenderPipeline,
    smooth: wgpu::RenderPipeline,
}

impl Passes {
    fn new(gpu: &Gpu, screen: wgpu::TextureFormat) -> Self {
        let tone = gpu.shader(TONE_PASS, &[wgsl!("tone.wgsl")]);
        let edges = gpu.shader("edges", &[wgsl!("edges.wgsl")]);
        let to_screen = [Some(wgpu::ColorTargetState {
            format: screen,
            // Where nothing was drawn, the background stays.
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let to_textures = [SHOWN_FORMAT, BRIGHTNESS_FORMAT].map(|format| Some(format.into()));
        let edges = |steps, strong| {
            let constants = [("steps", steps), ("strong", strong)];
            pipeline(gpu, &edges, "fragment", &to_screen, &constants)
        };
        Self {
            glow: Glow::new(gpu),
            uniform: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(TONE_PASS),
                size: size_of::<Uniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            between: sampler(gpu, wgpu::FilterMode::Linear),
            exact: sampler(gpu, wgpu::FilterMode::Nearest),
            direct: pipeline(gpu, &tone, "to_screen", &to_screen, &[]),
            stored: pipeline(gpu, &tone, "to_textures", &to_textures, &[]),
            // No difference is this strong, so only outlines count.
            fast: edges(4.0, 2.0),
            smooth: edges(32.0, 0.3),
        }
    }
}

fn sampler(gpu: &Gpu, filter: wgpu::FilterMode) -> wgpu::Sampler {
    gpu.device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("edges"),
        mag_filter: filter,
        min_filter: filter,
        ..Default::default()
    })
}

fn target(
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPassColorAttachment<'_> {
    wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load,
            store: wgpu::StoreOp::Store,
        },
    }
}

/// Made in every frame, as the textures are others after the window has changed its size.
fn group<const N: usize>(
    gpu: &Gpu,
    pipeline: &wgpu::RenderPipeline,
    resources: [wgpu::BindingResource<'_>; N],
) -> wgpu::BindGroup {
    let mut binding = 0..;
    let entries = resources.map(|resource| wgpu::BindGroupEntry {
        binding: binding.next().expect("there are enough numbers"),
        resource,
    });
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(TONE_PASS),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    })
}

/// Fills the targets with one triangle.
fn cover(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    group: &wgpu::BindGroup,
    targets: &[Option<wgpu::RenderPassColorAttachment<'_>>],
    timing: Option<wgpu::RenderPassTimestampWrites<'_>>,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(TONE_PASS),
        color_attachments: targets,
        timestamp_writes: timing,
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}

fn pipeline(
    gpu: &Gpu,
    module: &wgpu::ShaderModule,
    fragment: &str,
    targets: &[Option<wgpu::ColorTargetState>],
    constants: &[(&str, f64)],
) -> wgpu::RenderPipeline {
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(fragment),
            layout: None,
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(fragment),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants,
                    ..Default::default()
                },
                targets,
            }),
            multiview_mask: None,
            cache: None,
        })
}
