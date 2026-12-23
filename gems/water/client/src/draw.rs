//! The pass that draws the sea.

use std::sync::{Arc, Mutex};

use ae_gem_atmosphere_client::{AIR_WGSL, AirOnGpu, SKY_PASS};
use ae_gem_water::{ACTIVE, Bed, Moment, SHALLOW_WGSL, Sea, Wave, Waves};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    COLOR_FORMAT, COLOR_TEXTURE, DEPTH_TEXTURE, LIGHT_WGSL, LIGHTS_WGSL, LocalLights,
    NO_LIGHTS_WGSL, OPAQUE_PASS, PassContext, SCENE_WGSL, SunShade, TONE_PASS, TextureDescription,
    View, Wgsl, wgpu, wgsl,
};

use crate::bottom::Bottom;
use crate::caustics::{Caustics, FROM_ABOVE, FROM_INSIDE, Need};
use crate::dry::Dry;
use crate::foam::{self, Foam};
use crate::lakes::{self, Lakes, MIDDLES, POINTS, around};
use crate::select::{QUADS, Reach, Square, select};
use crate::shafts::Shafts;
use crate::slopes::{self, FINE, RIPPLES, Ripples, ShortSlopes, is_short, part_of_turn};
use crate::under::{Near, Under, depth_picture, has_shafts};
use crate::wake::Wakes;
use crate::{OwnLook, SeaTime, WaterLook};

/// The name of the pass that draws water. It comes after the land and before the sky, so that
/// haze and clouds cover it.
pub const WATER_PASS: &str = "water";

/// The name of the pass that draws the picture of an eye under water. It comes after clouds.
pub const UNDER_PASS: &str = "under water";

/// `held` and `held_more`.
const SHALLOW: Wgsl = Wgsl {
    name: "shallow.wgsl",
    source: SHALLOW_WGSL,
};

/// From higher than this over the water, in metres, nobody sees the smallest waves: `repeats` in
/// `water.wgsl` has hidden them all.
const FINE_SEEN: f32 = 134.0;

/// The water that the camera is at, and its place among the uniforms.
fn near_of(world: &World, view: &View, lakes: &Lakes) -> (Near, usize) {
    let moment = Moment::after(world.resource::<SeaTime>().0);
    if let Some((name, deep, normal)) = around(world, view.position(), moment)
        && let Some(place) = lakes.shown.iter().position(|shown| shown.name == name)
    {
        return (Near::flat(view, deep, normal), place + 1);
    }
    let bed = world.resource::<Bed>();
    let mut near = Near::of(view, world.resource::<Waves>(), bed, moment);
    if !has_sea(bed) {
        (near.wet, near.below) = (false, false);
    }
    (near, 0)
}

fn has_sea(bed: &Bed) -> bool {
    bed.outside() != Bed::dry().outside() || bed.pages().next().is_some()
}

/// Copies what lies behind the water.
const BEHIND_PASS: &str = "behind water";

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
    see: f32,
    absorb: [f32; 3],
    caustics: f32,
    corner_way: [f32; 3],
    near: f32,
    across_way: [f32; 3],
    shafts: f32,
    down_way: [f32; 3],
    pixels_x: f32,
    glow: [f32; 3],
    pixels_y: f32,
    square_count: u32,
    wakes: u32,
    wake_near: [f32; 2],
    wake_far: [f32; 2],
    time: f32,
    surf: f32,
    scatter: [f32; 3],
    sand: f32,
    surf_number: f32,
    padding: [f32; 3],
}

