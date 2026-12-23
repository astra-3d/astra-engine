//! Water that flows, around the camera: waves that break, run up the beach and drain.
//!
//! The surf of the shared crate is a formula, so that servers and players agree on it. In a
//! formula, waves cannot act on each other. So close to the camera the same waves are only the
//! source of a simulation of shallow water, which decides what they do on the beach. It is for
//! the eye alone: questions such as [`Waters::at`](ae_gem_water::Waters::at) get the formula.
//!
//! There are two squares of cells: a small one with small cells, and around it a wide one with
//! larger cells, which gives the small one its water. So wherever the camera goes, the water there
//! has flowed for a while already, and only gets finer. The formula takes over where cells are too
//! far away for the difference to be seen.
//!
//! The grids stand still in the world and wrap around, so a camera that moves only fills the
//! cells that come into them.

use std::num::NonZeroU64;
use std::time::Duration;

use ae_gem_water::{Hull, SHALLOW_WGSL};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Smooth, Wgsl, wgpu, wgsl};
use astra_engine_client::world::SECTOR_SIZE;

use crate::bottom::Bottom;
use crate::slopes;
use crate::wake::Wake;

/// Cells along a side. As in `wash.wgsl`.
const CELLS: i32 = 512;
/// How wide a cell of each square is, in metres.
const CELL: [f32; 2] = [0.25, 1.0];
/// How wide the squares are. As in `wash_seen.wgsl`.
const SIZE: [f32; 2] = [CELLS as f32 * CELL[SMALL], CELLS as f32 * CELL[WIDE]];
/// Deeper water is counted as this deep, in metres: waves are faster in deep water, and must not
/// cross a cell in one step.
const DEEPEST: [f64; 2] = [4.0, 10.0];
/// The squares in lists, and the layers of pictures.
const SMALL: usize = 0;
const WIDE: usize = 1;
/// Cells in a group that is filled, and by how many the square moves at least.
const GROUP: i32 = 8;
/// Cells in a group for all else.
const WIDE_GROUP: i32 = 16;
/// Nothing on the water is faster, in metres per second. Steps are so short that this does not
/// cross a cell in one of them.
const FASTEST: f32 = 14.5;
/// After a longer pause, or a jump in time, the water begins again with the formula.
const PAUSE: Duration = Duration::from_millis(250);
/// How long a pattern of foam goes with the water before another one takes its place. Time has
/// 1024 of them. As in `wash_look.wgsl`.
const TURN: f64 = 3.2;
/// From higher than this over the water the cells of each square are too small to be seen, in metres.
const HIGHEST: [[f32; 2]; 2] = [[45.0, 65.0], [200.0, 300.0]];
/// After it began again with the formula, it flows for so many seconds before it is shown, and is
/// all that is shown after so many. Until then waves have become their own and there is foam.
const BEGINS: [f32; 2] = [1.0, 2.5];
/// How many places where water has been thrown into the air are known. As in `wash.wgsl`.
const SPLASHES: u32 = 4096;
/// How many things that float lead the water around them. As in `wash.wgsl`.
const SHIPS: usize = 8;
/// The bytes between two uniforms in one buffer.
const APART: u64 = 256;

/// As `Wash` in `wash.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    first: [i32; 2],
    corner: [i32; 2],
    step: f32,
    frame: f32,
    again: [u32; 2],
    ships: Ships,
    count: u32,
    padding: [u32; 3],
}

/// What floats around the camera, as `ships` in `wash.wgsl`.
pub type Ships = [[f32; 4]; SHIPS];

