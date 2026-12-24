//! The render graph: passes that say what they read and write.
//!
//! The graph puts passes in order, drops those whose output nobody uses, creates the
//! textures they need and lets textures share memory when they are not needed at the same
//! time. A gem adds passes and never edits those of another.

mod plan;
mod timer;

use ae_ecs::prelude::*;
pub use plan::{GraphError, TargetId};
use plan::{PassNode, Plan, TextureNode};

use timer::{Place, Timer};

use crate::Gpu;

/// A texture that lives for one frame, at the size of the screen.
///
/// Its content is undefined until a pass of the same frame clears or fills it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureDescription {
    /// The format of a texel.
    pub format: wgpu::TextureFormat,
    /// Everything the passes do with it.
    pub usage: wgpu::TextureUsages,
}

type Draw = Box<dyn Fn(&World, &mut PassContext<'_>) + Send + Sync>;

/// A step of a frame.
///
/// ```
/// use ae_render::{Pass, RenderGraph, wgpu};
///
/// let mut graph = RenderGraph::new(wgpu::TextureFormat::Bgra8UnormSrgb);
/// let screen = graph.screen();
/// graph.add(
///     Pass::new("sky")
///         .writes(screen)
///         .after("opaque")
///         .run(|_world, cx| { /* record commands into cx.encoder */ }),
/// );
/// ```
pub struct Pass {
    node: PassNode,
    draw: Option<Draw>,
}

impl Pass {
    /// A pass that does nothing yet. Names are unique and serve as points to attach to.
    pub fn new(name: &'static str) -> Self {
        Self {
            node: PassNode {
                name,
                ..PassNode::default()
            },
            draw: None,
        }
    }

    /// Reads a texture, so it runs after the passes that write it.
    #[must_use]
    pub fn reads(mut self, texture: TargetId) -> Self {
        self.node.reads.push(texture);
        self
    }

    /// Writes a texture, replacing its content or drawing over it. Passes that write the
    /// same texture run in the order they were added.
    #[must_use]
    pub fn writes(mut self, texture: TargetId) -> Self {
        self.node.writes.push(texture);
        self
    }

    /// Runs after the pass with this name, if there is one.
    #[must_use]
    pub fn after(mut self, pass: &'static str) -> Self {
        self.node.after.push(pass);
        self
    }

    /// Runs before the pass with this name, if there is one.
    #[must_use]
    pub fn before(mut self, pass: &'static str) -> Self {
        self.node.before.push(pass);
        self
    }

    /// Runs even if nothing uses what it writes. For passes that only fill buffers or read
    /// pictures back.
    #[must_use]
    pub fn always(mut self) -> Self {
        self.node.always = true;
        self
    }

    /// Sets what the pass does.
    #[must_use]
    pub fn run(
        mut self,
        draw: impl Fn(&World, &mut PassContext<'_>) + Send + Sync + 'static,
    ) -> Self {
        self.draw = Some(Box::new(draw));
        self
    }
}

/// What a running pass has at hand.
pub struct PassContext<'a> {
    /// The device and queue.
    pub gpu: &'a Gpu,
    /// Records the pass's commands.
    pub encoder: &'a mut wgpu::CommandEncoder,
    /// Width and height of the screen in pixels.
    pub size: [u32; 2],
    screen: &'a wgpu::TextureView,
    plan: &'a Plan,
    views: &'a [wgpu::TextureView],
    timer: Option<Place<'a>>,
}

impl<'a> PassContext<'a> {
    /// For the `timestamp_writes` of the render pass that does the work, so that
    /// [`RenderGraph::times`] knows this pass. Use it for one render pass or compute pass.
    pub fn timing(&self) -> Option<wgpu::RenderPassTimestampWrites<'a>> {
        let (query_set, [begin, end]) = self.timer?.take()?;
        Some(wgpu::RenderPassTimestampWrites {
            query_set,
            beginning_of_pass_write_index: begin,
            end_of_pass_write_index: end,
        })
    }

    /// Like [`timing`](Self::timing), for a compute pass.
    pub fn compute_timing(&self) -> Option<wgpu::ComputePassTimestampWrites<'a>> {
        let (query_set, [begin, end]) = self.timer?.take()?;
        Some(wgpu::ComputePassTimestampWrites {
            query_set,
            beginning_of_pass_write_index: begin,
            end_of_pass_write_index: end,
        })
    }

    /// The view of a texture that the pass has declared.
    ///
    /// # Panics
    ///
    /// If no pass of this frame has declared it.
    pub fn view(&self, texture: TargetId) -> &wgpu::TextureView {
        if texture == RenderGraph::SCREEN {
            return self.screen;
        }
        let slot = self.plan.slots[texture.0].expect("the pass declares the textures it uses");
        &self.views[slot]
    }
}

struct Ready {
    plan: Plan,
    size: [u32; 2],
    views: Vec<wgpu::TextureView>,
}

