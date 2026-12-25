//! Regolith meshes: the cells of all of them, and how the GPU draws them.
//!
//! In each frame compute shaders go down the trees of cells of all visible instances, put the
//! corners of the chosen cells in place and list the triangles that cover a pixel. One draw
//! shows them all.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use ae_core::log;
use ae_ecs::prelude::*;
use ae_world::glam::Vec3;
use bytemuck::{Pod, Zeroable};

use super::buffers::{Growing, entry};
use super::cells::CellRecord;
use super::far::{Behind, Far, SLOTS, TURNS, turn_of};
use super::loose::{self, Loose};
use super::pack::Packed;
use super::stream::{self, Streams};
use super::{MeshRecord, SCENE_WGSL};
use crate::{Gpu, SHADE_WGSL, View, wgsl};

/// The name of the pass that chooses the cells of Regolith meshes and puts their corners in
/// place.
pub const REGOLITH_PASS: &str = "regolith";

/// How many pixels a surface may be off.
const PIXELS: f32 = 0.5;

/// What the picture shows. Everything but [`Light`](Self::Light) is for finding out how Regolith
/// meshes are drawn; others are grey then.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Shows {
    /// How the scene looks.
    #[default]
    Light,
    /// Each triangle in a colour of its own.
    Triangles,
    /// Each cell in a colour of its own.
    Cells,
    /// How coarse each cell is: red has all triangles, blue has few.
    Detail,
    /// Orange where corners are on their way to another one.
    Moving,
}

/// What was drawn of Regolith meshes in one of the last frames.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct RegolithStats {
    /// Instances in the view.
    pub instances: u32,
    /// The triangles that these have in their files.
    pub whole: u64,
    /// Cells that were looked at.
    pub tested: u32,
    /// Cells that were drawn.
    pub cells: u32,
    /// The triangles in these cells.
    pub listed: u32,
    /// Triangles that were left for the graphics card, after those without a pixel were taken
    /// out.
    pub triangles: u32,
    /// How many of them are grains: leaves, twigs and whole plants far away.
    pub grains: u32,
    /// Corners that were put in place.
    pub corners: u32,
    /// Cells, and whole things, that were left out because something is in front of them.
    pub hidden: u32,
    /// How many pixels a surface may be off. It is more than usual if too much is in the view.
    pub pixels: f32,
    /// Bytes on the GPU that hold the meshes, with [`Scene::set_regolith_budget`] as the limit.
    ///
    /// [`Scene::set_regolith_budget`]: super::Scene::set_regolith_budget
    pub mesh_bytes: u64,
    /// Bytes that still have to be loaded for what is seen.
    pub missing: u64,
    /// How much coarser meshes are than they should be, as there is no room for more. 1 is
    /// as they should be.
    pub coarser: f32,
    /// Bytes on the GPU for what changes in each frame.
    pub frame_bytes: u64,
    /// Whether nothing is adapted any more. Until then the next picture of the same view can be
    /// finer. Who only draws when something has changed should go on until this is so.
    pub is_settled: bool,
}

/// The part of a mesh in the lists of all.
#[derive(Clone, Debug)]
struct Part {
    /// Which of the [`Packed`] it is.
    packed: usize,
    materials: Range<usize>,
}

/// The Regolith meshes of a scene.
#[derive(Debug)]
pub(super) struct RegolithMeshes {
    packed: Vec<Arc<Packed>>,
    /// Where the GPU has the head of each and 1.
    heads: Vec<u32>,
    materials: Vec<u32>,
    of: HashMap<u32, Part>,
    pub budget: u64,
    /// Whether what is hidden is left out.
    pub hides: bool,
}

impl Default for RegolithMeshes {
    fn default() -> Self {
        Self {
            packed: Vec::new(),
            heads: Vec::new(),
            materials: Vec::new(),
            of: HashMap::new(),
            budget: stream::BUDGET,
            hides: true,
        }
    }
}

impl RegolithMeshes {
    pub fn add(&mut self, mesh: u32, packed: Arc<Packed>, materials: Range<usize>) {
        let part = Part {
            packed: self.packed.len(),
            materials,
        };
        self.packed.push(packed);
        self.of.insert(mesh, part);
    }

    /// Tells all meshes where the GPU has them.
    pub fn place(&self, meshes: &mut [MeshRecord]) {
        for (mesh, part) in &self.of {
            let mesh = &mut meshes[*mesh as usize];
            let head = self.heads.get(part.packed).copied().unwrap_or(0);
            for place in [&mut mesh.cells, &mut mesh.grains] {
                if *place > 0 {
                    *place = head;
                }
            }
        }
    }

    /// Keeps the materials of the parts of a mesh. Returns where they begin.
    pub fn add_materials(&mut self, materials: impl Iterator<Item = u32>) -> Range<usize> {
        let first = self.materials.len();
        self.materials.extend(materials);
        first..self.materials.len()
    }