/// The bytes from one [`Uniform`] to the next in a buffer that has many.
const LOOK: usize = size_of::<Uniform>().next_multiple_of(256);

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
    /// In the order of [`Shape`]. Of each, without lamps and with them. Of each, from
    /// above and from below.
    pipelines: [[[wgpu::RenderPipeline; 2]; 2]; 3],
    lakes: Lakes,
    /// [`Uniform`] for the sea, and then for each lake and river in the picture.
    looks: wgpu::Buffer,
    behind: wgpu::BindGroupLayout,
    /// For an eye over the water, and for one in it. Only one of them is drawn in a frame.
    caustics: [Caustics; 2],
    shafts: Shafts,
    under: Under,
    wakes: Wakes,
    has_wakes: bool,
    has_fine: bool,
    dry: Dry,
    /// With one of `caustics` each.
    groups: [wgpu::BindGroup; 2],
    view: wgpu::Buffer,
    uniform: wgpu::Buffer,
    waves: wgpu::Buffer,
    bottom: Bottom,
    move_points: wgpu::ComputePipeline,
    points_group: wgpu::BindGroup,
    squares: wgpu::Buffer,
    /// The numbers from 0 on, one for each square.
    numbers: wgpu::Buffer,
    indices: wgpu::Buffer,
    short: ShortSlopes,
    ripples: Ripples,
    fine: Ripples,
    index_count: u32,
    found: Vec<(f64, Square)>,
    list: Vec<Square>,
}

