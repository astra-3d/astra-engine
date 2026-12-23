//! Water that flows, around the camera: waves that break, run up the beach and drain.
//!
//! The surf of the shared crate is a formula, so that servers and players agree on it. In a
//! formula, waves cannot act on each other. So close to the camera the same waves are only the
//! source of a simulation of shallow water, which decides what they do on the beach. It is for
//! the eye alone: questions such as [`Waters::at`](ae_gem_water::Waters::at) get the formula.
//!
//! The grid stands still in the world and wraps around, so a camera that moves only fills the
//! cells that come into it.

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
/// How wide a cell is, in metres. As in `wash.wgsl`.
const CELL: f32 = 0.25;
/// How wide all of it is. As in `wash_seen.wgsl`.
const SIZE: f32 = CELLS as f32 * CELL;
/// Cells in a group that is filled, and by how many the square moves at least.
const GROUP: i32 = 8;
/// Cells in a group for all else.
const WIDE_GROUP: i32 = 16;
/// The longest step, in seconds. With more, the fastest waves would cross a cell in one step.
const LONGEST: f32 = 1.0 / 58.0;
/// After a longer pause, or a jump in time, the water begins again with the formula.
const PAUSE: Duration = Duration::from_millis(250);
/// How long a pattern of foam goes with the water before another one takes its place. Time has
/// 1024 of them. As in `wash_look.wgsl`.
const TURN: f64 = 3.2;
/// From higher than this over the water the cells are too small to be seen, in metres.
const HIGHEST: [f32; 2] = [45.0, 65.0];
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
        if away <= SIZE && long > 0.0 && long.is_finite() {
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
    /// The lowest place, relative to the camera.
    pub low: [f32; 2],
    /// How much of it is shown, from 0 to 1.
    pub part: f32,
}

/// The cells to fill: the first one, and how many along x and z.
type Strip = ([i32; 2], [i32; 2]);

pub struct WashWater {
    pub surface: wgpu::TextureView,
    pub bends: wgpu::TextureView,
    /// Two each, that take turns. [`now`](Self::now) says which one is new.
    pub foam: [wgpu::TextureView; 2],
    pub drift: [wgpu::TextureView; 2],
    pub now: usize,
    /// The depth of the water, its speeds and the height of the ground. They take turns too.
    #[cfg(test)]
    states: [wgpu::TextureView; 2],
    uniform: wgpu::Buffer,
    fill: wgpu::ComputePipeline,
    /// Steps, and the last one of a frame.
    flow: [wgpu::ComputePipeline; 2],
    show: wgpu::ComputePipeline,
    gather: wgpu::ComputePipeline,
    gather_group: wgpu::BindGroup,
    /// Whichever of the two states, foams and drifts are new: `[state][now]`.
    fill_groups: [[wgpu::BindGroup; 2]; 2],
    /// From the first state to the second, and back.
    step_groups: [wgpu::BindGroup; 2],
    /// Reads the first of `foam` and `drift`, and the second.
    show_groups: [[wgpu::BindGroup; 2]; 2],
    /// Which state is new.
    state: usize,
    /// Where the square is: the sector that cells are counted from, and the first of them.
    place: Option<(Sector, [i32; 2])>,
    time: Duration,
    /// For how many seconds it has flowed.
    age: f32,
    plan: Plan,
}

/// What to do in this frame.
#[derive(Default)]
struct Plan {
    strips: Vec<Strip>,
    steps: u32,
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

/// The first cell of the square around a camera, counted from the middle of its sector.
fn first_of(eye: Position) -> [i32; 2] {
    let side = GROUP as f32 * CELL;
    [eye.local.x, eye.local.z].map(|v| ((v - SIZE / 2.0) / side).round() as i32 * GROUP)
}

/// How many steps a frame needs.
fn steps_of(seconds: f32) -> u32 {
    (seconds / LONGEST).ceil() as u32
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
        const ROOM: f32 = 14.5;
        self.part >= 1.0
            && corner
                .iter()
                .zip(self.low)
                .all(|(corner, low)| *corner >= low + ROOM && corner + size <= low + SIZE - ROOM)
    }
}