    /// The materials of all meshes.
    pub fn materials(&self) -> &[u32] {
        &self.materials
    }

    /// Those of one mesh.
    pub fn materials_of(&self, mesh: u32) -> &[u32] {
        let part = self.of.get(&mesh);
        part.map_or(&[], |part| &self.materials[part.materials.clone()])
    }

    /// Those of each mesh.
    pub fn used(&self) -> impl Iterator<Item = (u32, &[u32])> {
        let all = self.of.iter();
        all.map(|(mesh, part)| (*mesh, &self.materials[part.materials.clone()]))
    }

    /// Lets a mesh have the same cells as another one, and materials of its own for its parts.
    /// Returns where these begin.
    pub fn share(&mut self, mesh: u32, other: u32, material: impl Fn(usize) -> u32) -> u32 {
        let Some(mut part) = self.of.get(&other).cloned() else {
            return 0;
        };
        part.materials = self.add_materials((0..part.materials.len()).map(material));
        let first = part.materials.start as u32;
        self.of.insert(mesh, part);
        first
    }

    /// The triangles of the finest cells whose balls this is true for, or none for a mesh of
    /// another kind.
    fn finest(&self, mesh: u32, is_near: impl Fn(Vec3, f32) -> bool) -> Option<Vec<[Vec3; 3]>> {
        let part = self.of.get(&mesh)?;
        Some(self.packed[part.packed].finest(is_near))
    }

    /// The triangles that a ray may meet, or none for a mesh of another kind.
    pub fn triangles(&self, mesh: u32, start: Vec3, ray: Vec3) -> Option<Vec<[Vec3; 3]>> {
        let way = ray.normalize_or_zero();
        self.finest(mesh, |middle, radius| {
            let middle = middle - start;
            let beside = middle.length_squared() - middle.dot(way).powi(2);
            beside <= radius.powi(2) * 1.001
        })
    }

    /// The triangles of the finest cells that reach into a sphere, or none for a mesh of another
    /// kind.
    pub fn triangles_near(&self, mesh: u32, middle: Vec3, radius: f32) -> Option<Vec<[Vec3; 3]>> {
        self.finest(mesh, |at, size| {
            at.distance(middle) <= (size + radius) * 1.001
        })
    }
}

/// The counts as `regolith.wgsl` writes them.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Counts {
    open: [u32; 2],
    round: u32,
    cells: u32,
    corners: u32,
    indices: u32,
    instances: u32,
    tested: u32,
    listed: u32,
    /// The lower and the higher half.
    whole: [u32; 2],
    strain: f32,
    is_short: u32,
    wanted_cells: u32,
    wanted_corners: u32,
    wanted_listed: u32,
    wanted_open: u32,
    late: u32,
    hidden: u32,
    /// Where the second turn begins.
    first: [u32; 4],
}

const COUNTS: u64 = size_of::<Counts>() as u64;

/// How often the GPU chooses cells in a frame if there is no room for them, each time coarser.
/// In the second turn there is only little to do.
const ATTEMPTS: [usize; TURNS] = [4, 2];

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Settings {
    allowance: f32,
    least: f32,
    size: [f32; 2],
    shows: u32,
    open_room: u32,
    cell_room: u32,
    corner_room: u32,
    index_room: u32,
    /// Bits: 1 if kinds are to be sorted, 2 if some materials are special.
    how: u32,
    more_padding: [u32; 2],
    behind: Behind,
}

/// How many of each there is room for.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Room {
    open: u32,
    cells: u32,
    corners: u32,
    indices: u32,
}

impl Room {
    const FIRST: Self = Self {
        open: 1 << 16,
        cells: 1 << 16,
        corners: 1 << 20,
        indices: 1 << 22,
    };
    /// Beyond this, surfaces may be off by more.
    const MOST: Self = Self {
        open: 1 << 20,
        cells: 1 << 18,
        corners: 1 << 22,
        indices: 1 << 24,
    };

    /// What was needed, as a part of the most there can be.
    fn load(counts: &Counts) -> f32 {
        let most = Self::MOST;
        let parts = [
            (counts.wanted_cells, most.cells),
            (counts.wanted_corners, most.corners),
            (counts.wanted_listed.saturating_mul(3), most.indices),
        ];
        let part = |(is, most)| is as f32 / most as f32;
        parts.map(part).into_iter().fold(0.0, f32::max)
    }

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
            open: grow(self.open, counts.wanted_open, most.open),
            cells: grow(self.cells, counts.wanted_cells, most.cells),
            corners: grow(self.corners, counts.wanted_corners, most.corners),
            indices: grow(
                self.indices,
                counts.wanted_listed.saturating_mul(3),
                most.indices,
            ),
        }
    }
}

