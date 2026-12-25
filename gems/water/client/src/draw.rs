//! The pass that draws the sea.

use std::sync::{Arc, Mutex};

use ae_gem_atmosphere_client::{AIR_WGSL, AirOnGpu, SKY_PASS};
use ae_gem_water::{ACTIVE, Bed, Moment, SHALLOW_WGSL, Sea, Wave, Waves};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    COLOR_FORMAT, COLOR_TEXTURE, DECAL_PASS, DEPTH_TEXTURE, LIGHT_WGSL, LIGHTS_WGSL, LocalLights,
    NO_LIGHTS_WGSL, OPAQUE_PASS, PassContext, SCENE_WGSL, SEE_THROUGH_PASS, SunShade, TONE_PASS,
    TextureDescription, View, Wgsl, wgpu, wgsl,
};

use crate::bottom::Bottom;
use crate::caustics::{Caustics, FROM_ABOVE, FROM_INSIDE, Need};
use crate::dry::Dry;
use crate::foam::{self, Foam};
use crate::glass::Glass;
use crate::lakes::{self, Lakes, MIDDLES, POINTS, around};
use crate::select::{QUADS, Reach, Square, select};
use crate::shafts::Shafts;
use crate::slopes::{self, FINE, RIPPLES, Ripples, ShortSlopes, is_short, part_of_turn};
use crate::spray::Spray;
use crate::under::{Near, Under, depth_picture, has_shafts};
use crate::wake::Wakes;
use crate::wash::{Around, Seen, WashWater, ships_around};
use crate::{OwnLook, SeaTime, WaterLook};

/// The name of the pass that draws water. It comes after the land and before the sky, so that
/// haze and clouds cover it.
pub const WATER_PASS: &str = "water";

/// After clouds, this pass draws spray above water or the view under water.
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
pub(crate) struct Uniform {
    rough: [f32; 2],
    short_rough: [f32; 2],
    pub wind: [f32; 2],
    pub corner: [f32; 2],
    deep: [f32; 3],
    pub level: f32,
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
    pub time: f32,
    pub surf: f32,
    scatter: [f32; 3],
    sand: f32,
    pub surf_number: f32,
    pub spray: f32,
    wash_low: [f32; 2],
    wash: f32,
    wash_wide: f32,
    wash_wide_low: [f32; 2],
}