pub fn start(
    gpu: Res<Gpu>,
    shade: Res<SunShade>,
    lights: Res<LocalLights>,
    air: Res<AirOnGpu>,
    mut graph: ResMut<RenderGraph>,
) {
    let [color, depth] = [COLOR_TEXTURE, DEPTH_TEXTURE]
        .map(|name| graph.find(name).expect("the scene has this texture"));
    let drawing = Arc::new(Mutex::new(Drawing::new(&gpu, &shade, &lights, &air)));
    let computing = drawing.clone();
    graph.add(
        Pass::new(WAVES_PASS)
            .reads(depth)
            .after(OPAQUE_PASS)
            .after("terrain")
            .before(WATER_PASS)
            .always()
            .run(move |world, cx| {
                let depth = cx.view(depth).clone();
                let mut drawing = computing.lock().expect("no panic while held");
                drawing.compute(world, cx, &depth);
            }),
    );
    let copied = wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING;
    let mut copy = |name, format| {
        let usage = copied;
        graph.texture(name, TextureDescription { format, usage })
    };
    let behind_color = copy("color behind water", COLOR_FORMAT);
    let behind_depth = copy("depth behind water", wgpu::TextureFormat::Depth32Float);
    graph.add(
        Pass::new(BEHIND_PASS)
            .reads(color)
            .reads(depth)
            .writes(behind_color)
            .writes(behind_depth)
            .after(OPAQUE_PASS)
            .after("terrain")
            .before(WATER_PASS)
            .run(move |world, cx| {
                if !world.resource::<WaterLook>().see_through {
                    return;
                }
                for (from, to) in [(color, behind_color), (depth, behind_depth)] {
                    let [from, to] = [from, to].map(|id| cx.view(id).texture().clone());
                    let [from, to] = [&from, &to].map(wgpu::Texture::as_image_copy);
                    let size = wgpu::Extent3d {
                        width: cx.size[0],
                        height: cx.size[1],
                        depth_or_array_layers: 1,
                    };
                    cx.encoder.copy_texture_to_texture(from, to, size);
                }
            }),
    );
    let last = drawing.clone();
    graph.add(
        Pass::new(WATER_PASS)
            .reads(behind_color)
            .reads(behind_depth)
            .writes(color)
            .writes(depth)
            .after(OPAQUE_PASS)
            .after("terrain")
            .after(ae_gem_atmosphere_client::AIR_PASS)
            .before(SKY_PASS)
            .run(move |world, cx| {
                let targets = [color, depth, behind_color, behind_depth];
                let targets = targets.map(|id| cx.view(id).clone());
                let drawing = drawing.lock().expect("no panic while held");
                drawing.run(world, cx, &targets);
            }),
    );
    graph.add(
        Pass::new(UNDER_PASS)
            .reads(depth)
            .writes(color)
            .after(SKY_PASS)
            .after("clouds")
            .before(TONE_PASS)
            .run(move |world, cx| {
                let targets = [color, depth].map(|id| cx.view(id).clone());
                let drawing = last.lock().expect("no panic while held");
                drawing.run_under(world, cx, &targets);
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
    fn new(gpu: &Gpu, shade: &SunShade, lights: &LocalLights, air: &AirOnGpu) -> Self {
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
        let looks = buffer("water looks", (lakes::MOST + 1) * LOOK, Usage::UNIFORM);
        let size = ACTIVE * size_of::<WaveOnGpu>();
        let waves = buffer("waves", size, Usage::STORAGE);
        let size = MOST_SQUARES * size_of::<Square>();
        let squares = buffer("water squares", size, Usage::STORAGE);
        // As in `layout.wgsl`: four numbers and seven pairs, up to a multiple of 16 bytes.
        let size = MOST_SQUARES * (QUADS as usize + 1).pow(2) * 96;
        let points = buffer("water points", size, Usage::STORAGE);
        let bottom = Bottom::new(gpu);
        let storage = |read_only| wgpu::BufferBindingType::Storage { read_only };
        let types = [
            wgpu::BufferBindingType::Uniform,
            storage(true),
            storage(true),
            storage(false),
            storage(true),
        ];
        let mut types = types.map(slopes::buffer_type).to_vec();
        types.push(wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Uint,
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        });
        let points_layout = slopes::layout(gpu, &types);
        let parts = [&uniform, &waves, &squares, &points, &bottom.table];
        let mut parts = parts.map(|b| b.as_entire_binding()).to_vec();
        parts.push(wgpu::BindingResource::TextureView(&bottom.view));
        let points_group = slopes::group(gpu, &points_layout, &parts);
        let module = gpu.shader(
            "points",
            &[
                SHALLOW,
                wgsl!("layout.wgsl"),
                wgsl!("moved.wgsl"),
                wgsl!("surf.wgsl"),
                wgsl!("points.wgsl"),
            ],
        );
        let move_points = slopes::compute(gpu, &module, Some(&points_layout), "move_points");
        let short = ShortSlopes::new(gpu);
        let ripples = Ripples::new(gpu, RIPPLES);
        let fine = Ripples::new(gpu, FINE);
        let threads = foam::picture(gpu);
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("waves"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });
        let wakes = Wakes::new(gpu);
        let caustics = [FROM_ABOVE, FROM_INSIDE]
            .map(|detail| Caustics::new(gpu, &ripples.view, &sampler, detail));
        let shafts = Shafts::new(gpu, &caustics[1].view, &sampler);
        let entries = |caustics: &Caustics| -> wgpu::BindGroup {
            let entries: Vec<_> = (0..)
                .zip([
                    view.as_entire_binding(),
                    wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &looks,
                        offset: 0,
                        size: std::num::NonZeroU64::new(size_of::<Uniform>() as u64),
                    }),
                    points.as_entire_binding(),
                    squares.as_entire_binding(),
                ])
                .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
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
                    wgpu::BindGroupEntry {
                        binding: 10,
                        resource: wgpu::BindingResource::TextureView(&caustics.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 11,
                        resource: wgpu::BindingResource::TextureView(&wakes.views[0]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 12,
                        resource: wgpu::BindingResource::TextureView(&wakes.views[1]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 13,
                        resource: wgpu::BindingResource::TextureView(&fine.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 14,
                        resource: waves.as_entire_binding(),
                    },
                ])
                .collect();
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("water"),
                layout: &layout,
                entries: &entries,
            })
        };
        let bound = caustics.each_ref().map(entries);
        let behind = behind_layout(gpu);
        let groups = [Some(&air.layout), Some(&layout), Some(&behind)];
        let all = [groups[0], groups[1], groups[2], Some(lights.layout())];
        let pipelines = pipelines(gpu, [&groups, &all]);
        let numbers: Vec<u32> = (0..MOST_SQUARES as u32).collect();
        let indices = indices();
        Self {
            pipelines,
            lakes: Lakes::new(gpu),
            looks,
            under: Under::new(gpu, [&air.layout, &layout]),
            caustics,
            shafts,
            wakes,
            has_wakes: false,
            has_fine: false,
            dry: Dry::new(gpu, &groups),
            behind,
            groups: bound,
            view,
            uniform,
            waves,
            bottom,
            move_points,
            points_group,
            short,
            ripples,
            fine,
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
        select(
            view,
            waves.level(),
            (high * 1.2).max(waves.surf().highest() * 0.6),
            &mut self.found,
        );
        self.list.clear();
        let nearest = self.found.iter().take(MOST_SQUARES);
        if has_sea(world.resource::<Bed>()) {
            self.list.extend(nearest.map(|(_, square)| square));
        }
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
        let rays = view.rays();
        let foam = Foam::new(waves.list(), waves.aside(), speed, look.foam_amount);
        let uniform = Uniform {
            foam_scale: foam.scale,
            foam_limit: foam.limit,
            foam: look.foam,
            see: f32::from(u8::from(look.see_through)),
            absorb: look.absorb.map(|part| part.clamp(1e-3, 100.0)),
            caustics: look.caustics,
            corner_way: rays.corner.to_array(),
            near: rays.near,
            across_way: rays.across.to_array(),
            shafts: look.shafts,
            down_way: rays.down.to_array(),
            pixels_x: size[0] as f32,
            glow: look.glow,
            pixels_y: size[1] as f32,
            square_count: self.list.len() as u32,
            wakes: u32::from(self.has_wakes),
            wake_near: self.wakes.middles[0].to_array(),
            wake_far: self.wakes.middles[1].to_array(),
            time: moment.seconds() as f32,
            surf: waves.surf().height,
            surf_number: waves.surf().number,
            padding: [0.0; 3],
            scatter: look.scatter.map(|part| part.max(0.0)),
            sand: look.sand.clamp(0.0, 1.0),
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
        let bed = world.resource::<Bed>();
        self.bottom
            .prepare(gpu, bed, position.sector, waves.level());
        let write = |buffer, bytes: &[u8]| gpu.queue.write_buffer(buffer, 0, bytes);
        write(&self.view, view.uniform());
        write(&self.uniform, bytemuck::bytes_of(&uniform));
        let mut looks = vec![0_u8; (self.lakes.shown.len() + 1) * LOOK];
        let own = self.lakes.shown.iter().map(|shown| {
            let own = world.get::<OwnLook>(shown.name).map(|own| own.0);
            let look = own.unwrap_or(*look);
            Uniform {
                foam: look.foam,
                absorb: look.absorb.map(|part| part.clamp(1e-3, 100.0)),
                caustics: look.caustics,
                shafts: look.shafts,
                scatter: look.scatter.map(|part| part.max(0.0)),
                // The bed is that of the sea.
                sand: 0.0,
                glow: look.glow,
                deep: look.deep,
                crest: look.crest,
                ..uniform
            }
        });
        for (place, look) in looks
            .chunks_mut(LOOK)
            .zip(std::iter::once(uniform).chain(own))
        {
            place[..size_of::<Uniform>()].copy_from_slice(bytemuck::bytes_of(&look));
        }
        write(&self.looks, &looks);
        write(&self.waves, bytemuck::cast_slice(&list));
        write(&self.squares, bytemuck::cast_slice(&self.list));
    }

    fn compute(&mut self, world: &World, cx: &mut PassContext<'_>, depth: &wgpu::TextureView) {
        let Some(view) = View::of_frame(world, cx.size) else {
            return;
        };
        self.has_wakes = self.wakes.prepare(world, view.position());
        self.lakes.prepare(world, cx.gpu, &view);
        self.prepare(world, cx.gpu, &view, cx.size);
        self.dry.prepare(world, cx.gpu, view.position());
        if self.has_wakes {
            self.wakes.run(cx.gpu, cx.encoder);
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
        // From higher up, the small ones are only roughness, and that stays the same.
        let above = view.position().local.y - world.resource::<Waves>().level();
        if above.abs() < FINE_SEEN || !self.has_fine {
            self.fine.run(cx.gpu, &mut pass, sea);
            self.has_fine = true;
        }
        pass.set_pipeline(&self.move_points);
        pass.set_bind_group(0, &self.points_group, &[]);
        let points = self.list.len() as u32 * (QUADS + 1).pow(2);
        pass.dispatch_workgroups(points.div_ceil(64), 1, 1);
        drop(pass);
        let look = world.resource::<WaterLook>();
        let has_caustics = look.see_through && look.caustics > 0.0;
        let (near, place) = near_of(world, &view, &self.lakes);
        let is_wet = near.wet;
        let need = if is_wet || has_caustics && !self.lakes.shown.is_empty() {
            Need::Yes
        } else if has_caustics {
            Need::IfSeen {
                depth,
                water: &self.uniform,
                size: cx.size,
            }
        } else {
            Need::No
        };
        self.caustics[usize::from(is_wet)].run(cx.gpu, cx.encoder, wind, need);
        let sun = world.resource::<Sun>().direction.normalize_or(Vec3::Y);
        let look = self.look_of(world, place);
        if is_wet && has_shafts(&look, sun) {
            let there = (&look, sun, near.line.rest);
            self.shafts.run(cx.gpu, cx.encoder, &view, there);
        }
    }

    fn run(
        &self,
        world: &World,
        cx: &mut PassContext<'_>,
        [color, depth, behind_color, behind_depth]: &[wgpu::TextureView; 4],
    ) {
        let Some(view) = View::of_frame(world, cx.size) else {
            return;
        };
        let (near, place) = near_of(world, &view, &self.lakes);
        // The textures are others after the window has changed its size.
        let behind = [behind_color, behind_depth];
        let entries = [0, 1].map(|i| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: wgpu::BindingResource::TextureView(behind[i]),
        });
        let behind = cx.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("behind water"),
            layout: &self.behind,
            entries: &entries,
        });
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
        pass.set_bind_group(2, &behind, &[]);
        pass.set_bind_group(0, &world.resource::<AirOnGpu>().group, &[]);
        let group = &self.groups[usize::from(near.wet)];
        pass.set_bind_group(1, group, &[0]);
        self.dry.draw(&mut pass);
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.set_vertex_buffer(0, self.numbers.slice(..));
        let count = self.list.len() as u32;
        let lights = world.resource::<LocalLights>();
        let has_lamps = lights.count() > 0;
        if has_lamps {
            pass.set_bind_group(LocalLights::GROUP, lights.group(), &[]);
        }
        let [sea, lakes, rivers] = self.pipelines.each_ref();
        let [above, below] = &sea[usize::from(has_lamps)];
        pass.set_pipeline(above);
        pass.draw_indexed(0..self.index_count, 0, 0..count);
        if near.below && place == 0 {
            pass.set_pipeline(below);
            pass.draw_indexed(0..self.index_count, 0, 0..count);
        }
        for (pipelines, is_river) in [(lakes, false), (rivers, true)] {
            let [above, below] = &pipelines[usize::from(has_lamps)];
            let set = |pass: &mut wgpu::RenderPass<'_>, i: usize| {
                pass.set_bind_group(1, group, &[((i + 1) * LOOK) as u32]);
            };
            pass.set_pipeline(above);
            self.lakes.draw(&mut pass, is_river, set);
            if near.below && place > 0 {
                pass.set_pipeline(below);
                self.lakes.draw(&mut pass, is_river, set);
            }
        }
    }

    fn run_under(
        &self,
        world: &World,
        cx: &mut PassContext<'_>,
        [color, depth]: &[wgpu::TextureView; 2],
    ) {
        let Some(view) = View::of_frame(world, cx.size) else {
            return;
        };
        let (near, place) = near_of(world, &view, &self.lakes);
        if !near.wet {
            return;
        }
        let timing = cx.timing();
        let mut pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(UNDER_PASS),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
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
        pass.set_bind_group(0, &world.resource::<AirOnGpu>().group, &[]);
        pass.set_bind_group(1, &self.groups[1], &[(place * LOOK) as u32]);
        let look = self.look_of(world, place);
        let line = near.line.lit(&look, world.resource::<Sun>());
        let pictures = (depth, &self.shafts, &self.bottom);
        self.under
            .draw(cx.gpu, &mut pass, pictures, &line, look.motes);
    }

    /// The look of the water with this place among the uniforms.
    fn look_of(&self, world: &World, place: usize) -> WaterLook {
        let body = place.checked_sub(1).and_then(|i| self.lakes.shown.get(i));
        let own = body.and_then(|shown| world.get::<OwnLook>(shown.name));
        own.map_or(*world.resource::<WaterLook>(), |own| own.0)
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
                has_dynamic_offset: binding == 1,
                min_binding_size: None,
            },
            count: None,
        })
        .chain(SunShade::layout(4, ShaderStages::VERTEX_FRAGMENT))
        // Pictures and a sampler of the same types.
        .chain(SunShade::layout(6, ShaderStages::VERTEX_FRAGMENT))
        .chain(
            [8, 9, 10, 11, 12, 13]
                .map(|first| SunShade::layout(first, ShaderStages::VERTEX_FRAGMENT)[0]),
        )
        .chain([wgpu::BindGroupLayoutEntry {
            binding: 14,
            visibility: ShaderStages::VERTEX,
            ty: slopes::buffer_type(storage),
            count: None,
        }])
        .collect();
    gpu.device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water"),
            entries: &entries,
        })
}

