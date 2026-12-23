//! The pass that draws the sea.

use std::sync::{Arc, Mutex};

use ae_gem_atmosphere_client::{AIR_WGSL, AirOnGpu, SKY_PASS};
use ae_gem_water::{ACTIVE, Moment, Sea, Wave, Waves};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    COLOR_FORMAT, COLOR_TEXTURE, DEPTH_TEXTURE, OPAQUE_PASS, PassContext, SCENE_WGSL, SunShade,
    View, wgpu, wgsl,
};

use crate::foam::{self, Foam};
use crate::select::{QUADS, Reach, Square, select};
use crate::slopes::{Ripples, ShortSlopes, is_short, part_of_turn};
use crate::{SeaTime, WaterLook};

/// The name of the pass that draws water. It comes after the land and before the sky, so that
/// haze and clouds cover it.
pub const WATER_PASS: &str = "water";

/// Computes what the light of the waves needs.
const WAVES_PASS: &str = "waves";

pub const MOST_SQUARES: usize = 2_000;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    rough: [f32; 2],
    short_rough: [f32; 2],
    wind: [f32; 2],
    corner: [f32; 2],
    deep: [f32; 3],
    level: f32,
    crest: [f32; 3],
    count: u32,
    long_count: u32,
    high: f32,
    pixel: f32,
    root: f32,
    foam_scale: [f32; 2],
    foam_limit: [f32; 2],
    foam: [f32; 3],
    padding: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct WaveOnGpu {
    times: [f32; 2],
    turn: f32,
    height: f32,
    aside: [f32; 2],
    size: f32,
    late: f32,
}

struct Drawing {
    pipeline: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    view: wgpu::Buffer,
    uniform: wgpu::Buffer,
    waves: wgpu::Buffer,
    squares: wgpu::Buffer,
    /// The numbers from 0 on, one for each square.
    numbers: wgpu::Buffer,
    indices: wgpu::Buffer,
    short: ShortSlopes,
    ripples: Ripples,
    index_count: u32,
    found: Vec<(f64, Square)>,
    list: Vec<Square>,
}

pub fn start(
    gpu: Res<Gpu>,
    shade: Res<SunShade>,
    air: Res<AirOnGpu>,
    mut graph: ResMut<RenderGraph>,
) {
    let [color, depth] = [COLOR_TEXTURE, DEPTH_TEXTURE]
        .map(|name| graph.find(name).expect("the scene has this texture"));
    let drawing = Arc::new(Mutex::new(Drawing::new(&gpu, &shade, &air)));
    let computing = drawing.clone();
    graph.add(
        Pass::new(WAVES_PASS)
            .before(WATER_PASS)
            .always()
            .run(move |world, cx| {
                let drawing = computing.lock().expect("no panic while held");
                drawing.compute(world, cx);
            }),
    );
    graph.add(
        Pass::new(WATER_PASS)
            .writes(color)
            .writes(depth)
            .after(OPAQUE_PASS)
            .after("terrain")
            .after(ae_gem_atmosphere_client::AIR_PASS)
            .before(SKY_PASS)
            .run(move |world, cx| {
                let targets = [color, depth].map(|id| cx.view(id).clone());
                let mut drawing = drawing.lock().expect("no panic while held");
                drawing.run(world, cx, &targets);
            }),
    );
}

fn indices() -> Vec<u16> {
    let side = QUADS as u16 + 1;
    let quads = (0..side - 1).flat_map(|z| (0..side - 1).map(move |x| (x, z)));
    quads
        .flat_map(|(x, z)| {
            let a = z * side + x;
            let (b, c, d) = (a + 1, a + side, a + side + 1);
            [a, c, d, a, d, b]
        })
        .collect()
}