/// The ships and other things that float closest to the camera: all with a [`Hull`] or a [`Wake`].
pub fn ships_around(world: &World, eye: Position) -> Ships {
    let fraction = world.get_resource::<FrameTime>().map(|time| time.fraction);
    let mut found: Vec<(f32, Entity, [f32; 4])> = Vec::new();
    let mut add = |entity, place: (Sector, Transform), smooth: Option<&Smooth>, long: f32| {
        let (sector, transform) = match (smooth, fraction) {
            (Some(smooth), Some(fraction)) => smooth.seen(place, fraction),
            _ => place,
        };
        let way = Position::new(sector, transform.translation) - eye;
        let away = Vec2::new(way.x, way.z).length();
        // `<=` leaves out what is not a number.
        if away <= SIZE[WIDE] / 2.0 && long > 0.0 && long.is_finite() {
            let at = [eye.local.x + way.x, eye.local.z + way.z];
            found.push((away, entity, [at[0], at[1], long / 2.0, 0.0]));
        }
    };
    type Place = (
        Entity,
        &'static Sector,
        &'static Transform,
        Option<&'static Smooth>,
    );
    if let Some(mut hulls) = world.try_query::<(Place, &Hull)>() {
        for ((entity, sector, transform, smooth), hull) in hulls.iter(world) {
            let size = hull.size();
            add(entity, (*sector, *transform), smooth, size.x.max(size.z));
        }
    }
    if let Some(mut wakes) = world.try_query_filtered::<(Place, &Wake), Without<Hull>>() {
        for ((entity, sector, transform, smooth), wake) in wakes.iter(world) {
            add(entity, (*sector, *transform), smooth, wake.size[0]);
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut out = Ships::default();
    for (out, (_, _, ship)) in out.iter_mut().zip(found) {
        *out = ship;
    }
    out
}

/// What the uniform of the water says about it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    /// The lowest place of each square, relative to the camera.
    pub low: [[f32; 2]; 2],
    /// How much of each is shown, from 0 to 1.
    pub part: [f32; 2],
}

/// Where the camera is, for [`WashWater::prepare`].
#[derive(Clone, Copy, Debug)]
pub struct Around {
    pub eye: Position,
    /// How far it is over the water, in metres.
    pub above: f32,
    /// Whether there is any shore in each of the squares of [`WashWater::around`].
    pub has_shore: [bool; 2],
    /// See [`ships_around`].
    pub ships: Ships,
}

/// The cells to fill: the first one, and how many along x and z.
type Strip = ([i32; 2], [i32; 2]);

pub struct WashWater {
    /// Each picture has a layer for each square, first the small one.
    pub surface: wgpu::TextureView,
    pub bends: wgpu::TextureView,
    /// Two each, that take turns. [`now`](Self::now) says which one is new.
    pub foam: [wgpu::TextureView; 2],
    pub drift: [wgpu::TextureView; 2],
    pub now: usize,
    squares: [Square; 2],
    gather: wgpu::ComputePipeline,
    gather_group: wgpu::BindGroup,
    time: Duration,
    /// For how many seconds it has flowed.
    age: f32,
    count: u32,
}

struct Square {
    /// How wide its cells are, in metres.
    cell: f32,
    /// The depth of the water, its speeds and the height of the ground. They take turns.
    #[cfg(test)]
    states: [wgpu::Texture; 2],
    uniform: wgpu::Buffer,
    fill: wgpu::ComputePipeline,
    /// Steps, and the last one of a frame.
    flow: [wgpu::ComputePipeline; 2],
    show: wgpu::ComputePipeline,
    /// Whichever of the two states, foams and drifts are new: `[state][now]`.
    fill_groups: [[wgpu::BindGroup; 2]; 2],
    /// From the first state to the second, and back.
    step_groups: [wgpu::BindGroup; 2],
    /// Reads the first of `foam` and `drift`, and the second.
    show_groups: [[wgpu::BindGroup; 2]; 2],
    /// Which state is new.
    state: usize,
    /// Where it is: the sector that cells are counted from, and the first of them.
    place: Option<(Sector, [i32; 2])>,
    plan: Plan,
}

/// What to do in this frame.
#[derive(Default)]
struct Plan {
    strips: Vec<Strip>,
    steps: u32,
}

impl Plan {
    fn is_work(&self) -> bool {
        self.steps > 0 || !self.strips.is_empty()
    }
}

/// The parts of a square that another one does not have, both `CELLS` wide.
fn strips([x, z]: [i32; 2], [old_x, old_z]: [i32; 2]) -> Vec<Strip> {
    let (by_x, by_z) = (x.saturating_sub(old_x), z.saturating_sub(old_z));
    if by_x.saturating_abs() >= CELLS || by_z.saturating_abs() >= CELLS {
        return vec![([x, z], [CELLS; 2])];
    }
    let mut out = Vec::new();
    if by_x != 0 {
        let from = if by_x > 0 { x + CELLS - by_x } else { x };
        out.push(([from, z], [by_x.abs(), CELLS]));
    }
    if by_z != 0 {
        let from = if by_z > 0 { z + CELLS - by_z } else { z };
        out.push(([x, from], [CELLS, by_z.abs()]));
    }
    out
}

/// The first cell of a square around a camera, counted from the middle of its sector.
fn first_of(eye: Position, cell: f32) -> [i32; 2] {
    let side = GROUP as f32 * cell;
    let half = CELLS as f32 * cell / 2.0;
    [eye.local.x, eye.local.z].map(|v| ((v - half) / side).round() as i32 * GROUP)
}

/// How many steps a frame needs.
fn steps_of(seconds: f32, cell: f32) -> u32 {
    (seconds * FASTEST / cell).ceil() as u32
}

/// Which of the two patterns begins again between two moments. They take turns.
fn begin_again(before: Duration, now: Duration) -> [u32; 2] {
    [0.0, 0.5].map(|late| {
        let turn = |time: Duration| (time.as_secs_f64() / TURN + late).floor();
        u32::from(turn(before) != turn(now))
    })
}

impl Seen {
    /// Whether nothing but the simulation is shown in a square, with its lowest corner relative to
    /// the camera. As `is_all_wash` in `wash_seen.wgsl`, with a little room.
    pub fn is_all(&self, corner: [f32; 2], size: f32) -> bool {
        self.has(WIDE, 100.5, corner, size)
    }

    /// Whether only the small one of its squares is shown there. As `wash_fine`, with a little room.
    pub fn is_fine(&self, corner: [f32; 2], size: f32) -> bool {
        self.has(SMALL, 16.5, corner, size)
    }

    /// Whether all of a square is at least `room` metres inside of one of the simulation.
    fn has(&self, square: usize, room: f32, corner: [f32; 2], size: f32) -> bool {
        let lows = self.low[square].iter().zip(corner);
        let mut sides = lows.map(|(low, corner)| [low + room, corner]);
        self.part[square] >= 1.0
            && sides.all(|[from, corner]| {
                corner >= from && corner + size <= from + SIZE[square] - 2.0 * room
            })
    }
}

impl WashWater {
    pub fn new(gpu: &Gpu, water: &wgpu::Buffer, bottom: &Bottom, spray: &wgpu::Buffer) -> Self {
        let picture = |label, format, layers| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: CELLS as u32,
                    height: CELLS as u32,
                    depth_or_array_layers: layers,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::STORAGE_BINDING
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        const EXACT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
        const HALF: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
        let foam = [0, 1].map(|_| picture("foam on flowing water", HALF, 2));
        let drift = [0, 1].map(|_| picture("way of flowing water", HALF, 2));
        let surface = picture("surface of flowing water", HALF, 2);
        let bends = picture("slopes of flowing water", HALF, 2);
        let whole = |texture: &wgpu::Texture| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
        };
        let layer = |texture: &wgpu::Texture, dimension, square: usize| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(dimension),
                base_array_layer: square as u32,
                array_layer_count: Some(1),
                ..Default::default()
            })
        };
        let flat = |texture: &wgpu::Texture, square| {
            layer(texture, wgpu::TextureViewDimension::D2, square)
        };
        // As `Splashes` in `wash.wgsl`.
        let splashes = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("splashes"),
            size: 16 + u64::from(SPLASHES) * 32,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("flowing water"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let sampled = |filterable, view_dimension| wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension,
            multisampled: false,
        };
        use wgpu::TextureViewDimension::{D2, D2Array};
        let written = |format| wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format,
            view_dimension: D2,
        };
        // The numbers of the bindings are those of `wash.wgsl`.
        let layout = |types: &[(u32, wgpu::BindingType)]| {
            let mut entries: Vec<_> = types
                .iter()
                .map(|&(binding, ty)| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty,
                    count: None,
                })
                .collect();
            let common = [
                slopes::buffer_type(wgpu::BufferBindingType::Uniform),
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: None,
                },
                slopes::buffer_type(wgpu::BufferBindingType::Storage { read_only: true }),
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
            ];
            entries.extend(
                (0..)
                    .zip(common)
                    .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
                        binding,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty,
                        count: None,
                    }),
            );
            gpu.device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("flowing water"),
                    entries: &entries,
                })
        };
        let uniforms = [SMALL, WIDE].map(|_| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("flowing water"),
                size: APART * 3,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let group = |layout: &wgpu::BindGroupLayout,
                     square: usize,
                     more: &[(u32, wgpu::BindingResource<'_>)]| {
            let mut entries = vec![
                (0, water.as_entire_binding()),
                (
                    1,
                    wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &uniforms[square],
                        offset: 0,
                        size: NonZeroU64::new(size_of::<Uniform>() as u64),
                    }),
                ),
                (2, bottom.table.as_entire_binding()),
                (3, wgpu::BindingResource::TextureView(&bottom.view)),
            ];
            entries.extend_from_slice(more);
            let entries: Vec<_> = entries
                .into_iter()
                .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
                .collect();
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("flowing water"),
                layout,
                entries: &entries,
            })
        };
        use wgpu::BindingResource::{Sampler, TextureView as View};
        let changed = slopes::buffer_type(wgpu::BufferBindingType::Storage { read_only: false });
        let smooth = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let step_layout = layout(&[
            (4, sampled(false, D2)),
            (5, written(EXACT)),
            (12, smooth),
            (15, sampled(true, D2Array)),
        ]);
        let fill_layout = layout(&[
            (5, written(EXACT)),
            (7, written(HALF)),
            (9, written(HALF)),
            (12, smooth),
            (15, sampled(true, D2Array)),
            (16, sampled(true, D2)),
            (17, sampled(true, D2)),
        ]);
        let show_layout = layout(&[
            (4, sampled(false, D2)),
            (6, sampled(true, D2)),
            (7, written(HALF)),
            (8, sampled(true, D2)),
            (9, written(HALF)),
            (10, written(HALF)),
            (11, written(HALF)),
            (12, smooth),
            (13, changed),
            (16, sampled(true, D2)),
            (17, sampled(true, D2)),
        ]);
        let gather_layout = layout(&[(13, changed), (14, changed)]);
        let gather_group = group(
            &gather_layout,
            SMALL,
            &[
                (13, splashes.as_entire_binding()),
                (14, spray.as_entire_binding()),
            ],
        );
        let shallow = Wgsl {
            name: "shallow.wgsl",
            source: SHALLOW_WGSL,
        };
        let module = gpu.shader(
            "flowing water",
            &[
                shallow,
                wgsl!("layout.wgsl"),
                wgsl!("surf.wgsl"),
                wgsl!("bed.wgsl"),
                wgsl!("wash_seen.wgsl"),
                wgsl!("wash.wgsl"),
            ],
        );
        let compute = |layout, entry, constants: &[(&str, f64)]| {
            let layout = gpu
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some(entry),
                    bind_group_layouts: &[Some(layout)],
                    immediate_size: 0,
                });
            gpu.device
                .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&layout),
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants,
                        ..Default::default()
                    },
                    cache: None,
                })
        };
        let outer_surface = layer(&surface, D2Array, WIDE);
        let square = |square: usize| {
            let states = [0, 1].map(|_| picture("flowing water", EXACT, 1));
            let state = states.each_ref().map(|state| flat(state, 0));
            let [foams, drifts] =
                [&foam, &drift].map(|both| both.each_ref().map(|picture| flat(picture, square)));
            // The wide square binds its own ones here, which it never reads.
            let [outer_foams, outer_drifts] =
                [&foam, &drift].map(|both| both.each_ref().map(|picture| flat(picture, WIDE)));
            let step_groups = [0, 1].map(|from| {
                let parts = [
                    (4, View(&state[from])),
                    (5, View(&state[1 - from])),
                    (12, Sampler(&sampler)),
                    (15, View(&outer_surface)),
                ];
                group(&step_layout, square, &parts)
            });
            // The wide square has run before the small one, so its new pictures are the others.
            let fill_groups = [0, 1].map(|from| {
                [0, 1].map(|now| {
                    let parts = [
                        (5, View(&state[from])),
                        (7, View(&foams[now])),
                        (9, View(&drifts[now])),
                        (12, Sampler(&sampler)),
                        (15, View(&outer_surface)),
                        (16, View(&outer_foams[1 - now])),
                        (17, View(&outer_drifts[1 - now])),
                    ];
                    group(&fill_layout, square, &parts)
                })
            });
            let [own_surface, own_bends] = [&surface, &bends].map(|picture| flat(picture, square));
            let show_groups = [0, 1].map(|from| {
                [0, 1].map(|now| {
                    // What a shader writes cannot be read there as well.
                    let outer = if square == WIDE { now } else { 1 - now };
                    let parts = [
                        (4, View(&state[from])),
                        (6, View(&foams[now])),
                        (7, View(&foams[1 - now])),
                        (8, View(&drifts[now])),
                        (9, View(&drifts[1 - now])),
                        (10, View(&own_surface)),
                        (11, View(&own_bends)),
                        (12, Sampler(&sampler)),
                        (13, splashes.as_entire_binding()),
                        (16, View(&outer_foams[outer])),
                        (17, View(&outer_drifts[outer])),
                    ];
                    group(&show_layout, square, &parts)
                })
            });
            let common = [
                ("CELL", f64::from(CELL[square])),
                ("HAS_OUTER", f64::from(u8::from(square == SMALL))),
                ("CONTACT_FADES", 0.0),
                ("DEEPEST", DEEPEST[square]),
            ];
            let [is_step, is_last] = [0.0, 1.0].map(|is_last| {
                let [cell, outer, fades, deepest] = common;
                [cell, outer, fades, deepest, ("IS_LAST", is_last)]
            });
            Square {
                cell: CELL[square],
                #[cfg(test)]
                states,
                uniform: uniforms[square].clone(),
                fill: compute(&fill_layout, "fill", &common),
                flow: [is_step, is_last].map(|constants| compute(&step_layout, "flow", &constants)),
                show: compute(&show_layout, "show", &common),
                fill_groups,
                step_groups,
                show_groups,
                state: 0,
                place: None,
                plan: Plan::default(),
            }
        };
        Self {
            squares: [SMALL, WIDE].map(square),
            gather: compute(&gather_layout, "gather", &[]),
            gather_group,
            surface: whole(&surface),
            bends: whole(&bends),
            foam: foam.each_ref().map(whole),
            drift: drift.each_ref().map(whole),
            now: 0,
            time: Duration::ZERO,
            age: 0.0,
            count: 0,
        }
    }

    /// The lowest corner of each square around a camera, relative to it, and how wide it is.
    pub fn around(eye: Position) -> [([f32; 2], f32); 2] {
        [SMALL, WIDE].map(|square| {
            let first = first_of(eye, CELL[square]).map(|cell| cell as f32 * CELL[square]);
            (
                [first[0] - eye.local.x, first[1] - eye.local.z],
                SIZE[square],
            )
        })
    }

    /// Finds out what there is to do at a moment of the sea. `is_other` says that the ground or
    /// the sea is another one than in the last frame.
    pub fn prepare(&mut self, gpu: &Gpu, around: &Around, time: Duration, is_other: bool) -> Seen {
        let mut part = HIGHEST.map(|[near, far]| {
            let part = (far - around.above.abs()) / (far - near);
            if part > 0.0 { part.min(1.0) } else { 0.0 }
        });
        for (part, has_shore) in part.iter_mut().zip(around.has_shore) {
            *part *= f32::from(u8::from(has_shore));
        }
        // The small one gets its water from the wide one.
        if part[WIDE] <= 0.0 {
            part = [0.0; 2];
        }
        let since = time.checked_sub(self.time).filter(|since| *since <= PAUSE);
        let mut frame = since.unwrap_or_default().as_secs_f32();
        let again = begin_again(self.time, time);
        self.time = time;
        let mut goes_on = !is_other && since.is_some();
        for square in [WIDE, SMALL] {
            let is_shown = part[square] > 0.0;
            let has_water = self.squares[square].prepare(around.eye, frame, is_shown, goes_on);
            if square == WIDE && !has_water {
                goes_on = false;
                frame = 0.0;
                self.age = 0.0;
            }
        }
        for square in self.squares.iter().filter(|square| square.place.is_some()) {
            square.send(
                gpu,
                Uniform {
                    frame,
                    again,
                    ships: around.ships,
                    count: self.count,
                    ..Default::default()
                },
            );
        }
        self.age += frame;
        self.count = self.count.wrapping_add(1);
        let [begins, ends] = BEGINS;
        let begun = ((self.age - begins) / (ends - begins)).clamp(0.0, 1.0);
        Seen {
            low: Self::around(around.eye).map(|(low, _)| low),
            part: part.map(|part| part * begun),
        }
    }

    /// Lets the water flow. `has_spray` says that what it throws into the air is drawn.
    pub fn run(&mut self, pass: &mut wgpu::ComputePass<'_>, has_spray: bool) {
        if self.squares.iter().any(|square| square.plan.is_work()) {
            for square in [WIDE, SMALL] {
                self.squares[square].run(pass, self.now);
            }
            self.now = 1 - self.now;
        }
        if has_spray && self.squares[SMALL].place.is_some() {
            pass.set_pipeline(&self.gather);
            pass.set_bind_group(0, &self.gather_group, &[0]);
            pass.dispatch_workgroups(SPLASHES / 64, 1, 1);
        }
    }
}