/// How much of the room is used before surfaces are off by more than usual.
const FULL: f32 = 0.85;
/// The counts of a frame are here after so many others at the latest.
const LATE: u32 = 5;

const FREE: u8 = 0;
const WRITTEN: u8 = 1;
const WAITS: u8 = 2;
const READY: u8 = 3;

/// A copy of the counts for the CPU, which gets it some frames later without waiting.
struct Reader {
    buffer: wgpu::Buffer,
    /// How much surfaces were off, and what there was room for.
    strain: f32,
    room: Room,
    loose: loose::Room,
    /// The tracks in it, and whether what is loose has some too.
    tracks: (u32, bool),
    state: Arc<AtomicU8>,
}

struct Pipelines {
    begin: wgpu::ComputePipeline,
    /// How the second turn begins.
    turn: wgpu::ComputePipeline,
    begin_rest: wgpu::ComputePipeline,
    next: wgpu::ComputePipeline,
    again: wgpu::ComputePipeline,
    choose: wgpu::ComputePipeline,
    begin_placing: wgpu::ComputePipeline,
    put: wgpu::ComputePipeline,
    finish: wgpu::ComputePipeline,
    /// The four steps of `sort.wgsl`.
    sort: [wgpu::ComputePipeline; 4],
}

/// Buffers that are there once a scene has Regolith meshes.
struct Work {
    open: wgpu::Buffer,
    late: wgpu::Buffer,
    chosen: wgpu::Buffer,
    placed: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// With the view, the instances and the cells.
    scene: [wgpu::BindGroup; SLOTS],
    /// With the corners, and for the next compute shader.
    groups: [wgpu::BindGroup; 2],
    /// For the draw of each turn.
    draw: [wgpu::BindGroup; TURNS],
    /// Only there if there are several kinds of materials.
    sorted: Option<Sorted>,
}

/// The triangles once more, sorted by the kind of their material.
struct Sorted {
    indices: wgpu::Buffer,
    /// One for each kind, for each turn.
    draws: [wgpu::Buffer; TURNS],
    next: wgpu::Buffer,
    /// The number of kinds.
    kinds: u32,
    groups: [wgpu::BindGroup; TURNS],
}

/// The GPU's copy of the Regolith meshes, and what it works with.
pub(super) struct Regolith {
    /// Whether some materials are seen from both sides or move corners.
    pub is_special: bool,
    loose: Loose,
    far: Far,
    hides: bool,
    has_leaves: bool,
    /// The one that everything is bound to.
    pool: Option<wgpu::Buffer>,
    streams: Streams,
    /// The trees of cells of all meshes, which are small and always there.
    tree: Vec<CellRecord>,
    depth: u32,
    cells: Growing,
    materials: Growing,
    settings: [wgpu::Buffer; SLOTS],
    /// After them come what was asked for of each track of `stream.rs`.
    counts: wgpu::Buffer,
    /// What the counts are at the beginning of a frame.
    no_counts: wgpu::Buffer,
    tracks: u32,
    dispatch: wgpu::Buffer,
    draw: [wgpu::Buffer; TURNS],
    layouts: [wgpu::BindGroupLayout; 4],
    pipelines: Pipelines,
    work: Option<Work>,
    /// How many kinds of materials there are, and whether Regolith meshes have more than
    /// one of them.
    kinds: (u32, bool),
    room: Room,
    rounds: u32,
    readers: Vec<Reader>,
    /// The one that this frame writes to.
    reader: Option<usize>,
    /// How much more than usual surfaces may be off.
    strain: f32,
    /// Whether shapes change although nothing in the scene does.
    is_changing: bool,
    /// Frames since something was adapted last.
    calm: u32,
    stats: RegolithStats,
}

