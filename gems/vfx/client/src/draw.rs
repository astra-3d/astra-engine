//! Connect the tool's point and line buffers to the scene colour and reversed depth.

use std::sync::{Arc, Mutex};

use ae_gem_atmosphere_client::{AIR_WGSL, AirOnGpu, SKY_PASS};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    COLOR_FORMAT, COLOR_TEXTURE, DEPTH_TEXTURE, LIGHT_WGSL, LIGHTS_WGSL, LocalLights,
    NO_LIGHTS_WGSL, OPAQUE_PASS, PassContext, SEE_THROUGH_PASS, SHADE_WGSL, ShadeUniform, Sun,
    SunShade, TONE_PASS, TargetId, VEILS_WGSL, Veils, View, Wgsl, wgpu, wgsl,
};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    near: f32,
    split: u32,
    padding: [u32; 2],
    right: [f32; 4],
    up: [f32; 4],
    forward: [f32; 4],
    sun: [f32; 4],
    direct: [f32; 4],
    ambient: [f32; 4],
    lamps: [super::lights::Light; 4],
    shade: ShadeUniform,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Owner {
    origin: [f32; 3],
    size: f32,
    variety: f32,
    since: f32,
    apart: f32,
    trail: f32,
    rows: u32,
    newest: u32,
    lit: u32,
    weight: f32,
    turn: [f32; 4],
    tint: [f32; 3],
    width: f32,
}

const _: () = assert!(size_of::<Owner>() == 80 && size_of::<Uniform>() == 272);

struct Cache {
    binding: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    view: Uniform,
    owners: Vec<Owner>,
}

struct Drawing {
    color: TargetId,
    depth: TargetId,
    uniform: wgpu::Buffer,
    owners: wgpu::Buffer,
    indices: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    cache: Mutex<Cache>,
    dots: wgpu::RenderPipeline,
    front: [wgpu::RenderPipeline; 2],
    back: Option<[wgpu::RenderPipeline; 2]>,
}

pub(super) fn register(
    gpu: &Gpu,
    graph: &mut RenderGraph,
    air: Option<&AirOnGpu>,
    lights: &LocalLights,
    veils: &Veils,
) {
    let color = graph.find(COLOR_TEXTURE).expect("VFX needs scene colour");
    let depth = graph.find(DEPTH_TEXTURE).expect("VFX needs scene depth");

    let uniform = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("effect view"),
        size: size_of::<Uniform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let owners = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("effect origins"),
        size: (super::CAPACITY * size_of::<Owner>()) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let weight = Wgsl {
        name: "particle weight",
        source: vfx_gpu::WEIGHT,
    };
    let draw = wgsl!("draw.wgsl");
    let layout = bindings(gpu);
    let variants = [false, true].map(|lit| {
        let lamps = if lit { LIGHTS_WGSL } else { NO_LIGHTS_WGSL };
        let module = if air.is_some() {
            let [shade, sky, read] = AIR_WGSL;
            gpu.shader(
                "vfx in air",
                &[
                    shade,
                    sky,
                    read,
                    LIGHT_WGSL,
                    lamps,
                    weight,
                    VEILS_WGSL[0],
                    VEILS_WGSL[1],
                    wgsl!("haze.wgsl"),
                    draw,
                ],
            )
        } else {
            gpu.shader(
                "vfx",
                &[
                    SHADE_WGSL,
                    LIGHT_WGSL,
                    lamps,
                    weight,
                    VEILS_WGSL[0],
                    VEILS_WGSL[1],
                    wgsl!("clear.wgsl"),
                    draw,
                ],
            )
        };
        let groups = gpu
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("effects"),
                bind_group_layouts: &[
                    air.map(|a| &a.layout),
                    Some(&layout),
                    Some(veils.layout()),
                    lit.then(|| lights.layout()),
                ],
                immediate_size: 0,
            });
        (module, groups)
    });
    let make = |entry| {
        variants
            .each_ref()
            .map(|(module, groups)| pipeline(gpu, module, groups, entry))
    };
    let front = make("vertex");
    let back = air.map(|_| make("distant"));
    // One instance is a whole page of 64 quads. The index buffer is shared
    // by all pages and all frames.
    let corners: [u16; 384] =
        std::array::from_fn(|i| (i / 6) as u16 * 4 + [0, 1, 2, 2, 1, 3][i % 6]);
    let indices = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("effect page"),
        size: size_of_val(&corners) as u64,
        usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    gpu.queue
        .write_buffer(&indices, 0, bytemuck::cast_slice(&corners));
    let drawing = Arc::new(Drawing {
        indices,
        dots: pipeline(gpu, &variants[0].0, &variants[0].1, "dots"),
        color,
        depth,
        uniform,
        owners,
        layout,
        cache: Mutex::new(Cache {
            binding: None,
            view: Uniform::zeroed(),
            owners: vec![Owner::zeroed(); super::CAPACITY],
        }),
        front,
        back,
    });
    if air.is_some() {
        let far = drawing.clone();
        graph.add(
            Pass::new("vfx behind clouds")
                .after(SKY_PASS)
                .after("water")
                .before("clouds")
                .reads(depth)
                .writes(color)
                .run(move |world, cx| far.run(world, cx, true)),
        );
    }
    graph.add(
        Pass::new("vfx")
            .after(OPAQUE_PASS)
            .after("terrain")
            .after("water")
            .after(SKY_PASS)
            .after("vfx behind clouds")
            .after("clouds")
            .after(SEE_THROUGH_PASS)
            .before("under water")
            .before(TONE_PASS)
            .reads(depth)
            .writes(color)
            .run(move |world, cx| drawing.run(world, cx, false)),
    );
}