/// The passes of a frame.
#[derive(Resource)]
pub struct RenderGraph {
    screen_format: wgpu::TextureFormat,
    textures: Vec<TextureNode<TextureDescription>>,
    passes: Vec<Pass>,
    /// Made when first needed; `None` after a change.
    ready: Option<Ready>,
    timer: Option<Timer>,
}

impl RenderGraph {
    const SCREEN: TargetId = TargetId(0);

    /// A graph without passes that draws to a screen of this format.
    pub fn new(screen_format: wgpu::TextureFormat) -> Self {
        Self {
            screen_format,
            textures: vec![TextureNode {
                name: "screen",
                key: None,
            }],
            passes: Vec::new(),
            ready: None,
            timer: None,
        }
    }

    /// The picture that the frame is for: the window, or a texture in tests and tools.
    pub fn screen(&self) -> TargetId {
        Self::SCREEN
    }

    /// The format of the screen.
    pub fn screen_format(&self) -> wgpu::TextureFormat {
        self.screen_format
    }

    /// Declares a texture that passes can write and read.
    pub fn texture(&mut self, name: &'static str, description: TextureDescription) -> TargetId {
        self.ready = None;
        self.textures.push(TextureNode {
            name,
            key: Some(description),
        });
        TargetId(self.textures.len() - 1)
    }

    /// The texture with this name, declared by any gem.
    pub fn find(&self, name: &str) -> Option<TargetId> {
        self.textures
            .iter()
            .position(|t| t.name == name)
            .map(TargetId)
    }

    /// Adds a pass.
    pub fn add(&mut self, pass: Pass) -> &mut Self {
        self.ready = None;
        self.passes.push(pass);
        self
    }

    /// Records all passes that are needed. `screen` has the graph's format and `size`.
    ///
    /// # Errors
    ///
    /// Fails if the passes cannot be put in order.
    pub fn record(
        &mut self,
        world: &World,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        screen: &wgpu::TextureView,
        size: [u32; 2],
    ) -> Result<(), GraphError> {
        if self.ready.as_ref().is_none_or(|ready| ready.size != size) {
            self.ready = Some(self.prepare(gpu, size)?);
        }
        let ready = self.ready.as_ref().expect("prepared above");
        if let Some(timer) = &mut self.timer {
            timer.begin(gpu, ready.plan.order.len());
        }
        for (step, &index) in ready.plan.order.iter().enumerate() {
            let pass = &self.passes[index];
            let Some(draw) = &pass.draw else { continue };
            encoder.push_debug_group(pass.node.name);
            draw(
                world,
                &mut PassContext {
                    gpu,
                    encoder,
                    size,
                    screen,
                    plan: &ready.plan,
                    views: &ready.views,
                    timer: self.timer.as_ref().and_then(|timer| timer.at(step)),
                },
            );
            encoder.pop_debug_group();
        }
        Ok(())
    }

    /// Measures from now on how long the GPU needs for each pass. For benchmarks and tools.
    /// Returns false where the device cannot do that; [`worked`](Self::worked) is known anyway.
    pub fn time_passes(&mut self, gpu: &Gpu) -> bool {
        let can = gpu.device.features();
        let can = can.contains(wgpu::Features::TIMESTAMP_QUERY);
        self.timer = Some(Timer::new(can));
        can
    }

    /// When each pass of the last recorded frame began and ended on the GPU, in
    /// milliseconds after the first one. Passes can overlap. Those that do not use
    /// [`PassContext::timing`] in this frame are missing. The frame has to be submitted. This
    /// waits for the GPU, so it is not for play.
    pub fn times(&self, gpu: &Gpu) -> Vec<(&'static str, [f64; 2])> {
        let (Some(timer), Some(ready)) = (&self.timer, &self.ready) else {
            return Vec::new();
        };
        let names = ready.plan.order.iter().map(|&i| self.passes[i].node.name);
        timer.read(gpu, names)
    }

    /// The passes that did something in the last recorded frame, in order, after
    /// [`time_passes`](Self::time_passes). It needs no clock, so it is right on every device,
    /// while [`times`](Self::times) leaves out what a coarse clock does not see.
    pub fn worked(&self) -> Vec<&'static str> {
        let (Some(timer), Some(ready)) = (&self.timer, &self.ready) else {
            return Vec::new();
        };
        let steps = ready.plan.order.iter().zip(timer.used());
        let worked = steps.filter(|(_, used)| *used);
        worked.map(|(&i, _)| self.passes[i].node.name).collect()
    }

    fn prepare(&self, gpu: &Gpu, size: [u32; 2]) -> Result<Ready, GraphError> {
        let nodes: Vec<_> = self.passes.iter().map(|p| p.node.clone()).collect();
        let plan = plan::plan(&nodes, &self.textures)?;
        let views = plan
            .slot_examples
            .iter()
            .map(|id| {
                let node = &self.textures[id.0];
                let description = node.key.expect("the screen has no slot");
                let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(node.name),
                    size: wgpu::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: description.format,
                    usage: description.usage,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                });
                texture.create_view(&wgpu::TextureViewDescriptor::default())
            })
            .collect();
        Ok(Ready { plan, size, views })
    }
}