impl Regolith {
    pub fn new(gpu: &Gpu) -> Self {
        use wgpu::BufferUsages as Usage;
        let storage = Usage::STORAGE | Usage::COPY_DST;
        let buffer = |label, size, usage| buffer(gpu, label, size, usage);
        let bound = |list: &[wgpu::BindingType]| bound(gpu, REGOLITH_PASS, list);
        let [uniform, read, write, far] = bindings();
        let layouts = [
            bound(&[
                uniform, read, read, read, read, uniform, write, write, write, read, read, far,
                write,
            ]),
            bound(&[read, write, write]),
            bound(&[write]),
            bound(&[read, read, write, write, write]),
        ];
        let module = gpu.shader(
            REGOLITH_PASS,
            &[
                SCENE_WGSL,
                SHADE_WGSL,
                wgsl!("hidden.wgsl"),
                wgsl!("plant.wgsl"),
                wgsl!("colors.wgsl"),
                wgsl!("regolith.wgsl"),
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
        let sorting = gpu.shader("sort", &[wgsl!("sort.wgsl")]);
        let sort_layouts = [2, 1].map(|used| {
            let groups = [Some(&layouts[3]), Some(&layouts[2])];
            gpu.device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("sort"),
                    bind_group_layouts: &groups[..used],
                    immediate_size: 0,
                })
        });
        let sort = [
            ("begin_sorting", 0),
            ("count_kinds", 1),
            ("add_up", 1),
            ("spread", 1),
        ];
        // Only the first writes how many groups the others have, which cannot hold that then.
        let sort = sort.map(|(name, layout)| {
            gpu.device
                .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(name),
                    layout: Some(&sort_layouts[layout]),
                    module: &sorting,
                    entry_point: Some(name),
                    compilation_options: Default::default(),
                    cache: None,
                })
        });
        let pipelines = Pipelines {
            sort,
            begin: pipeline("begin", [true, false, false]),
            turn: pipeline("turn", [true, false, true]),
            begin_rest: pipeline("begin_rest", [true, false, false]),
            next: pipeline("next", [true, false, true]),
            again: pipeline("again", [true, false, true]),
            choose: pipeline("choose", [true, false, false]),
            begin_placing: pipeline("begin_placing", [true, false, true]),
            put: pipeline("put", [true, true, false]),
            finish: pipeline("finish", [true, false, true]),
        };
        let [counts, no_counts] = counts_of(gpu, 0);
        Self {
            is_special: false,
            loose: Loose::new(gpu),
            far: Far::new(gpu),
            hides: true,
            has_leaves: false,
            pool: None,
            streams: Streams::new(gpu),
            tree: Vec::new(),
            depth: 0,
            cells: Growing::new(gpu, "regolith cells", storage | Usage::COPY_SRC),
            materials: Growing::new(gpu, "regolith materials", storage),
            settings: [(); SLOTS].map(|()| {
                let usage = Usage::UNIFORM | Usage::COPY_DST;
                buffer("regolith settings", size_of::<Settings>() as u64, usage)
            }),
            counts,
            no_counts,
            tracks: 0,
            dispatch: buffer("regolith dispatch", 12, storage | Usage::INDIRECT),
            draw: [(); TURNS].map(|()| buffer("regolith draw", 20, storage | Usage::INDIRECT)),
            layouts,
            pipelines,
            work: None,
            kinds: (1, false),
            room: Room::FIRST,
            rounds: 0,
            readers: Vec::new(),
            reader: None,
            strain: 1.0,
            is_changing: false,
            calm: 0,
            stats: RegolithStats::default(),
        }
    }

    /// Sends the coarsest stages of new meshes. The vertex shader may need another
    /// [`pool`](Self::pool) after it.
    pub fn fill(&mut self, gpu: &Gpu, meshes: &mut RegolithMeshes, sent: &mut u64) {
        self.streams.set_budget(meshes.budget);
        for packed in &meshes.packed[meshes.heads.len().min(meshes.packed.len())..] {
            let first = self.tree.len() as u32;
            self.tree.extend(&packed.cells);
            for cell in &mut self.tree[first as usize..] {
                cell.children += first;
            }
            let root = if packed.cells.is_empty() {
                0
            } else {
                self.tree.len() as u32
            };
            let head = self.streams.add(gpu, Arc::clone(packed), root);
            meshes.heads.push(head);
            self.depth = self.depth.max(packed.depth);
            self.has_leaves |= packed.has_leaves();
        }
        if self.cells.extend(gpu, "regolith cells", &self.tree, sent) {
            self.work = None;
        }
        // Three steps down the tree in each. One is there also if everything is loose.
        self.rounds = if meshes.packed.is_empty() {
            0
        } else {
            self.depth.div_ceil(3).max(1)
        };
        *sent += self.streams.take_sent();
    }

    /// The memory that has the data of all meshes. It may be another one in each frame.
    pub fn pool(&self) -> &wgpu::Buffer {
        self.streams.pool()
    }

    /// Sends the materials of the parts of all meshes, with their kinds in the highest 8 bits.
    pub fn fill_materials(&mut self, gpu: &Gpu, materials: &[u32], sent: &mut u64) {
        if self
            .materials
            .fill(gpu, "regolith materials", materials, sent)
        {
            self.work = None;
        }
    }

    /// Gets ready for the next frame. `views` has the buffer of the view for each
    /// slot, `scene` those of the instances, the meshes and the sectors, and `is_new` says that these are others now. `kinds`
    /// tells how many kinds of materials there are, and whether Regolith meshes have more than
    /// one of them.
    pub fn update(
        &mut self,
        gpu: &Gpu,
        views: &[wgpu::Buffer; SLOTS],
        scene: [&wgpu::Buffer; 3],
        is_new: bool,
        kinds: (u32, bool),
        How {
            budget,
            waits,
            hides,
            size,
        }: How,
    ) {
        if self.rounds == 0 {
            return;
        }
        let strain = self.strain;
        let asks = self.read(gpu);
        self.streams.set_budget(budget);
        let streamed = self.streams.update(gpu, asks.as_deref(), waits);
        self.stats.missing = streamed.missing;
        self.stats.coarser = streamed.coarser;
        self.stats.mesh_bytes = self.streams.used() + size_of_val(&*self.tree) as u64;
        self.is_changing = streamed.is_busy || (self.strain / strain - 1.0).abs() > 0.001;
        if streamed.is_busy {
            self.stats.is_settled = false;
            self.calm = 0;
        }
        let tracks = self.streams.track_count();
        if tracks != self.tracks {
            self.tracks = tracks;
            [self.counts, self.no_counts] = counts_of(gpu, tracks);
            self.work = None;
        }
        let pool = self.streams.pool().clone();
        self.hides = hides;
        let is_new = self.far.fit(gpu, size) || is_new || self.pool.as_ref() != Some(&pool);
        let [instances, meshes, sectors] = scene;
        let materials = &self.materials.buffer;
        let with_materials = [instances, meshes, sectors, materials, &pool];
        let is_new = is_new
            | self.loose.update(
                gpu,
                views,
                with_materials,
                self.far.texture(),
                is_new || self.work.is_none(),
                (kinds.0, tracks, self.has_leaves),
            );
        self.pool = Some(pool);
        let is_other = std::mem::replace(&mut self.kinds, kinds) != kinds;
        if self.work.is_none() || is_new || is_other {
            self.make(gpu, views, scene);
        }
        self.calm = self.calm.saturating_add(1);
        let free = |r: &Reader| r.state.load(Ordering::Acquire) == FREE;
        self.reader = self.readers.iter().position(free);
        if self.reader.is_none() && self.readers.len() < 4 {
            let size = 256;
            let usage = wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ;
            self.reader = Some(self.readers.len());
            self.readers.push(Reader {
                buffer: buffer(gpu, "regolith counts for the CPU", size, usage),
                strain: 1.0,
                room: self.room,
                loose: self.loose.room(),
                tracks: (0, false),
                state: Arc::default(),
            });
        }
        if let Some(i) = self.reader {
            let reader = &mut self.readers[i];
            (reader.strain, reader.room) = (self.strain, self.room);
            reader.loose = self.loose.room();
            reader.tracks = (tracks, self.loose.is_used());
            let size = COUNTS + size_of::<loose::Counts>() as u64 + u64::from(tracks) * 8;
            if reader.buffer.size() < size {
                let usage = reader.buffer.usage();
                reader.buffer = buffer(gpu, "regolith counts for the CPU", size, usage);
            }
        }
    }

    /// Takes the counts of earlier frames that have arrived, and makes room if it was short.
    /// Returns what was asked for of each track.
    fn read(&mut self, gpu: &Gpu) -> Option<Vec<u32>> {
        if let Some(reader) = self.reader.take().map(|i| &self.readers[i])
            && reader.state.load(Ordering::Acquire) == WRITTEN
        {
            reader.state.store(WAITS, Ordering::Release);
            let state = Arc::clone(&reader.state);
            let slice = reader.buffer.slice(..);
            slice.map_async(wgpu::MapMode::Read, move |result| {
                let next = if result.is_ok() { READY } else { FREE };
                state.store(next, Ordering::Release);
            });
        }
        _ = gpu.device.poll(wgpu::PollType::Poll);
        let mut last = None;
        let mut asked = None;
        for reader in &self.readers {
            if reader.state.load(Ordering::Acquire) == READY {
                if let Ok(bytes) = reader.buffer.slice(..).get_mapped_range() {
                    let (tracks, has_leaves) = reader.tracks;
                    let (counts, rest) = bytes.split_at(COUNTS as usize);
                    let (grains, rest) = rest.split_at(size_of::<loose::Counts>());
                    let counts = bytemuck::pod_read_unaligned::<Counts>(counts);
                    let grains = if has_leaves {
                        bytemuck::pod_read_unaligned::<loose::Counts>(grains)
                    } else {
                        loose::Counts::NOTHING
                    };
                    let words = rest
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|w| u32::from_ne_bytes(*w));
                    let words: Vec<u32> = words.take(tracks as usize * 2).collect();
                    let (cells, leaves) = words.split_at(tracks as usize);
                    let both = cells.iter().zip(leaves);
                    let asks = both.map(|(a, b)| if has_leaves { *a.max(b) } else { *a });
                    asked = Some(asks.collect());
                    let had = (reader.room, reader.loose);
                    last = Some((counts, grains, reader.strain, had));
                }
                reader.buffer.unmap();
                reader.state.store(FREE, Ordering::Release);
            }
        }
        let Some((counts, grains, strain, had)) = last else {
            return asked;
        };
        let before = self.stats;
        self.stats = RegolithStats {
            instances: counts.instances + grains.instances,
            whole: (u64::from(counts.whole[0]) | u64::from(counts.whole[1]) << 32) + grains.whole(),
            tested: counts.tested,
            cells: counts.cells + grains.cells,
            listed: counts.listed + grains.triangles,
            triangles: counts.indices / 3 + grains.triangles,
            grains: grains.triangles,
            corners: counts.corners,
            hidden: counts.hidden + grains.hidden,
            pixels: PIXELS * strain * counts.strain.max(grains.strain),
            ..self.stats
        };
        let room = self.room.fit(&counts);
        // What the most room would have been good for, as far as one can tell from that frame.
        let load = Room::load(&counts).max(grains.load());
        let target = (strain * (load / FULL).powf(0.7)).clamp(1.0, 256.0);
        let is_short = counts.strain > 1.0 && had.0 == Room::MOST
            || grains.strain > 1.0 && had.1 == loose::Room::MOST;
        let next = if is_short {
            // It goes on where the GPU had to go.
            self.strain.max(target)
        } else {
            // Slowly, so that nobody sees it.
            target.clamp(self.strain / 1.05, self.strain * 1.05)
        };
        let is_still = |a: f32, b: f32| (a / b - 1.0).abs() < 0.005;
        let has_more = self.loose.adapt(&grains);
        if is_still(next, self.strain) && room == self.room && !has_more && self.stats == before {
            self.stats.is_settled = self.calm >= LATE;
        } else {
            self.stats.is_settled = false;
            self.calm = 0;
            if !is_still(next, self.strain) {
                self.strain = next;
            }
        }
        if room != self.room {
            log::debug!(?room, "more room for regolith meshes");
            self.room = room;
            self.work = None;
        }
        asked
    }

    fn make(
        &mut self,
        gpu: &Gpu,
        views: &[wgpu::Buffer; SLOTS],
        [instances, meshes, sectors]: [&wgpu::Buffer; 3],
    ) {
        use wgpu::BufferUsages as Usage;
        let Room {
            open,
            cells,
            corners,
            indices,
        } = self.room;
        let make = |label, count: u32, size: u64, usage| {
            buffer(gpu, label, u64::from(count) * size, Usage::STORAGE | usage)
        };
        let old = self.work.take();
        let mut old_sorted = None;
        let (open, late, chosen, placed, indices) = match old {
            Some(old) => {
                old_sorted = old.sorted;
                (old.open, old.late, old.chosen, old.placed, old.indices)
            }
            None => (
                make("regolith open cells", open * 2, 8, Usage::empty()),
                make("regolith late cells", open, 8, Usage::empty()),
                make("regolith chosen cells", cells, 8, Usage::empty()),
                make("regolith places", corners, 32, Usage::VERTEX),
                make("regolith indices", indices, 4, Usage::INDEX),
            ),
        };
        self.stats.frame_bytes = [&open, &late, &chosen, &placed, &indices]
            .map(wgpu::Buffer::size)
            .iter()
            .sum();
        let group = |layout: usize, buffers: &[&wgpu::Buffer]| {
            let entries: Vec<_> = (0..)
                .zip(buffers)
                .map(|(i, buffer)| entry(i, buffer.as_entire_binding()))
                .collect();
            group(gpu, REGOLITH_PASS, &self.layouts[layout], &entries)
        };
        let scene = std::array::from_fn(|slot| {
            let settings = &self.settings[slot];
            let buffers = [
                &views[slot],
                instances,
                meshes,
                sectors,
                &self.cells.buffer,
                settings,
                &self.counts,
                &open,
                &chosen,
                self.loose.counts(),
                self.streams.pool(),
            ];
            let buffers = (0..).zip(buffers);
            let mut entries: Vec<_> = buffers
                .map(|(i, buffer)| entry(i, buffer.as_entire_binding()))
                .collect();
            let far = wgpu::BindingResource::TextureView(self.far.texture());
            entries.push(entry(11, far));
            entries.push(entry(12, late.as_entire_binding()));
            self::group(gpu, REGOLITH_PASS, &self.layouts[0], &entries)
        });
        let groups = [
            group(1, &[&self.materials.buffer, &placed, &indices]),
            group(2, &[&self.dispatch]),
        ];
        let draw = self.draw.each_ref().map(|draw| group(2, &[draw]));
        let (kinds, is_mixed) = self.kinds;
        let sorted = is_mixed.then(|| {
            let old = old_sorted.filter(|old| old.kinds == kinds);
            let (again, draws, next) = match old {
                Some(old) => (old.indices, old.draws, old.next),
                None => (
                    make("regolith sorted", self.room.indices, 4, Usage::INDEX),
                    [(); TURNS].map(|()| make("regolith draws", kinds, 20, Usage::INDIRECT)),
                    make("regolith next", kinds, 4, Usage::empty()),
                ),
            };
            let groups = [0, 1].map(|turn| {
                group(
                    3,
                    &[&indices, &self.draw[turn], &draws[turn], &next, &again],
                )
            });
            Sorted {
                indices: again,
                draws,
                next,
                kinds,
                groups,
            }
        });
        if let Some(sorted) = &sorted {
            self.stats.frame_bytes += sorted.indices.size();
        }
        self.stats.frame_bytes += self.loose.bytes();
        self.work = Some(Work {
            open,
            late,
            chosen,
            placed,
            indices,
            scene,
            groups,
            draw,
            sorted,
        });
    }

    /// Records the way from the instances to one draw, for a slot of `far.rs`. Surfaces may be off
    /// by `least` metres everywhere.
    pub fn place(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        timing: Option<wgpu::ComputePassTimestampWrites<'_>>,
        (view, size, shows): (&View, [u32; 2], Shows),
        least: f32,
        (instances, slot): (u32, usize),
    ) {
        let Some(work) = &self.work else { return };
        let turn = turn_of(slot);
        let behind = if self.hides && slot < TURNS {
            self.far.behind(view, size, turn)
        } else {
            Behind::none(turn)
        };
        let settings = Settings {
            allowance: view.uniform.detail * PIXELS * self.strain,
            least,
            size: size.map(|side| side as f32),
            shows: shows as u32,
            open_room: self.room.open,
            cell_room: self.room.cells,
            corner_room: self.room.corners,
            index_room: self.room.indices,
            how: u32::from(work.sorted.is_some() && shows == Shows::Light)
                | u32::from(self.is_special) << 1,
            more_padding: [0; 2],
            behind,
        };
        gpu.queue
            .write_buffer(&self.settings[slot], 0, bytemuck::bytes_of(&settings));
        let has_loose = self.loose.is_used();
        if turn == 0 {
            encoder.copy_buffer_to_buffer(&self.no_counts, 0, &self.counts, 0, None);
        }
        if has_loose {
            let how = ([settings.allowance, least], settings.shows, behind);
            self.loose.begin(gpu, encoder, how, slot);
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some(REGOLITH_PASS),
            timestamp_writes: timing,
        });
        if has_loose {
            // First, as it decides what is drawn as a whole.
            self.loose.find(&mut pass, instances, slot);
        }
        let [corners, dispatch] = &work.groups;
        let all = &self.pipelines;
        pass.set_bind_group(0, &work.scene[slot], &[]);
        let prepare = |pass: &mut wgpu::ComputePass<'_>, pipeline| {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(2, dispatch, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        };
        for attempt in 0..ATTEMPTS[turn] {
            if attempt > 0 {
                // Does nothing more if there was room.
                prepare(&mut pass, &all.again);
            } else if turn > 0 {
                prepare(&mut pass, &all.turn);
            }
            pass.set_pipeline(if turn == 0 {
                &all.begin
            } else {
                &all.begin_rest
            });
            if attempt == 0 && turn == 0 {
                pass.dispatch_workgroups(instances.div_ceil(64), 1, 1);
            } else {
                pass.dispatch_workgroups_indirect(&self.dispatch, 0);
            }
            for _ in 0..self.rounds {
                prepare(&mut pass, &all.next);
                pass.set_pipeline(&all.choose);
                pass.dispatch_workgroups_indirect(&self.dispatch, 0);
            }
        }
        prepare(&mut pass, &all.begin_placing);
        pass.set_pipeline(&all.put);
        pass.set_bind_group(1, corners, &[]);
        pass.dispatch_workgroups_indirect(&self.dispatch, 0);
        pass.set_pipeline(&all.finish);
        pass.set_bind_group(2, &work.draw[turn], &[]);
        pass.dispatch_workgroups(1, 1, 1);
        if let Some(sorted) = work.sorted.as_ref().filter(|_| shows == Shows::Light) {
            let [begin, count, add_up, spread] = &all.sort;
            pass.set_bind_group(0, &sorted.groups[turn], &[]);
            pass.set_bind_group(1, dispatch, &[]);
            pass.set_pipeline(begin);
            pass.dispatch_workgroups(1, 1, 1);
            pass.set_pipeline(count);
            pass.dispatch_workgroups_indirect(&self.dispatch, 0);
            pass.set_pipeline(add_up);
            pass.dispatch_workgroups(1, 1, 1);
            pass.set_pipeline(spread);
            pass.dispatch_workgroups_indirect(&self.dispatch, 0);
        }
        drop(pass);
        if slot + 1 != TURNS {
            return;
        }
        if let Some(reader) = self.reader.map(|i| &self.readers[i]) {
            let to = &reader.buffer;
            encoder.copy_buffer_to_buffer(&self.counts, 0, to, 0, Some(COUNTS));
            let size = size_of::<loose::Counts>() as u64;
            let tracks = u64::from(self.tracks) * 4;
            let asks = COUNTS + size;
            if tracks > 0 {
                encoder.copy_buffer_to_buffer(&self.counts, COUNTS, to, asks, Some(tracks));
            }
            if has_loose {
                let from = self.loose.counts();
                encoder.copy_buffer_to_buffer(from, 0, to, COUNTS, Some(size));
                let first = self.loose.asks();
                encoder.copy_buffer_to_buffer(from, first, to, asks + tracks, Some(tracks));
            }
            reader.state.store(WRITTEN, Ordering::Release);
        }
    }

    /// The depth of what is drawn, which tells what is hidden.
    pub fn far(&self) -> &Far {
        &self.far
    }

    /// Whether shapes change although nothing in the scene does, as detail comes and goes.
    pub fn is_changing(&self) -> bool {
        self.is_changing
    }

    /// Whether there is something to draw.
    pub fn is_used(&self) -> bool {
        self.work.is_some()
    }

    /// Records the draw of all. The groups of the scene are bound already.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, turn: usize) {
        let Some(work) = &self.work else { return };
        pass.set_vertex_buffer(0, work.placed.slice(..));
        pass.set_index_buffer(work.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed_indirect(&self.draw[turn], 0);
    }

    /// The same with a pipeline for each kind of material that is in use.
    pub fn draw_kinds<'a>(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        (used, turn): (&[bool], usize),
        pipeline: impl Fn(usize) -> Option<&'a wgpu::RenderPipeline>,
    ) {
        let Some(work) = &self.work else { return };
        let Some(sorted) = &work.sorted else {
            let kind = used.iter().position(|used| *used).unwrap_or(0);
            if let Some(pipeline) = pipeline(kind) {
                pass.set_pipeline(pipeline);
                self.draw(pass, turn);
            }
            return;
        };
        pass.set_vertex_buffer(0, work.placed.slice(..));
        pass.set_index_buffer(sorted.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (kind, _) in used.iter().enumerate().filter(|(_, used)| **used) {
            let Some(pipeline) = pipeline(kind) else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.draw_indexed_indirect(&sorted.draws[turn], kind as u64 * 20);
        }
    }

    /// What is loose, for the vertex shader and its draws.
    pub fn loose(&self) -> &Loose {
        &self.loose
    }

    pub fn stats(&self) -> RegolithStats {
        self.stats
    }

    /// The corners that are in place, for the pipeline that draws them.
    pub const VERTEX_BUFFER: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: 32,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Snorm16x2, 2 => Float32x2, 3 => Uint32, 4 => Uint32
        ],
    };
}