impl Square {
    /// Moves to a camera. Returns whether it still has water from the last frame. Without
    /// `goes_on` it has not.
    fn prepare(&mut self, eye: Position, frame: f32, is_shown: bool, goes_on: bool) -> bool {
        self.plan = Plan::default();
        let old = self.place.take().filter(|_| goes_on && is_shown);
        if !is_shown {
            return false;
        }
        let first = first_of(eye, self.cell);
        self.place = Some((eye.sector, first));
        // Where it was, counted from the sector of the camera.
        let sector = (SECTOR_SIZE / self.cell) as i32;
        let before = old.and_then(|(old, [x, z])| {
            let by = |old: i32, new: i32| old.checked_sub(new)?.checked_mul(sector);
            Some([
                x.checked_add(by(old.x, eye.sector.x)?)?,
                z.checked_add(by(old.z, eye.sector.z)?)?,
            ])
        });
        let all = vec![(first, [CELLS; 2])];
        self.plan.strips = before.map_or(all.clone(), |before| strips(first, before));
        let has_water = self.plan.strips != all;
        self.plan.steps = if has_water {
            steps_of(frame, self.cell)
        } else {
            0
        };
        has_water
    }

    /// `uniform` has what is the same for both squares.
    fn send(&self, gpu: &Gpu, mut uniform: Uniform) {
        let Some((_, first)) = self.place else { return };
        uniform.first = first;
        // A step of no length would divide by nothing.
        uniform.step = (uniform.frame / self.plan.steps.max(1) as f32).max(1e-4);
        let corners = self.plan.strips.iter().map(|(corner, _)| *corner);
        for (i, corner) in (0..).zip(std::iter::once(first).chain(corners)) {
            uniform.corner = corner;
            gpu.queue
                .write_buffer(&self.uniform, i * APART, bytemuck::bytes_of(&uniform));
        }
    }