fn behind_layout(gpu: &Gpu) -> wgpu::BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let color = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    gpu.device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("behind water"),
            entries: &[entry(0, color), entry(1, depth_picture())],
        })
}

/// What a pipeline draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Sea,
    Lake,
    /// It blends into the water that it flows into. That costs much more, as the GPU has to
    /// shade what lies behind too.
    River,
}

/// Compiles all of them at once. One after the other, a driver that has not seen them before
/// needs seconds.
fn pipelines(
    gpu: &Gpu,
    groups: [&[Option<&wgpu::BindGroupLayout>]; 2],
) -> [[[wgpu::RenderPipeline; 2]; 2]; 3] {
    let kinds = [
        ("fragment", wgpu::Face::Back),
        ("from_below", wgpu::Face::Front),
    ];
    std::thread::scope(|scope| {
        [Shape::Sea, Shape::Lake, Shape::River]
            .map(|shape| {
                groups.map(|groups| {
                    kinds.map(|kind| scope.spawn(move || pipeline(gpu, groups, shape, kind)))
                })
            })
            .map(|all| all.map(|all| all.map(|work| work.join().expect("a shader that compiles"))))
    })
}

fn pipeline(
    gpu: &Gpu,
    groups: &[Option<&wgpu::BindGroupLayout>],
    shape: Shape,
    (entry, hidden): (&str, wgpu::Face),
) -> wgpu::RenderPipeline {
    let is_body = shape != Shape::Sea;
    let [shade, air, read] = AIR_WGSL;
    let module = gpu.shader(
        "water",
        &[
            shade,
            air,
            read,
            SCENE_WGSL,
            LIGHT_WGSL,
            if groups.len() == 4 {
                LIGHTS_WGSL
            } else {
                NO_LIGHTS_WGSL
            },
            SHALLOW,
            wgsl!("layout.wgsl"),
            wgsl!("common.wgsl"),
            wgsl!("layers.wgsl"),
            wgsl!("through.wgsl"),
            wgsl!("deep.wgsl"),
            wgsl!("behind.wgsl"),
            wgsl!("surf.wgsl"),
            wgsl!("surf_look.wgsl"),
            wgsl!("water.wgsl"),
            wgsl!("below.wgsl"),
            wgsl!("moved.wgsl"),
            wgsl!("lakes.wgsl"),
        ],
    );
    let layout = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water"),
            bind_group_layouts: groups,
            immediate_size: 0,
        });
    let numbers = [Some(wgpu::VertexBufferLayout {
        array_stride: 4,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![0 => Uint32],
    })];
    let points = [Some(POINTS), Some(MIDDLES)];
    let blend = wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::SrcAlpha,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent::OVER,
    };
    let constants = [("IS_BODY", f64::from(u8::from(is_body)))];
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("water"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(if is_body { "body_vertex" } else { "vertex" }),
                compilation_options: Default::default(),
                buffers: if is_body { &points } else { &numbers },
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(hidden),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                // Where a river is in other water, both are equally high.
                bias: wgpu::DepthBiasState {
                    constant: if is_body { 3_000 } else { 0 },
                    ..Default::default()
                },
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &constants,
                    ..Default::default()
                },
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: (shape == Shape::River).then_some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
}