/// How a frame is made.
#[derive(Clone, Copy, Debug)]
pub(super) struct How {
    pub budget: u64,
    /// Whether to wait until all detail is there.
    pub waits: bool,
    pub hides: bool,
    /// Of the picture, in pixels.
    pub size: [u32; 2],
}

/// Kinds of bindings: numbers for all, lists to read, lists to write, and the depth of `far.rs`.
pub(super) fn bindings() -> [wgpu::BindingType; 4] {
    let buffer = |ty| wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    [
        buffer(wgpu::BufferBindingType::Uniform),
        buffer(wgpu::BufferBindingType::Storage { read_only: true }),
        buffer(wgpu::BufferBindingType::Storage { read_only: false }),
        wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
    ]
}

/// The layout of a group for compute shaders.
pub(super) fn bound(gpu: &Gpu, label: &str, list: &[wgpu::BindingType]) -> wgpu::BindGroupLayout {
    let entries: Vec<_> = (0..)
        .zip(list)
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: *ty,
            count: None,
        })
        .collect();
    gpu.device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &entries,
        })
}

pub(super) fn group(
    gpu: &Gpu,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    entries: &[wgpu::BindGroupEntry<'_>],
) -> wgpu::BindGroup {
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries,
    })
}

/// The counts with what was asked for of so many tracks, and what they are at the beginning.
fn counts_of(gpu: &Gpu, tracks: u32) -> [wgpu::Buffer; 2] {
    use wgpu::BufferUsages as Usage;
    let usage = Usage::STORAGE | Usage::COPY_DST | Usage::COPY_SRC;
    // Shaders cannot have a list with nothing in it.
    let size = COUNTS + u64::from(tracks.max(1)) * 4;
    let both = ["regolith counts", "regolith empty counts"].map(|l| buffer(gpu, l, size, usage));
    let nothing = Counts {
        strain: 1.0,
        ..Counts::default()
    };
    // The rest of a new buffer is 0.
    for buffer in &both {
        gpu.queue
            .write_buffer(buffer, 0, bytemuck::bytes_of(&nothing));
    }
    both
}

fn buffer(gpu: &Gpu, label: &str, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage,
        mapped_at_creation: false,
    })
}
