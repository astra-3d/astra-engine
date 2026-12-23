//! Where waves gather the light of the sun below the water, as a picture that repeats.

use astra_engine_client::prelude::*;
use astra_engine_client::render::{SunShade, wgpu, wgsl};

use crate::slopes::{self, FORMAT, Smaller, level, picture};

/// How exact a picture is.
#[derive(Clone, Copy, Debug)]
pub struct Detail {
    /// Texels along its side.
    pub size: u32,
    /// Quads along a side of the net.
    pub net: u32,
    /// Places that are looked at in each texel. Lines of light are narrower than a texel, and
    /// with one place they would be rows of dots.
    pub samples: u32,
}

/// For an eye over the water.
pub const FROM_ABOVE: Detail = Detail {
    size: 512,
    net: 224,
    samples: 1,
};

/// For an eye in the water, which is closer to the ground and sees the light on its way.
pub const FROM_INSIDE: Detail = Detail {
    size: 1024,
    net: 352,
    samples: 4,
};

/// The numbers in the buffer of arguments, as in `need.wgsl`: four to empty the picture
/// and five to draw the net, a gap, and three for each step to smaller levels.
const COUNT: usize = 24;
/// Where those for the smaller levels begin, in bytes.
const STEPS: u64 = 48;
/// One pixel out of so many is looked at. As in `need.wgsl`.
const APART: u32 = 8;

/// The brightness of the sun at 1, 2.5, 6 and 15 m under the ripples, as red, green, blue and
/// alpha. It is 1 on average.
pub struct Caustics {
    pub view: wgpu::TextureView,
    first: wgpu::TextureView,
    /// Where the net is drawn, if texels have more than one sample.
    sampled: Option<wgpu::TextureView>,
    wind: wgpu::Buffer,
    group: wgpu::BindGroup,
    empty: wgpu::RenderPipeline,
    pipeline: wgpu::RenderPipeline,
    indices: wgpu::Buffer,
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
    pub fn new(
        gpu: &Gpu,
        slopes: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        Detail { size, net, samples }: Detail,
    ) -> Self {
        use wgpu::ShaderStages;
        let texture = picture(
            gpu,
            "caustics",
            size,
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
        let constants = [("NET", f64::from(net)), ("SIZE", f64::from(size))];
        let options = wgpu::PipelineCompilationOptions {
            constants: &constants,
            ..Default::default()
        };
        let make = |vertex, fragment, blend| {
            gpu.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("caustics"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some(vertex),
                        compilation_options: options.clone(),
                        buffers: &[],
                    },
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState {
                        count: samples,
                        ..Default::default()
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(fragment),
                        compilation_options: options.clone(),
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
        let sampled = (samples > 1).then(|| {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("samples of caustics"),
                size: wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            texture.create_view(&Default::default())
        });
        let smaller = Smaller::new(gpu, &texture);
        let mut wanted = [0; COUNT];
        wanted[..9].copy_from_slice(&[3, 1, 0, 0, net * net * 6, 4, 0, 0, 0]);
        for (i, step) in smaller.arguments().enumerate() {
            wanted[STEPS as usize / 4 + i * 3..][..3].copy_from_slice(&step);
        }
        let indices = net_indices(net);
        let bytes: &[u8] = bytemuck::cast_slice(&indices);
        let indices = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("net of light"),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.queue.write_buffer(&indices, 0, bytes);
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
            sampled,
            wind,
            group,
            empty,
            pipeline,
            indices,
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
                view: self.sampled.as_ref().unwrap_or(&self.first),
                depth_slice: None,
                resolve_target: self.sampled.as_ref().map(|_| &self.first),
                ops: if self.sampled.is_some() {
                    wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Discard,
                    }
                } else {
                    // Without need the last picture stays.
                    wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }
                },
            })],
            ..Default::default()
        });
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_pipeline(&self.empty);
        pass.draw_indirect(&self.arguments, 0);
        pass.set_pipeline(&self.pipeline);
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed_indirect(&self.arguments, 16);
        drop(pass);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("caustics"),
            timestamp_writes: None,
        });
        self.smaller.run_indirect(&mut pass, &self.arguments, STEPS);
    }
}

/// The triangles of the net. They go along narrow bands, so that the GPU still has the points of
/// the last row when the next one needs them.
fn net_indices(net: u32) -> Vec<u32> {
    const BAND: u32 = 12;
    let mut indices = Vec::with_capacity((net * net * 6) as usize);
    for first in (0..net).step_by(BAND as usize) {
        for z in 0..net {
            for x in first..(first + BAND).min(net) {
                let a = z * (net + 1) + x;
                let (b, c, d) = (a + 1, a + net + 1, a + net + 2);
                indices.extend([a, b, c, c, b, d]);
            }
        }
    }
    indices
}