    /// One frame. `now` says which of the pictures of foam are those of the last one.
    fn run(&mut self, pass: &mut wgpu::ComputePass<'_>, now: usize) {
        if self.place.is_none() {
            return;
        }
        for (i, (_, size)) in (1_u32..).zip(&self.plan.strips) {
            pass.set_pipeline(&self.fill);
            pass.set_bind_group(0, &self.fill_groups[self.state][now], &[i * APART as u32]);
            let [x, z] = size.map(|cells| (cells / GROUP) as u32);
            pass.dispatch_workgroups(x, z, 1);
        }
        let all = (CELLS / WIDE_GROUP) as u32;
        for i in 1..=self.plan.steps {
            pass.set_pipeline(&self.flow[usize::from(i == self.plan.steps)]);
            pass.set_bind_group(0, &self.step_groups[self.state], &[0]);
            pass.dispatch_workgroups(all, all, 1);
            self.state = 1 - self.state;
        }
        pass.set_pipeline(&self.show);
        pass.set_bind_group(0, &self.show_groups[self.state][now], &[0]);
        pass.dispatch_workgroups(all, all, 1);
    }
}

#[cfg(test)]
mod tests {
    use ae_gem_water::{Bed, Moment, Sea, Waves};

    use super::*;

    #[test]
    fn a_square_that_moves_fills_only_what_is_new() {
        assert!(strips([8, 16], [8, 16]).is_empty());
        let all = |first| vec![(first, [CELLS; 2])];
        assert_eq!(strips([600, 0], [0, 0]), all([600, 0]));
        for (x, z) in [(8, 0), (-16, 0), (0, 24), (-8, -40), (504, 8)] {
            let found = strips([x, z], [0, 0]);
            let is_new = |cx: i32, cz: i32| !(0..CELLS).contains(&cx) || !(0..CELLS).contains(&cz);
            for cz in (z..z + CELLS).step_by(8) {
                for cx in (x..x + CELLS).step_by(8) {
                    let is_filled = found.iter().any(|([fx, fz], [w, h])| {
                        (*fx..fx + w).contains(&cx) && (*fz..fz + h).contains(&cz)
                    });
                    assert_eq!(is_filled, is_new(cx, cz), "{x} {z}: {cx} {cz}");
                }
            }
        }
    }