impl Drawing {
    fn upload(
        &self,
        world: &World,
        player: &super::Player,
        cx: &PassContext<'_>,
        view: &View,
        cache: &mut Cache,
    ) {
        let mut u = Uniform::zeroed();
        let rays = view.rays();
        let sun = world.resource::<Sun>();
        u.sun = sun.direction.normalize_or(Vec3::Y).extend(0.).to_array();
        u.direct = Vec3::from_array(sun.color).extend(0.).to_array();
        u.ambient = Vec3::from_array(sun.ambient).extend(0.).to_array();
        u.lamps = world
            .resource::<super::VfxLights>()
            .relative(view.position());
        u.shade = world.resource::<SunShade>().uniform(view.position());
        u.near = rays.near;
        u.split = u32::from(self.back.is_some() && world.resource::<SunShade>().area.is_some());
        // Keep the previous bytes of the two fixed buffers. Sparse slots
        // between the first and last changes retain their previous contents.
        let mut first = super::CAPACITY;
        let mut end = 0;
        for request in &player.last {
            let Some(look) = player.batch.appearance(request.slot) else {
                continue;
            };
            let index = request.slot as usize;
            let place = player.placed[index];
            let owner = Owner {
                origin: (place.at - view.position()).to_array(),
                turn: place.turn.to_array(),
                tint: place.parameters.tint(),
                width: place.parameters.size(),
                size: look.size,
                variety: look.variety,
                since: look.since,
                apart: look.apart,
                trail: look.trail,
                rows: look.rows,
                newest: look.newest,
                lit: u32::from(player.lit[request.asset as usize]),
                weight: player.levels[index].weight,
            };
            let old = &mut cache.owners[index];
            if bytemuck::bytes_of(old) != bytemuck::bytes_of(&owner) {
                *old = owner;
                first = first.min(index);
                end = end.max(index + 1);
            }
        }
        if first < end {
            cx.gpu.queue.write_buffer(
                &self.owners,
                (first * size_of::<Owner>()) as u64,
                bytemuck::cast_slice(&cache.owners[first..end]),
            );
        }
        let [w, h] = cx.size.map(|n| n as f32);

        u.right = rays.across.normalize().extend(2. / w).to_array();
        u.up = (-rays.down.normalize()).extend(2. / h).to_array();
        let ahead = rays.corner + (rays.across + rays.down) * 0.5;
        u.forward = ahead.extend(h / rays.down.length()).to_array();
        if bytemuck::bytes_of(&cache.view) != bytemuck::bytes_of(&u) {
            cx.gpu
                .queue
                .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
            cache.view = u;
        }
    }