/// No wave runs up as high as this over the water, in metres.
const LAND: f32 = 3.0;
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
    /// For what is seen from above, in the order of [`Shape`]. Of each, without lamps and with
    /// them.
    above: [[wgpu::RenderPipeline; 2]; 6],
    /// The same from below, for the sea, lakes and rivers.
    below: [[wgpu::RenderPipeline; 2]; 3],
    /// Where the squares of each kind end in `list`: [`Shape::Near`], [`Shape::Flowing`],
    /// [`Shape::Shore`] and [`Shape::Open`].
    ends: [u32; 4],
    lakes: Lakes,
    /// [`Uniform`] for the sea, and then for each lake and river in the picture.
    looks: wgpu::Buffer,
    behind: wgpu::BindGroupLayout,
    behind_sampler: wgpu::Sampler,
    /// For an eye over the water, and for one in it. Only one of them is drawn in a frame.
    caustics: [Caustics; 2],
    shafts: Shafts,
    under: Under,
    wakes: Wakes,
    has_wakes: bool,
    has_fine: bool,
    dry: Dry,
    spray: Spray,
    /// With one of `caustics` each, and in them with each of the two pictures of `wash`.
    groups: [[wgpu::BindGroup; 2]; 2],
    wash: WashWater,
    /// How much of `wash` is shown, and what it is like at the eye.
    flowing: f32,
    glass: Glass,
    /// The level of the last frame.
    level: f32,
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
            .after(DECAL_PASS)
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
            .after(DECAL_PASS)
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
            .after(DECAL_PASS)
            .after(ae_gem_atmosphere_client::AIR_PASS)
            .before(SKY_PASS)
            .before(SEE_THROUGH_PASS)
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
            .after(SEE_THROUGH_PASS)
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
        let spray = Spray::new(gpu, &air.layout, &layout);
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
        types.push(slopes::buffer_type(storage(false)));
        let picture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        };
        types.extend([
            picture,
            picture,
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        ]);
        let wash = WashWater::new(gpu, &uniform, &bottom, &spray.impacts);
        let glass = Glass::new(gpu, &uniform, &points);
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
        let points_layout = slopes::layout(gpu, &types);
        let parts = [&uniform, &waves, &squares, &points, &bottom.table];
        let mut parts = parts.map(|b| b.as_entire_binding()).to_vec();
        parts.push(wgpu::BindingResource::TextureView(&bottom.view));
        parts.push(spray.impacts.as_entire_binding());
        parts.push(wgpu::BindingResource::TextureView(&wash.surface));
        parts.push(wgpu::BindingResource::TextureView(&wash.bends));
        parts.push(wgpu::BindingResource::Sampler(&sampler));
        let points_group = slopes::group(gpu, &points_layout, &parts);
        let module = gpu.shader(
            "points",
            &[
                SHALLOW,
                wgsl!("layout.wgsl"),
                wgsl!("moved.wgsl"),
                wgsl!("surf.wgsl"),
                wgsl!("bed.wgsl"),
                wgsl!("wash_seen.wgsl"),
                wgsl!("points.wgsl"),
            ],
        );
        let move_points = slopes::compute(gpu, &module, Some(&points_layout), "move_points");
        let short = ShortSlopes::new(gpu);
        let ripples = Ripples::new(gpu, RIPPLES);
        let fine = Ripples::new(gpu, FINE);
        let threads = foam::picture(gpu);
        let wakes = Wakes::new(gpu);
        let caustics = [FROM_ABOVE, FROM_INSIDE]
            .map(|detail| Caustics::new(gpu, &ripples.view, &sampler, detail));
        let shafts = Shafts::new(gpu, &caustics[1].view, &sampler);
        let entries = |caustics: &Caustics, now: usize| -> wgpu::BindGroup {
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
                .chain(
                    (15..)
                        .zip([
                            &wash.surface,
                            &wash.bends,
                            &wash.foam[now],
                            &wash.drift[now],
                        ])
                        .map(|(binding, view)| wgpu::BindGroupEntry {
                            binding,
                            resource: wgpu::BindingResource::TextureView(view),
                        }),
                )
                .collect();
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("water"),
                layout: &layout,
                entries: &entries,
            })
        };
        let bound = caustics
            .each_ref()
            .map(|caustics| [0, 1].map(|now| entries(caustics, now)));
        let behind = behind_layout(gpu);
        let groups = [Some(&air.layout), Some(&layout), Some(&behind)];
        let all = [groups[0], groups[1], groups[2], Some(lights.layout())];
        let (from_above, from_below) = pipelines(gpu, [&groups, &all]);
        let numbers: Vec<u32> = (0..MOST_SQUARES as u32).collect();
        let indices = indices();
        Self {
            above: from_above,
            below: from_below,
            ends: [0; 4],
            behind_sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("behind water"),
                ..Default::default()
            }),
            lakes: Lakes::new(gpu),
            looks,
            under: Under::new(gpu, [&air.layout, &layout]),
            caustics,
            shafts,
            wakes,
            has_wakes: false,
            has_fine: false,
            dry: Dry::new(gpu, &groups),
            spray,
            behind,
            groups: bound,
            wash,
            flowing: 0.0,
            glass,
            level: 0.0,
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
        let bed = world.resource::<Bed>();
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
        let is_other = self.bottom.prepare(gpu, bed, position, waves.level());
        // A tide is slow, and the waves that come in bring its water along.
        let is_other = is_other || (self.level - waves.level()).abs() > 0.05;
        self.level = waves.level();
        let time = world.resource::<SeaTime>().0;
        // Deeper water looks as it does far from the shore. As in `wash_look` and `close_look`,
        // with half a metre for what lies between the points of the bed.
        let shallow = (4.5 * (waves.surf().height + 0.1)).max(8.0) + 0.5;
        let around = Around {
            eye: position,
            above: above as f32,
            has_shore: WashWater::around(position).map(|(corner, side)| {
                look.flows
                    && self.bottom.is_shallow(corner, side, shallow)
                    && !self.bottom.is_land(corner, side, LAND)
            }),
            ships: ships_around(world, position),
        };
        let seen = self.wash.prepare(gpu, &around, time, is_other);
        let [small, wide] = seen.part;
        self.flowing = small;
        select(
            view,
            waves.level(),
            (high * 1.2).max(waves.surf().highest() * 0.6),
            small,
            &mut self.found,
        );
        self.list.clear();
        let nearest = self.found.iter().take(MOST_SQUARES);
        if has_sea(bed) {
            self.list.extend(nearest.map(|(_, square)| square));
        }
        self.sort(&seen, shallow);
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
            spray: self.spray.prepare(gpu, bed, above, look.spray),
            wash_low: seen.low[0],
            wash: small,
            wash_wide: wide,
            wash_wide_low: seen.low[1],
            scatter: look.scatter.map(|part| part.max(0.0)),
            sand: look.sand.clamp(0.0, 1.0),
            short_rough: short_rough.to_array(),
            corner: [position.local.x, position.local.z],
            long_count: long.count() as u32,
            root: Reach::new(above, small).root as f32,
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

    /// Puts squares that need the same shader next to each other, and the closest first in each
    /// part. Those that are all under land go.
    fn sort(&mut self, seen: &Seen, shallow: f32) {
        let kind = |square: &Square| {
            let size = square.spacing * QUADS as f32;
            if !self.bottom.is_shallow(square.corner, size, shallow) {
                3
            } else if !seen.is_all(square.corner, size) {
                2
            } else if !seen.is_fine(square.corner, size) {
                1
            } else {
                0
            }
        };
        let mut kinds = [const { Vec::new() }; 4];
        for square in &self.list {
            let size = square.spacing * QUADS as f32;
            if !self.bottom.is_land(square.corner, size, LAND) {
                kinds[kind(square)].push(*square);
            }
        }
        self.list.clear();
        for (kind, end) in kinds.iter().zip(&mut self.ends) {
            self.list.extend(kind);
            *end = self.list.len() as u32;
        }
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
        self.wash.run(&mut pass, self.spray.enabled);
        pass.set_pipeline(&self.move_points);
        pass.set_bind_group(0, &self.points_group, &[]);
        let points = self.list.len() as u32 * (QUADS + 1).pow(2);
        pass.dispatch_workgroups(points.div_ceil(64), 1, 1);
        drop(pass);
        let look = world.resource::<WaterLook>();
        let has_caustics = look.see_through && look.caustics > 0.0;
        // No wave of `wash.wgsl` gets as high as this.
        let is_flowing = self.flowing > 0.0 && above.abs() < 12.0;
        self.glass.read(is_flowing);
        if is_flowing {
            let squares = (&self.list[..], &self.numbers, &self.indices);
            self.glass.run(cx.gpu, cx.encoder, &view, squares);
        }
        let (near, place) = self.near(world, &view);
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
        let (near, place) = self.near(world, &view);
        // The textures are others after the window has changed its size.
        let entries = [
            wgpu::BindingResource::TextureView(behind_color),
            wgpu::BindingResource::TextureView(behind_depth),
            wgpu::BindingResource::Sampler(&self.behind_sampler),
        ];
        let mut binding = 0..;
        let entries = entries.map(|resource| wgpu::BindGroupEntry {
            binding: binding.next().expect("without an end"),
            resource,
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
        let group = &self.groups[usize::from(near.wet)][self.wash.now];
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
        let lamps = usize::from(has_lamps);
        let mut first = 0;
        for (pipelines, &end) in self.above.iter().zip(&self.ends) {
            if end > first {
                pass.set_pipeline(&pipelines[lamps]);
                pass.draw_indexed(0..self.index_count, 0, first..end);
            }
            first = end;
        }
        if near.below && place == 0 {
            pass.set_pipeline(&self.below[0][lamps]);
            pass.draw_indexed(0..self.index_count, 0, 0..count);
        }
        for (i, is_river) in [(0, false), (1, true)] {
            let (above, below) = (&self.above[4 + i][lamps], &self.below[1 + i][lamps]);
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
        let (near, place) = self.near(world, &view);
        if !near.wet && !self.spray.enabled {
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
        if !near.wet {
            pass.set_bind_group(1, &self.groups[0][self.wash.now], &[0]);
            self.spray.draw(cx.gpu, &mut pass, depth);
            return;
        }
        pass.set_bind_group(1, &self.groups[1][self.wash.now], &[(place * LOOK) as u32]);
        let look = self.look_of(world, place);
        let line = near.line.lit(&look, world.resource::<Sun>());
        let pictures = (depth, &self.shafts, &self.bottom, &self.glass.view);
        self.under
            .draw(cx.gpu, &mut pass, pictures, &line, look.motes);
        if self.spray.enabled && line.is_cut() {
            pass.set_bind_group(1, &self.groups[1][self.wash.now], &[0]);
            self.spray.draw(cx.gpu, &mut pass, depth);
        }
    }

    /// As [`near_of`], but where water flows that is what counts.
    fn near(&self, world: &World, view: &View) -> (Near, usize) {
        let (mut near, place) = near_of(world, view, &self.lakes);
        if place == 0 && self.flowing > 0.0 {
            self.glass.correct(&mut near, view);
        }
        (near, place)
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
        .chain([15, 16, 17, 18].map(|binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        }))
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
            entries: &[
                entry(0, color),
                entry(1, depth_picture()),
                entry(
                    2,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                ),
            ],
        })
}

/// What a pipeline draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    /// Sea where the small square of `wash.wgsl` is all that is shown of the shore.
    Near,
    /// Sea where the water of `wash.wgsl` is.
    Flowing,
    /// Sea that can show all there is.
    Shore,
    /// Sea that is too deep for anything of the shore.
    Open,
    Lake,
    /// It blends into the water that it flows into. That costs much more, as the GPU has to
    /// shade what lies behind too.
    River,
}

