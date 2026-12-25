//! How the GPU draws what `grains.rs` has made: leaves, twigs, grass, and whole plants far away.
//!
//! Nothing is put in place in advance. Compute shaders only list the cells that are seen, 16 bytes
//! for each, sorted by the kind of their material. The vertex shader looks up the corners and mixes
//! them, so a forest needs no memory but that for its different plants.

use bytemuck::{Pod, Zeroable};

use super::SCENE_WGSL;
use super::buffers::{Growing, entry};
use super::far::{Behind, SLOTS, TURNS, turn_of};
use super::regolith::{bindings, bound, group};
use crate::{Gpu, SHADE_WGSL, wgsl};

/// Sizes of cells, as in `grains.wgsl`.
const SIZES: u32 = 5;
/// How often cells are looked for in a frame if there is no room for them, each time coarser.
const ATTEMPTS: [usize; TURNS] = [4, 2];

/// The counts as `grains.wgsl` writes them. After them come numbers for each kind and size.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(super) struct Counts {
    spans: u32,
    pub cells: u32,
    pub triangles: u32,
    pub instances: u32,
    pub strain: f32,
    wanted_spans: u32,
    wanted_cells: u32,
    wanted_triangles: u32,
    whole: [u32; 2],
    late: u32,
    pub hidden: u32,
    /// Where the second turn begins.
    first: [u32; 2],
}

impl Counts {
    /// For a scene without anything loose.
    pub const NOTHING: Self = Self {
        spans: 0,
        cells: 0,
        triangles: 0,
        instances: 0,
        strain: 1.0,
        wanted_spans: 0,
        wanted_cells: 0,
        wanted_triangles: 0,
        whole: [0; 2],
        late: 0,
        hidden: 0,
        first: [0; 2],
    };

    pub fn whole(&self) -> u64 {
        u64::from(self.whole[0]) | u64::from(self.whole[1]) << 32
    }

    /// What was needed, as a part of the most there can be.
    pub fn load(&self) -> f32 {
        let parts = [
            (self.wanted_spans.max(self.spans), Room::MOST.spans),
            (self.wanted_cells.max(self.cells), Room::MOST.cells),
            (self.wanted_triangles.max(self.triangles), TRIANGLES),
        ];
        let part = |(is, most)| is as f32 / most as f32;
        parts.map(part).into_iter().fold(0.0, f32::max)
    }
}

/// So many loose triangles are drawn at most. More would take too long on any GPU of today.
const TRIANGLES: u32 = 6_000_000;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Settings {
    allowance: f32,
    span_room: u32,
    cell_room: u32,
    triangle_room: u32,
    shows: u32,
    kinds: u32,
    least: f32,
    padding: u32,
    behind: Behind,
}

/// How many of each there is room for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Room {
    spans: u32,
    cells: u32,
}

impl Room {
    const FIRST: Self = Self {
        spans: 1 << 15,
        cells: 1 << 16,
    };
    pub const MOST: Self = Self {
        spans: 1 << 20,
        cells: 1 << 20,
    };

    fn fit(self, counts: &Counts) -> Self {
        let grow = |now: u32, need: u32, most: u32| {
            if need > now / 8 * 7 {
                (need.min(most) / 2 * 3)
                    .next_power_of_two()
                    .clamp(now, most)
            } else {
                now
            }
        };
        let most = Self::MOST;
        Self {
            spans: grow(
                self.spans,
                counts.wanted_spans.max(counts.spans),
                most.spans,
            ),
            cells: grow(
                self.cells,
                counts.wanted_cells.max(counts.cells),
                most.cells,
            ),
        }
    }
}

struct Pipelines {
    find: wgpu::ComputePipeline,
    /// How the second turn begins.
    turn: wgpu::ComputePipeline,
    find_rest: wgpu::ComputePipeline,
    next_spans: wgpu::ComputePipeline,
    open: wgpu::ComputePipeline,
    again: wgpu::ComputePipeline,
    next_again: wgpu::ComputePipeline,
    add_sizes: wgpu::ComputePipeline,
    sort_cells: wgpu::ComputePipeline,
}