    fn run(&self, world: &World, cx: &mut PassContext<'_>, far: bool) {
        let player = world.resource::<super::Player>();
        player.batch.record_pending(cx.encoder);
        let data = player.batch.groups();
        if data.count == 0 || world.resource::<super::VfxStats>().visible == 0 {
            return;
        }
        let shade = world.resource::<SunShade>();
        let split = self.back.is_some() && shade.area.is_some();
        let pipeline = if far {
            if !split {
                return;
            }
            let Some(back) = &self.back else { return };
            back
        } else {
            &self.front
        };
        // The graph replaces depth on resize. The pool buffers are fixed.
        let Ok(mut cached) = self.cache.try_lock() else {
            return;
        };
        // Only the first pass uploads. Both draws use the same snapshot.
        // Drop the cache on failure so the second pass never draws stale data.
        if far || !split {
            let Some(view) = View::of_frame(world, cx.size) else {
                cached.binding = None;
                return;
            };
            self.upload(world, player, cx, &view, &mut cached);
        } else if cached.binding.is_none() {
            return;
        }
        let cached = &mut cached.binding;
        let depth = self.depth;
        let color = self.color;
        if cached.as_ref().is_none_or(|(old, _)| old != cx.view(depth)) {
            let [map, sampler] = shade.entries(8);
            let group = cx.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("effects"),
                layout: &self.layout,
                entries: &[
                    map,
                    sampler,
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: data.points.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: data.paths.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(cx.view(depth)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: data.lines.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: data.ranges.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: data.colors.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 7,
                        resource: self.owners.as_entire_binding(),
                    },
                ],
            });
            *cached = Some((cx.view(depth).clone(), group));
        }
        let Some((_, group)) = cached.as_ref() else {
            return;
        };
        let target = cx.view(color).clone();
        // What is far away is drawn before glass, which then darkens it by itself.
        let veils = world.resource::<Veils>().group(cx.gpu, !far);
        let timing = cx.timing();
        let mut pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("vfx"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target,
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
        let lights = world.resource::<LocalLights>();
        let dots = player.only_dots && !split;
        let lit = !dots && lights.count() != 0;
        pass.set_pipeline(if dots {
            &self.dots
        } else {
            &pipeline[usize::from(lit)]
        });
        if lit {
            pass.set_bind_group(LocalLights::GROUP, lights.group(), &[]);
        }
        if let Some(air) = world.get_resource::<AirOnGpu>() {
            pass.set_bind_group(0, &air.group, &[]);
        }
        pass.set_bind_group(1, group, &[]);
        pass.set_bind_group(Veils::GROUP, &veils, &[]);
        if dots {
            pass.draw(0..192, 0..data.count);
        } else {
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..384, 0, 0..data.count);
        }
    }
}

fn bindings(gpu: &Gpu) -> wgpu::BindGroupLayout {
    use wgpu::ShaderStages as Stage;
    let buffer = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let storage = |binding| {
        buffer(
            binding,
            Stage::VERTEX,
            wgpu::BufferBindingType::Storage { read_only: true },
        )
    };
    let depth = wgpu::BindGroupLayoutEntry {
        binding: 3,
        visibility: Stage::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let [shade, sampler] = SunShade::layout(8, Stage::VERTEX);
    gpu.device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("effects"),
            entries: &[
                buffer(0, Stage::VERTEX_FRAGMENT, wgpu::BufferBindingType::Uniform),
                storage(1),
                storage(2),
                depth,
                storage(4),
                storage(5),
                storage(6),
                storage(7),
                shade,
                sampler,
            ],
        })
}

fn pipeline(
    gpu: &Gpu,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    entry: &str,
) -> wgpu::RenderPipeline {
    let sum = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vfx"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(if entry == "dots" { "disc" } else { "fragment" }),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: Some(wgpu::BlendState {
                        color: sum,
                        // Tone mapping needs coverage over the empty background.
                        alpha: wgpu::BlendComponent {
                            operation: wgpu::BlendOperation::Max,
                            ..sum
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
}
