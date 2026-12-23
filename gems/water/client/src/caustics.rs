//! Where waves gather the light of the sun below the water, as a picture that repeats.

use astra_engine_client::prelude::*;
use astra_engine_client::render::{SunShade, wgpu, wgsl};

use crate::slopes::{self, FORMAT, Smaller, level, picture};

const SIZE: u32 = 512;
/// Quads along a side of the net. As in `caustics.wgsl`.
const NET: u32 = 224;
/// The numbers in the buffer of arguments, as in `need.wgsl`: four each to empty the picture
/// and to draw the net, a gap, and three for each step to smaller levels.
const COUNT: usize = 24;
/// Where those for the smaller levels begin, in bytes.
const STEPS: u64 = 32;
/// One pixel out of so many is looked at. As in `need.wgsl`.
const APART: u32 = 8;

/// The brightness of the sun at 1, 4 and 12 m under the ripples, as red, green and blue. It is
/// 1 on average.
pub struct Caustics {
    pub view: wgpu::TextureView,
    first: wgpu::TextureView,
    wind: wgpu::Buffer,
    group: wgpu::BindGroup,
    empty: wgpu::RenderPipeline,
    pipeline: wgpu::RenderPipeline,
    smaller: Smaller,
    look: wgpu::ComputePipeline,
    wanted: [u32; COUNT],
    wanted_buffer: wgpu::Buffer,
    arguments: wgpu::Buffer,
}

/// Whether the picture is needed in a frame.
#[derive(Clone, Copy, Debug)]
pub enum Need<'a> {
    No,
    Yes,
    /// Only if something in shallow water is in the picture with this depth. The uniform is
    /// that of the water.
    IfSeen {
        depth: &'a wgpu::TextureView,
        water: &'a wgpu::Buffer,
        size: [u32; 2],
    },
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
        let make = |vertex, fragment, blend| {
            gpu.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("caustics"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some(vertex),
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
                            format: FORMAT,
                            blend,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
        };
        let sum = wgpu::BlendState {
            color: add,
            alpha: add,
        };
        let empty = make("everywhere", "nothing", None);
        let pipeline = make("vertex", "fragment", Some(sum));
        let smaller = Smaller::new(gpu, &texture);
        let mut wanted = [0; COUNT];
        wanted[..8].copy_from_slice(&[3, 1, 0, 0, NET * NET * 6, 3, 0, 0]);
        for (i, step) in smaller.arguments().enumerate() {
            wanted[8 + i * 3..][..3].copy_from_slice(&step);
        }
        let buffer = |label, usage| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: COUNT as u64 * 4,
                usage: usage | wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let wanted_buffer = buffer("wanted light", wgpu::BufferUsages::empty());
        gpu.queue
            .write_buffer(&wanted_buffer, 0, bytemuck::cast_slice(&wanted));
        let module = gpu.shader("need", &[wgsl!("layout.wgsl"), wgsl!("need.wgsl")]);
        let look = slopes::compute(gpu, &module, None, "look");
        Self {
            view: texture.create_view(&Default::default()),
            first: level(&texture, 0),
            wind,
            group,
            empty,
            pipeline,
            smaller,
            look,
            wanted,
            wanted_buffer,
            arguments: buffer("light to gather", wgpu::BufferUsages::INDIRECT),
        }
    }

    /// Computes the picture from the ripples of this frame, if there is need.
    ///
    /// Without need the last one stays, so that small things that were overlooked are lit too.
    pub fn run(&self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, wind: Vec2, need: Need<'_>) {
        let begin = match need {
            Need::No => return,
            Need::Yes => self.wanted,
            Need::IfSeen { .. } => [0; COUNT],
        };
        gpu.queue
            .write_buffer(&self.arguments, 0, bytemuck::cast_slice(&begin));
        if let Need::IfSeen { depth, water, size } = need {
            let group = slopes::group(
                gpu,
                &self.look.get_bind_group_layout(0),
                &[
                    water.as_entire_binding(),
                    wgpu::BindingResource::TextureView(depth),
                    self.wanted_buffer.as_entire_binding(),
                    self.arguments.as_entire_binding(),
                ],
            );
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("need of light"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.look);
            pass.set_bind_group(0, &group, &[]);
            let [x, y] = size.map(|side| side.div_ceil(APART * 8));
            pass.dispatch_workgroups(x, y, 1);
        }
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
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_pipeline(&self.empty);
        pass.draw_indirect(&self.arguments, 0);
        pass.set_pipeline(&self.pipeline);
        pass.draw_indirect(&self.arguments, 16);
        drop(pass);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("caustics"),
            timestamp_writes: None,
        });
        self.smaller.run_indirect(&mut pass, &self.arguments, STEPS);
    }
}