/// Buffers that are there once a scene has loose things.
struct Work {
    sorted: wgpu::Buffer,
    /// For each turn, as are the groups with the materials. Those with the scene are for each slot.
    draws: [wgpu::Buffer; TURNS],
    scene: [wgpu::BindGroup; SLOTS],
    more: [wgpu::BindGroup; TURNS],
    dispatch: wgpu::BindGroup,
    bytes: u64,
}

/// What the GPU works with for the rungs in the pool of `stream.rs`.
pub(super) struct Loose {
    settings: [wgpu::Buffer; SLOTS],
    counts: Growing,
    no_counts: Growing,
    dispatch: wgpu::Buffer,
    layouts: [wgpu::BindGroupLayout; 3],
    pipelines: Pipelines,
    work: Option<Work>,
    kinds: u32,
    tracks: u32,
    is_used: bool,
    room: Room,
}

impl Loose {
    pub fn new(gpu: &Gpu) -> Self {
        use wgpu::BufferUsages as Usage;
        let storage = Usage::STORAGE | Usage::COPY_DST;
        let bound = |list: &[wgpu::BindingType]| bound(gpu, "grains", list);
        let [uniform, read, write, far] = bindings();
        let layouts = [
            bound(&[
                uniform, read, read, read, read, uniform, write, write, write, far, write,
            ]),
            bound(&[read, write, write]),
            bound(&[write]),
        ];
        let module = gpu.shader(
            "grains",
            &[
                SCENE_WGSL,
                SHADE_WGSL,
                wgsl!("behind.wgsl"),
                wgsl!("plant.wgsl"),
                wgsl!("grains.wgsl"),
            ],
        );
        let pipeline = |name: &str, used: [bool; 3]| {
            let last = used.iter().rposition(|u| *u).map_or(0, |i| i + 1);
            let groups = [0, 1, 2].map(|i| used[i].then_some(&layouts[i]));
            let layout = gpu
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some(name),
                    bind_group_layouts: &groups[..last],
                    immediate_size: 0,
                });
            gpu.device
                .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(name),
                    layout: Some(&layout),
                    module: &module,
                    entry_point: Some(name),
                    compilation_options: Default::default(),
                    cache: None,
                })
        };
        let buffer = |label, size, usage| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let pipelines = Pipelines {
            find: pipeline("find", [true, false, false]),
            turn: pipeline("turn", [true, false, true]),
            find_rest: pipeline("find_rest", [true, false, false]),
            next_spans: pipeline("next_spans", [true, false, true]),
            open: pipeline("open", [true, true, false]),
            again: pipeline("again", [true, false, true]),
            next_again: pipeline("next_again", [true, false, true]),
            add_sizes: pipeline("add_sizes", [true, true, true]),
            sort_cells: pipeline("sort_cells", [true, true, false]),
        };
        let loose = Self {
            settings: [(); SLOTS].map(|()| {
                let usage = Usage::UNIFORM | Usage::COPY_DST;
                buffer("grains settings", size_of::<Settings>() as u64, usage)
            }),
            counts: Growing::new(gpu, "grains counts", storage | Usage::COPY_SRC),
            no_counts: Growing::new(gpu, "grains empty counts", storage | Usage::COPY_SRC),
            dispatch: buffer("grains dispatch", 12, storage | Usage::INDIRECT),
            layouts,
            pipelines,
            work: None,
            kinds: 0,
            tracks: 0,
            is_used: false,
            room: Room::FIRST,
        };
        // Those who ask for the strain do so also when nothing is loose.
        let counts = &loose.counts.buffer;
        let first = Counts {
            strain: 1.0,
            ..Counts::default()
        };
        gpu.queue
            .write_buffer(counts, 0, bytemuck::bytes_of(&first));
        loose
    }

    /// Where in the counts it is told what was asked for of each track.
    pub fn asks(&self) -> u64 {
        size_of::<Counts>() as u64 + u64::from(self.kinds * SIZES) * 4
    }

    /// The counts, which begin with [`Counts`].
    pub fn counts(&self) -> &wgpu::Buffer {
        &self.counts.buffer
    }

    pub fn is_used(&self) -> bool {
        self.is_used
    }

    pub fn room(&self) -> Room {
        self.room
    }

    /// Bytes on the GPU for what changes in each frame.
    pub fn bytes(&self) -> u64 {
        self.work.as_ref().map_or(0, |work| work.bytes)
    }

    /// Makes more room if an earlier frame was short of it. Returns whether it did.
    pub fn adapt(&mut self, counts: &Counts) -> bool {
        let room = self.room.fit(counts);
        let is_other = room != self.room;
        if is_other {
            self.room = room;
            self.work = None;
        }
        is_other
    }

    /// Gets ready for the next frame, as [`Regolith::update`](super::regolith::Regolith::update).
    /// Returns whether there is another buffer with counts.
    pub fn update(
        &mut self,
        gpu: &Gpu,
        views: &[wgpu::Buffer; SLOTS],
        [instances, meshes, sectors, materials, pool]: [&wgpu::Buffer; 5],
        far: &wgpu::TextureView,
        is_new: bool,
        (kinds, tracks, is_used): (u32, u32, bool),
    ) -> bool {
        self.is_used = is_used;
        if !is_used {
            return false;
        }
        let mut new_counts = false;
        if (kinds, tracks) != (self.kinds, self.tracks) {
            (self.kinds, self.tracks) = (kinds, tracks);
            self.work = None;
            let mut empty =
                vec![0_u32; size_of::<Counts>() / 4 + (kinds * SIZES + tracks) as usize];
            let first = Counts {
                strain: 1.0,
                ..Counts::default()
            };
            empty[..size_of::<Counts>() / 4]
                .copy_from_slice(bytemuck::cast_slice(std::slice::from_ref(&first)));
            let mut sent = 0;
            self.no_counts
                .fill(gpu, "grains empty counts", &empty, &mut sent);
            new_counts = self.counts.fill(gpu, "grains counts", &empty, &mut sent);
        }
        if self.work.is_some() && !is_new {
            return new_counts;
        }
        use wgpu::BufferUsages as Usage;
        let make = |label, count: u32, usage| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: u64::from(count) * 16,
                usage: Usage::STORAGE | usage,
                mapped_at_creation: false,
            })
        };
        let spans = make("grains spans", self.room.spans, Usage::empty());
        let found = make("grains found", self.room.cells, Usage::empty());
        let sorted = make("grains sorted", self.room.cells, Usage::VERTEX);
        let late = make("grains late", self.room.spans, Usage::empty());
        let draws = [(); TURNS].map(|()| make("grains draws", kinds * SIZES, Usage::INDIRECT));
        let group = |layout: usize, buffers: &[&wgpu::Buffer]| {
            let entries: Vec<_> = (0..)
                .zip(buffers)
                .map(|(i, buffer)| entry(i, buffer.as_entire_binding()))
                .collect();
            group(gpu, "grains", &self.layouts[layout], &entries)
        };
        let scene = std::array::from_fn(|slot| {
            let (view, settings) = (&views[slot], &self.settings[slot]);
            let counts = &self.counts.buffer;
            let buffers = [
                view, instances, meshes, sectors, pool, settings, counts, &spans, &found,
            ];
            let buffers = (0..).zip(buffers);
            let mut entries: Vec<_> = buffers
                .map(|(i, buffer)| entry(i, buffer.as_entire_binding()))
                .collect();
            entries.push(entry(9, wgpu::BindingResource::TextureView(far)));
            entries.push(entry(10, late.as_entire_binding()));
            self::group(gpu, "grains", &self.layouts[0], &entries)
        });
        self.work = Some(Work {
            bytes: spans.size() + found.size() + sorted.size() + late.size(),
            scene,
            more: draws
                .each_ref()
                .map(|draws| group(1, &[materials, &sorted, draws])),
            dispatch: group(2, &[&self.dispatch]),
            sorted,
            draws,
        });
        new_counts
    }

    /// Clears the counts of the last frame in the first turn. Before the pass of
    /// [`find`](Self::find).
    pub fn begin(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        ([allowance, least], shows, behind): ([f32; 2], u32, Behind),
        slot: usize,
    ) {
        let settings = Settings {
            allowance,
            span_room: self.room.spans,
            cell_room: self.room.cells,
            // A shadow gets coarser earlier than the picture.
            triangle_room: if slot < TURNS {
                TRIANGLES
            } else {
                TRIANGLES / 2
            },
            shows,
            kinds: self.kinds,
            least,
            padding: 0,
            behind,
        };
        gpu.queue
            .write_buffer(&self.settings[slot], 0, bytemuck::bytes_of(&settings));
        if turn_of(slot) > 0 {
            return;
        }
        let size = self.asks() + u64::from(self.tracks) * 4;
        encoder.copy_buffer_to_buffer(
            &self.no_counts.buffer,
            0,
            &self.counts.buffer,
            0,
            Some(size),
        );
    }

    /// Records how the cells to draw are found and sorted.
    pub fn find(&self, pass: &mut wgpu::ComputePass<'_>, instances: u32, slot: usize) {
        let Some(work) = &self.work else { return };
        let turn = turn_of(slot);
        let all = &self.pipelines;
        pass.set_bind_group(0, &work.scene[slot], &[]);
        pass.set_bind_group(1, &work.more[turn], &[]);
        // The pipelines that are started with these numbers do not have the group with them.
        let one = |pass: &mut wgpu::ComputePass<'_>, pipeline| {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(2, &work.dispatch, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        };
        let find = if turn == 0 { &all.find } else { &all.find_rest };
        for attempt in 0..ATTEMPTS[turn] {
            if attempt > 0 {
                // Does nothing more if there was room.
                one(pass, &all.again);
            } else if turn > 0 {
                one(pass, &all.turn);
            }
            pass.set_pipeline(find);
            if attempt == 0 && turn == 0 {
                pass.dispatch_workgroups(instances.div_ceil(64), 1, 1);
            } else {
                pass.dispatch_workgroups_indirect(&self.dispatch, 0);
            }
            one(
                pass,
                if attempt == 0 {
                    &all.next_spans
                } else {
                    &all.next_again
                },
            );
            pass.set_pipeline(&all.open);
            pass.dispatch_workgroups_indirect(&self.dispatch, 0);
        }
        one(pass, &all.add_sizes);
        pass.set_pipeline(&all.sort_cells);
        pass.dispatch_workgroups_indirect(&self.dispatch, 0);
    }

    /// Records the draws of all kinds that get a pipeline. The groups of the scene are bound.
    pub fn draw<'a>(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        (used, turn): (&[bool], usize),
        pipeline: impl Fn(usize) -> Option<&'a wgpu::RenderPipeline>,
    ) {
        let Some(work) = &self.work else { return };
        pass.set_vertex_buffer(0, work.sorted.slice(..));
        for (kind, _) in used.iter().enumerate().filter(|(_, used)| **used) {
            let Some(pipeline) = pipeline(kind) else {
                continue;
            };
            pass.set_pipeline(pipeline);
            for size in 0..SIZES as usize {
                let draw = (kind * SIZES as usize + size) as u64 * 16;
                pass.draw_indirect(&work.draws[turn], draw);
            }
        }
    }

    /// A cell for each instance, for the pipelines that draw them.
    pub const VERTEX_BUFFER: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: 16,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![0 => Uint32x4],
    };
}