impl WashWater {
    pub fn new(gpu: &Gpu, water: &wgpu::Buffer, bottom: &Bottom, spray: &wgpu::Buffer) -> Self {
        let picture = |label, format| {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: CELLS as u32,
                    height: CELLS as u32,
                    depth_or_array_layers: 1,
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
            });
            texture.create_view(&Default::default())
        };
        const EXACT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
        const HALF: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
        let state = [0, 1].map(|_| picture("flowing water", EXACT));
        let foam = [0, 1].map(|_| picture("foam on flowing water", HALF));
        let drift = [0, 1].map(|_| picture("way of flowing water", HALF));
        let surface = picture("surface of flowing water", HALF);
        let bends = picture("slopes of flowing water", HALF);
        let uniform = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("flowing water"),
            size: APART * 3,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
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

        let sampled = |filterable| wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let written = |format| wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format,
            view_dimension: wgpu::TextureViewDimension::D2,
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
        let group = |layout: &wgpu::BindGroupLayout, more: &[(u32, wgpu::BindingResource<'_>)]| {
            let mut entries = vec![
                (0, water.as_entire_binding()),
                (
                    1,
                    wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &uniform,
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
        let step_layout = layout(&[(4, sampled(false)), (5, written(EXACT))]);
        let fill_layout = layout(&[(5, written(EXACT)), (7, written(HALF)), (9, written(HALF))]);
        let show_layout = layout(&[
            (4, sampled(false)),
            (6, sampled(true)),
            (7, written(HALF)),
            (8, sampled(true)),
            (9, written(HALF)),
            (10, written(HALF)),
            (11, written(HALF)),
            (
                12,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ),
            (13, changed),
        ]);
        let gather_layout = layout(&[(13, changed), (14, changed)]);
        let gather_group = group(
            &gather_layout,
            &[
                (13, splashes.as_entire_binding()),
                (14, spray.as_entire_binding()),
            ],
        );
        let step_groups = [0, 1].map(|from| {
            let parts = [(4, View(&state[from])), (5, View(&state[1 - from]))];
            group(&step_layout, &parts)
        });
        let fill_groups = [0, 1].map(|from| {
            [0, 1].map(|now| {
                let parts = [
                    (5, View(&state[from])),
                    (7, View(&foam[now])),
                    (9, View(&drift[now])),
                ];
                group(&fill_layout, &parts)
            })
        });
        let show_groups = [0, 1].map(|from| {
            [0, 1].map(|now| {
                let parts = [
                    (4, View(&state[from])),
                    (6, View(&foam[now])),
                    (7, View(&foam[1 - now])),
                    (8, View(&drift[now])),
                    (9, View(&drift[1 - now])),
                    (10, View(&surface)),
                    (11, View(&bends)),
                    (12, Sampler(&sampler)),
                    (13, splashes.as_entire_binding()),
                ];
                group(&show_layout, &parts)
            })
        });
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
                wgsl!("wash.wgsl"),
            ],
        );
        let compute = |layout, entry| slopes::compute(gpu, &module, Some(layout), entry);
        let flow_layout = gpu
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("flow"),
                bind_group_layouts: &[Some(&step_layout)],
                immediate_size: 0,
            });
        let flow = [0.0, 1.0].map(|is_last| {
            gpu.device
                .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some("flow"),
                    layout: Some(&flow_layout),
                    module: &module,
                    entry_point: Some("flow"),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &[("IS_LAST", is_last)],
                        ..Default::default()
                    },
                    cache: None,
                })
        });
        Self {
            fill: compute(&fill_layout, "fill"),
            flow,
            state: 0,
            show: compute(&show_layout, "show"),
            gather: compute(&gather_layout, "gather"),
            gather_group,
            surface,
            bends,
            foam,
            drift,
            now: 0,
            #[cfg(test)]
            states: state,
            uniform,
            fill_groups,
            step_groups,
            show_groups,
            place: None,
            time: Duration::ZERO,
            age: 0.0,
            plan: Plan::default(),
        }
    }

    /// The lowest corner of the square around a camera, relative to it, and how wide it is.
    pub fn around(eye: Position) -> ([f32; 2], f32) {
        let first = first_of(eye).map(|cell| cell as f32 * CELL);
        ([first[0] - eye.local.x, first[1] - eye.local.z], SIZE)
    }

    /// Finds out what there is to do for a camera that is `above` the water, at a moment of the
    /// sea. `is_other` says that the ground or the sea is another one than in the last frame. See
    /// [`ships_around`] for `ships`.
    pub fn prepare(
        &mut self,
        gpu: &Gpu,
        eye: Position,
        above: f32,
        time: Duration,
        is_other: bool,
        ships: Ships,
    ) -> Seen {
        self.plan = Plan::default();
        let [near, far] = HIGHEST;
        let part = ((far - above.abs()) / (far - near)).clamp(0.0, 1.0);
        if part <= 0.0 || !part.is_finite() {
            self.place = None;
            return Seen::default();
        }
        let first = first_of(eye);
        let since = time.checked_sub(self.time).filter(|since| *since <= PAUSE);
        let sector = (SECTOR_SIZE / CELL) as i32;
        // Where the square was, counted from the sector of the camera.
        let before = self.place.filter(|_| !is_other && since.is_some());
        let before = before.and_then(|(old, [x, z])| {
            let by = |old: i32, new: i32| old.checked_sub(new)?.checked_mul(sector);
            Some([
                x.checked_add(by(old.x, eye.sector.x)?)?,
                z.checked_add(by(old.z, eye.sector.z)?)?,
            ])
        });
        let mut frame = since.unwrap_or_default().as_secs_f32();
        self.plan.strips = match before {
            Some(before) => strips(first, before),
            None => vec![(first, [CELLS; 2])],
        };
        if before.is_none() {
            frame = 0.0;
            self.age = 0.0;
        }
        self.age += frame;
        let [begins, ends] = BEGINS;
        let part = part * ((self.age - begins) / (ends - begins)).clamp(0.0, 1.0);
        self.plan.steps = steps_of(frame);
        let mut uniform = Uniform {
            first,
            corner: first,
            step: frame / self.plan.steps.max(1) as f32,
            frame,
            again: begin_again(self.time, time),
            ships,
        };
        // A step of no length would divide by nothing.
        uniform.step = uniform.step.max(1e-4);
        self.place = Some((eye.sector, first));
        self.time = time;
        for (i, corner) in (0..)
            .zip(std::iter::once(first).chain(self.plan.strips.iter().map(|(corner, _)| *corner)))
        {
            uniform.corner = corner;
            gpu.queue
                .write_buffer(&self.uniform, i * APART, bytemuck::bytes_of(&uniform));
        }
        let low = Self::around(eye).0;
        Seen { low, part }
    }

    /// Lets the water flow. `has_spray` says that what it throws into the air is drawn.
    pub fn run(&mut self, pass: &mut wgpu::ComputePass<'_>, has_spray: bool) {
        if self.place.is_none() {
            return;
        }
        if self.plan.steps > 0 || !self.plan.strips.is_empty() {
            self.flow(pass);
        }
        if has_spray {
            pass.set_pipeline(&self.gather);
            pass.set_bind_group(0, &self.gather_group, &[0]);
            pass.dispatch_workgroups(SPLASHES / 64, 1, 1);
        }
    }

    fn flow(&mut self, pass: &mut wgpu::ComputePass<'_>) {
        for (i, (_, size)) in (1_u32..).zip(&self.plan.strips) {
            pass.set_pipeline(&self.fill);
            pass.set_bind_group(
                0,
                &self.fill_groups[self.state][self.now],
                &[i * APART as u32],
            );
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
        pass.set_bind_group(0, &self.show_groups[self.state][self.now], &[0]);
        pass.dispatch_workgroups(all, all, 1);
        self.now = 1 - self.now;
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
                let above = EYE.local.y;
                self.wash
                    .prepare(gpu, EYE, above, self.time, is_other, self.ships);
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
            let texture = self.wash.states[self.wash.state].texture();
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
            let first = first_of(EYE);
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
        beach.run(calm, 25);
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
        let first = first_of(EYE);
        let mut off = [vec![], vec![]];
        for _ in 0..24 {
            beach.run(surf.height, 1);
            for ([x, z], [depth, _, _, ground]) in beach.cells() {
                let at = [x + first[0], z + first[1]].map(|cell| (cell as f32 + 0.5) * CELL);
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
    }

    #[test]
    fn steps_are_never_too_long() {
        for seconds in [0.0, 1.0 / 240.0, 1.0 / 60.0, 1.0 / 30.0, 0.25] {
            let steps = steps_of(seconds);
            assert!(steps == 0 || seconds / steps as f32 <= LONGEST * 1.001);
            assert_eq!(steps == 0, seconds == 0.0);
        }
    }
}