/// Compiles all of them at once. One after the other, a driver that has not seen them before
/// needs seconds. First those from above, and then those from below.
fn pipelines(
    gpu: &Gpu,
    groups: [&[Option<&wgpu::BindGroupLayout>]; 2],
) -> (
    [[wgpu::RenderPipeline; 2]; 6],
    [[wgpu::RenderPipeline; 2]; 3],
) {
    use Shape::{Flowing, Lake, Near, Open, River, Shore};
    std::thread::scope(|scope| {
        let start = |shape, is_above| {
            groups.map(|groups| scope.spawn(move || pipeline(gpu, groups, shape, is_above)))
        };
        let above = [Near, Flowing, Shore, Open, Lake, River].map(|shape| start(shape, true));
        let below = [Shore, Lake, River].map(|shape| start(shape, false));
        let ready = |work: std::thread::ScopedJoinHandle<'_, wgpu::RenderPipeline>| {
            work.join().expect("a shader that compiles")
        };
        (
            above.map(|both| both.map(ready)),
            below.map(|both| both.map(ready)),
        )
    })
}

fn pipeline(
    gpu: &Gpu,
    groups: &[Option<&wgpu::BindGroupLayout>],
    shape: Shape,
    is_above: bool,
) -> wgpu::RenderPipeline {
    let is_body = matches!(shape, Shape::Lake | Shape::River);
    let is_less = is_above && matches!(shape, Shape::Near | Shape::Flowing | Shape::Open);
    let (entry, hidden) = match (is_above, is_less) {
        (true, true) => ("less_fragment", wgpu::Face::Back),
        (true, false) => ("fragment", wgpu::Face::Back),
        (false, _) => ("from_below", wgpu::Face::Front),
    };
    let vertex = match (is_body, is_less) {
        (true, _) => "body_vertex",
        (_, true) => "less_vertex",
        _ => "vertex",
    };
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
            wgsl!("wash_seen.wgsl"),
            wgsl!("wash_look.wgsl"),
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
    let constants = [
        ("IS_BODY", is_body),
        ("HAS_FORMULA", shape == Shape::Shore),
        (
            "HAS_WASH",
            matches!(shape, Shape::Shore | Shape::Flowing | Shape::Near),
        ),
        ("IS_FINE", shape == Shape::Near),
    ]
    .map(|(name, is_on)| (name, f64::from(u8::from(is_on))));
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("water"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(vertex),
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