impl Drawing {
    fn new(gpu: &Gpu, shade: &SunShade, air: &AirOnGpu) -> Self {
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
        let layout = layout(gpu);
        let nowhere = (Sector::ORIGIN, &Transform::IDENTITY);
        let any = View::new(&Camera::default(), nowhere, &Sun::default(), [1, 1]);
        let view = buffer("water view", any.uniform().len(), Usage::UNIFORM);
        let uniform = buffer("water", size_of::<Uniform>(), Usage::UNIFORM);
        let size = ACTIVE * size_of::<WaveOnGpu>();
        let waves = buffer("waves", size, Usage::STORAGE);
        let size = MOST_SQUARES * size_of::<Square>();
        let squares = buffer("water squares", size, Usage::STORAGE);
        let short = ShortSlopes::new(gpu);
        let ripples = Ripples::new(gpu);
        let threads = foam::picture(gpu);
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("waves"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let entries: Vec<_> = (0..)
            .zip([&view, &uniform, &waves, &squares])
            .map(|(binding, buffer)| wgpu::BindGroupEntry {
                binding,
                resource: buffer.as_entire_binding(),
            })
            .chain(shade.entries(4))
            .chain([
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&short.view),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(&ripples.view),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::TextureView(&threads),
                },
            ])
            .collect();
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water"),
            layout: &layout,
            entries: &entries,
        });
        let numbers: Vec<u32> = (0..MOST_SQUARES as u32).collect();
        let indices = indices();
        Self {
            pipeline: pipeline(gpu, &[Some(&air.layout), Some(&layout)]),
            group,
            view,
            uniform,
            waves,
            short,
            ripples,
            squares,
            numbers: filled(
                "water numbers",
                bytemuck::cast_slice(&numbers),
                Usage::VERTEX,
            ),
            index_count: indices.len() as u32,
            indices: filled(
                "water indices",
                bytemuck::cast_slice(&indices),
                Usage::INDEX,
            ),
            found: Vec::new(),
            list: Vec::with_capacity(MOST_SQUARES),
        }
    }

    fn prepare(&mut self, world: &World, gpu: &Gpu, view: &View, size: [u32; 2]) {
        let waves = world.resource::<Waves>();
        let look = world.resource::<WaterLook>();
        let position = view.position();
        let moment = Moment::after(world.resource::<SeaTime>().0);
        let list: Vec<WaveOnGpu> = waves
            .list()
            .iter()
            .map(|wave| {
                let number = Vec2::from(wave.number());
                WaveOnGpu {
                    times: (number / std::f32::consts::TAU).to_array(),
                    turn: part_of_turn(wave.turn(position, moment)),
                    height: wave.height,
                    aside: (number.normalize() * wave.height * waves.aside()).to_array(),
                    size: std::f32::consts::TAU / number.length(),
                    late: foam::turns_meanwhile(wave),
                }
            })
            .collect();
        let high = waves.significant_height();
        select(view, waves.level(), high * 1.2, &mut self.found);
        self.list.clear();
        let nearest = self.found.iter().take(MOST_SQUARES);
        self.list.extend(nearest.map(|(_, square)| square));
        let wind = Vec2::from(world.resource::<Sea>().wind);
        let speed = wind.length().min(40.0);
        let speed = if speed.is_finite() { speed } else { 0.0 };
        let wind = wind.try_normalize().unwrap_or(Vec2::X);
        let number = |wave: &&Wave| Vec2::from(wave.number());
        let short = waves.list().iter().filter(|wave| is_short(number(wave)));
        let short_rough: Vec2 = short
            .map(|wave| {
                let steep = number(&wave) * wave.height;
                let turned = Vec2::new(steep.dot(wind), steep.dot(wind.perp()));
                turned * turned / 2.0
            })
            .sum();
        let long = waves.list().iter().filter(|wave| !is_short(number(wave)));
        let above = f64::from(waves.level() - position.local.y).abs();
        let foam = Foam::new(waves.list(), waves.aside(), speed, look.foam_amount);
        let uniform = Uniform {
            foam_scale: foam.scale,
            foam_limit: foam.limit,
            foam: look.foam,
            padding: 0.0,
            short_rough: short_rough.to_array(),
            corner: [position.local.x, position.local.z],
            long_count: long.count() as u32,
            root: Reach::new(above).root as f32,
            // Measured by Cox and Munk from the glitter of the sun.
            rough: [0.001 + 0.00316 * speed, 0.001 + 0.002 + 0.00192 * speed],
            wind: wind.to_array(),
            deep: look.deep,
            level: waves.level() - position.local.y,
            crest: look.crest,
            count: list.len() as u32,
            high: 1.0 / high.max(0.1),
            pixel: view.rays().down.length() / size[1].max(1) as f32,
        };
        let write = |buffer, bytes: &[u8]| gpu.queue.write_buffer(buffer, 0, bytes);
        write(&self.view, view.uniform());
        write(&self.uniform, bytemuck::bytes_of(&uniform));
        write(&self.waves, bytemuck::cast_slice(&list));
        write(&self.squares, bytemuck::cast_slice(&self.list));
    }

    fn compute(&self, world: &World, cx: &mut PassContext<'_>) {
        if View::of_frame(world, cx.size).is_none() {
            return;
        }
        let wind = Vec2::from(world.resource::<Sea>().wind);
        let wind = wind.try_normalize().unwrap_or(Vec2::X);
        let moment = Moment::after(world.resource::<SeaTime>().0);
        let timing = cx.compute_timing();
        let mut pass = cx.encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some(WAVES_PASS),
            timestamp_writes: timing,
        });
        let sea = (world.resource::<Waves>(), wind, moment);
        self.short.run(cx.gpu, &mut pass, sea);
        let sea = (world.resource::<Sea>(), wind, moment);
        self.ripples.run(cx.gpu, &mut pass, sea);
    }

    fn run(
        &mut self,
        world: &World,
        cx: &mut PassContext<'_>,
        [color, depth]: &[wgpu::TextureView; 2],
    ) {
        let Some(view) = View::of_frame(world, cx.size) else {
            return;
        };
        self.prepare(world, cx.gpu, &view, cx.size);
        let timing = cx.timing();
        let mut pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(WATER_PASS),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: timing,
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &world.resource::<AirOnGpu>().group, &[]);
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_vertex_buffer(0, self.numbers.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..self.index_count, 0, 0..self.list.len() as u32);
    }
}

fn layout(gpu: &Gpu) -> wgpu::BindGroupLayout {
    use wgpu::{BufferBindingType, ShaderStages};
    let storage = BufferBindingType::Storage { read_only: true };
    let types = [
        BufferBindingType::Uniform,
        BufferBindingType::Uniform,
        storage,
        storage,
    ];
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        })
        .chain(SunShade::layout(4, ShaderStages::FRAGMENT))
        // Pictures and a sampler of the same types.
        .chain(SunShade::layout(6, ShaderStages::VERTEX_FRAGMENT))
        .chain([8, 9].map(|first| SunShade::layout(first, ShaderStages::VERTEX_FRAGMENT)[0]))
        .collect();
    gpu.device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water"),
            entries: &entries,
        })
}

fn pipeline(gpu: &Gpu, groups: &[Option<&wgpu::BindGroupLayout>]) -> wgpu::RenderPipeline {
    let [shade, air, read] = AIR_WGSL;
    let module = gpu.shader(
        "water",
        &[shade, air, read, SCENE_WGSL, wgsl!("water.wgsl")],
    );
    let layout = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water"),
            bind_group_layouts: groups,
            immediate_size: 0,
        });
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("water"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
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
                module: &module,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(COLOR_FORMAT.into())],
            }),
            multiview_mask: None,
            cache: None,
        })
}