    /// A beach that rises towards negative z, with the simulation around a camera on it.
    struct Beach {
        gpu: Gpu,
        water: wgpu::Buffer,
        bottom: Bottom,
        wash: WashWater,
        bed: Bed,
        time: Duration,
        ships: Ships,
    }

    const EYE: Position = Position {
        sector: Sector::ORIGIN,
        local: Vec3::new(3.0, 2.0, -7.0),
    };

    /// How high the sand is, `z` metres out.
    fn sand(z: f32) -> f32 {
        z * if z < 0.0 { -0.07 } else { -0.05 }
    }

    impl Beach {
        fn new(gpu: Gpu) -> Self {
            let bed = Bed::cook(Sector::new(-1, -1), [2, 2], 0.0, |place| {
                let way = place - Position::default();
                sand(way.z + (way.x * 0.05).sin() * 2.0)
            });
            let buffer = |size, usage| {
                gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: None,
                    size,
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            };
            let water = buffer(1024, wgpu::BufferUsages::UNIFORM);
            let spray = buffer(1 << 18, wgpu::BufferUsages::STORAGE);
            let bottom = Bottom::new(&gpu);
            let wash = WashWater::new(&gpu, &water, &bottom, &spray);
            Self {
                water,
                bottom,
                wash,
                bed: bed.unwrap(),
                time: Duration::from_secs(40),
                ships: Ships::default(),
                gpu,
            }
        }

        /// Lets waves of this height come in.
        fn run(&mut self, height: f32, seconds: u32) {
            let number = waves(12.0).surf().number;
            for _ in 0..seconds * 30 {
                self.time += Duration::from_nanos(33_333_333);
                let gpu = &self.gpu;
                let is_other = self.bottom.prepare(gpu, &self.bed, EYE, 0.0);
                let mut uniform: crate::draw::Uniform = bytemuck::Zeroable::zeroed();
                uniform.level = -EYE.local.y;
                uniform.corner = [EYE.local.x, EYE.local.z];
                uniform.wind = [0.0, -1.0];
                uniform.time = Moment::after(self.time).seconds() as f32;
                uniform.surf = height;
                uniform.surf_number = number;
                uniform.spray = 1.0;
                let bytes = bytemuck::bytes_of(&uniform);
                gpu.queue.write_buffer(&self.water, 0, bytes);
                let around = Around {
                    eye: EYE,
                    above: EYE.local.y,
                    has_shore: [true; 2],
                    ships: self.ships,
                };
                self.wash.prepare(gpu, &around, self.time, is_other);
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                let mut pass = encoder.begin_compute_pass(&Default::default());
                self.wash.run(&mut pass, true);
                drop(pass);
                gpu.queue.submit([encoder.finish()]);
            }
        }

        /// For each cell its place along the shore and out from it, counted from the lowest one,
        /// and then the depth of the water, the speeds through two sides and the height of the
        /// sand.
        fn cells(&self) -> Vec<([i32; 2], [f32; 4])> {
            let gpu = &self.gpu;
            let row = CELLS as u32 * 16;
            let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: u64::from(row) * CELLS as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            let square = &self.wash.squares[SMALL];
            let texture = &square.states[square.state];
            encoder.copy_texture_to_buffer(
                texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row),
                        rows_per_image: None,
                    },
                },
                texture.size(),
            );
            gpu.queue.submit([encoder.finish()]);
            buffer.map_async(wgpu::MapMode::Read, .., |result| result.unwrap());
            let wait = wgpu::PollType::wait_indefinitely();
            gpu.device.poll(wait).unwrap();
            let bytes = buffer.get_mapped_range(..).unwrap();
            let first = first_of(EYE, CELL[SMALL]);
            let cells = bytes.as_chunks::<16>().0.iter().enumerate();
            cells
                .map(|(i, cell)| {
                    let place = [i as i32 % CELLS, i as i32 / CELLS];
                    let place = [0, 1].map(|axis| (place[axis] - first[axis]).rem_euclid(CELLS));
                    (place, bytemuck::pod_read_unaligned(cell))
                })
                .collect()
        }
    }

    fn waves(wind: f32) -> Waves {
        Waves::of(&Sea {
            wind: [0.0, -wind],
            ..Sea::default()
        })
    }

    /// Without waves the water stays level, also where it ends on uneven sand. The formula always
    /// sends a little water up the beach, 4 cm high, which comes in at the sides of the square. So
    /// it is only nearly still in the middle.
    #[test]
    fn still_water_stays_still() {
        let Some(gpu) = Gpu::for_test() else { return };
        let mut beach = Beach::new(gpu);
        beach.run(0.0, 20);
        let middle = 160..CELLS - 160;
        let cells = beach.cells().into_iter();
        for (at, [depth, u, v, ground]) in cells.filter(|([x, _], _)| middle.contains(x)) {
            assert!(depth >= 0.0, "{at:?}: {depth}");
            assert!(u.hypot(v) < 0.35, "{at:?}: {u} {v}");
            let level = depth + ground;
            assert!(depth < 0.01 || level.abs() < 0.02, "{at:?}: {level}");
        }
    }

    /// Waves run up the beach and never grow without end. When there are none any more, the sand
    /// falls dry.
    #[test]
    fn waves_run_up_and_drain() {
        let Some(gpu) = Gpu::for_test() else { return };
        let mut beach = Beach::new(gpu);
        let [storm, calm] = [16.0, 0.0].map(|wind| waves(wind).surf().height);
        let mut highest = -9.0_f32;
        let mut fastest = [0.0_f32; 2];
        for _ in 0..12 {
            beach.run(storm, 1);
            for (z, [depth, u, v, ground]) in beach.cells() {
                assert!((0.0..9.0).contains(&depth), "{z:?}: {depth}");
                assert!(u.is_finite() && v.is_finite(), "{z:?}: {u} {v}");
                if depth > 0.03 {
                    highest = highest.max(ground);
                    fastest = [fastest[0].min(v), fastest[1].max(v)];
                }
            }
        }
        println!("up to {highest} m high, {fastest:?} m/s");
        // It runs up faster than back, and both ways.
        assert!((0.3..2.3).contains(&highest), "{highest}");
        assert!(fastest[0] < -1.5 && fastest[1] > 0.5, "{fastest:?}");
        assert!(fastest[0] > -9.0 && fastest[1] < 9.0, "{fastest:?}");
        beach.run(calm, 35);
        let left = beach.cells().into_iter();
        let left = left.filter(|(_, [_, _, _, ground])| *ground > 0.15);
        let deepest = left.map(|(_, [depth, ..])| depth).fold(0.0, f32::max);
        assert!(deepest < 0.02, "{deepest}");
    }

    /// Boats ride on the formula, and the water around them is what flows. So both have to be
    /// about the same there. Elsewhere in the surf they are not.
    #[test]
    fn boats_fit_into_the_water() {
        let Some(gpu) = Gpu::for_test() else { return };
        let mut beach = Beach::new(gpu);
        // In water that is 1 m, 1.6 m and 2.4 m deep.
        let boats = [[-22.0, 20.0], [2.0, 32.0], [28.0, 48.0]];
        for (ship, [x, z]) in beach.ships.iter_mut().zip(boats) {
            *ship = [x, z, 2.5, 0.0];
        }
        let surf = waves(12.0).surf();
        beach.run(surf.height, 20);
        let first = first_of(EYE, CELL[SMALL]);
        let mut off = [vec![], vec![]];
        for _ in 0..24 {
            beach.run(surf.height, 1);
            for ([x, z], [depth, _, _, ground]) in beach.cells() {
                let at = [x + first[0], z + first[1]].map(|cell| (cell as f32 + 0.5) * CELL[SMALL]);
                let away = boats.map(|[x, z]| (at[0] - x).hypot(at[1] - z));
                let away = away.into_iter().fold(f32::MAX, f32::min);
                let is_elsewhere =
                    away > 10.0 && at[0].abs() < 30.0 && (16.0..52.0).contains(&at[1]);
                if away > 2.0 && !is_elsewhere {
                    continue;
                }
                let place = Position::new(EYE.sector, Vec3::new(at[0], 0.0, at[1]));
                let coast = beach.bed.coast(place, 0.0);
                let moment = Moment::after(beach.time);
                let formula = surf.lift(&coast, place, moment, 0.0).height;
                off[usize::from(is_elsewhere)].push((depth + ground - formula).abs());
            }
        }
        let [boats, elsewhere] = off.map(|mut off| {
            off.sort_by(f32::total_cmp);
            [0.5, 0.95].map(|part| off[((off.len() - 1) as f32 * part) as usize])
        });
        println!("half and most: {boats:?} m at boats, {elsewhere:?} m elsewhere");
        assert!(boats[0] < 0.05 && boats[1] < 0.2, "{boats:?}");
        // It keeps time with the formula, and the sea does not sink.
        assert!(elsewhere[0] < 0.25, "{elsewhere:?}");
    }

    #[test]
    fn steps_are_never_too_long() {
        for cell in CELL {
            for seconds in [0.0, 1.0 / 240.0, 1.0 / 60.0, 1.0 / 30.0, 0.25] {
                let steps = steps_of(seconds, cell);
                assert!(steps == 0 || seconds / steps as f32 * FASTEST <= cell * 1.001);
                assert_eq!(steps == 0, seconds == 0.0);
            }
        }
    }
}
