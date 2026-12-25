//! Regolith meshes in chunks, so that a GPU needs to hold only what is seen of them.
//!
//! What `cells.rs` and `grains.rs` have made is divided into *tracks*: the whole plant from far
//! away, the cells of what is thick, and each piece of what is loose. A track is a list of
//! *stages*, the coarsest first, and each one that is there lets a mesh be drawn finer. The
//! *floor* of a stage is the band that is allowed at least with it. A stage is made of *chunks*
//! that can be anywhere in memory, as nothing in them tells where they are.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use ae_core::log;
use ae_world::glam::Vec3;
use bytemuck::{Pod, Zeroable};

use super::cells::{CellRecord, Cells, CornerRecord, sum, take};
use super::grains::{self, CELL_WORDS, LONG, SECOND, count_of};

/// Corners of a chunk, and words of each. The same as in `regolith.wgsl`.
pub(super) const CORNERS: usize = 4096;
pub(super) const CORNER_WORDS: usize = 10;
/// Cells of a chunk of leaves.
const CHUNK_CELLS: usize = 32;
/// Words of a chunk with lists of cells.
const LIST_WORDS: usize = 1 << 15;
/// Stages of cells have at least so many words, but for the last one.
const STAGE_WORDS: usize = 1 << 14;
/// The first stages are always there. They have so many words together, or are only one.
const ROOT_WORDS: u32 = 1 << 15;
/// The floor of something that is there to its last triangle.
pub(super) const NO_FLOOR: f32 = -100.0;

/// Words in the head of a mesh, see [`Packed::head`].
pub(super) const HEAD: usize = 16;
/// Words of the head that are only known on the GPU: the cell of the whole mesh and 1, and the
/// number of the first track.
pub(super) const ROOT_WORD: usize = 8;
pub(super) const ASK_WORD: usize = 9;
/// The tracks that each mesh has. Those of the pieces come after them.
pub(super) const WHOLE: usize = 0;
pub(super) const CELLS: usize = 1;
pub(super) const PIECES: usize = 2;

/// A part of the data that is loaded at once.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(super) struct Chunk {
    /// Where it begins, in words.
    pub at: u64,
    pub sum: u64,
    pub words: u32,
    /// How many cells begin in it, if it is one of leaves.
    pub cells: u32,
    /// A ball around everything in it, for leaves.
    pub ball: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(super) struct Stage {
    pub floor: f32,
    pub words: u32,
    /// The first of its chunks and how many. Those of cells have corners and lists, which are
    /// apart.
    ranges: [[u32; 2]; 2],
}

impl Stage {
    pub fn chunks(&self) -> impl Iterator<Item = u32> + use<> {
        let [a, b] = self.ranges.map(|[first, count]| first..first + count);
        a.chain(b)
    }
}

/// Where the data of a mesh is.
#[derive(Debug)]
pub(super) enum Source {
    Memory(Vec<u32>),
    /// The file, and where the data begins in it.
    File(Mutex<File>, u64),
}

impl Source {
    fn read(&self, at: u64, count: usize) -> Option<Vec<u32>> {
        match self {
            Self::Memory(all) => {
                let first = usize::try_from(at).ok()?;
                Some(all.get(first..first.checked_add(count)?)?.to_vec())
            }
            Self::File(file, first) => {
                let mut words = vec![0; count];
                let mut file = file.lock().unwrap_or_else(PoisonError::into_inner);
                file.seek(SeekFrom::Start(first + at * 4)).ok()?;
                file.read_exact(bytemuck::cast_slice_mut(&mut words)).ok()?;
                Some(words)
            }
        }
    }
}

/// A mesh that is ready, without its data.
#[derive(Debug)]
pub(super) struct Packed {
    /// The tree of its cells. Their words are the number of a chunk in the higher half, and a
    /// place in it.
    pub cells: Vec<CellRecord>,
    pub depth: u32,
    /// What shaders read first: numbers of pieces, bands, bands of pieces, the first band and
    /// the one from which on it is drawn as a whole. Then where the rungs, the chunks and the
    /// floors are, counted from here. Then the two that are only known on the GPU, and
    /// the first chunks with corners and with lists. After it come the balls of the pieces.
    pub head: Vec<u32>,
    pub chunks: Vec<Chunk>,
    pub stages: Vec<Stage>,
    /// The first stage of each track and how many it has.
    pub tracks: Vec<[u32; 2]>,
    source: Source,
}

const VERSION: u32 = 8;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Header {
    name: [u8; 4],
    version: u32,
    /// What it was made from.
    source: u64,
    /// Of all lists after the data.
    sum: u64,
    /// Words of data. They come first.
    data: u64,
    cells: u32,
    depth: u32,
    head: u32,
    chunks: u32,
    stages: u32,
    tracks: u32,
}

/// Puts data into chunks.
struct Packer<'a> {
    put: &'a mut dyn FnMut(&[u32]) -> std::io::Result<()>,
    at: u64,
    chunks: Vec<Chunk>,
    stages: Vec<Stage>,
}

impl Packer<'_> {
    fn chunk(&mut self, words: &[u32], cells: usize, ball: [f32; 4]) -> std::io::Result<()> {
        (self.put)(words)?;
        self.chunks.push(Chunk {
            at: self.at,
            sum: sum(0, bytemuck::cast_slice(words)),
            words: words.len() as u32,
            cells: cells as u32,
            ball,
        });
        self.at += words.len() as u64;
        Ok(())
    }

    /// Ends a stage with all chunks since `first`.
    fn stage(&mut self, first: usize, floor: f32) {
        let count = (self.chunks.len() - first) as u32;
        self.stages.push(Stage {
            floor,
            words: self.chunks[first..].iter().map(|c| c.words).sum(),
            ranges: [[first as u32, count], [0; 2]],
        });
    }

    /// Cells of leaves that stand together. Returns the first chunk and how many.
    fn leaves(&mut self, words: &[u32], first: usize, count: usize) -> std::io::Result<[u32; 2]> {
        let before = self.chunks.len();
        let heads: Vec<usize> = (0..count).map(|i| first + i * CELL_WORDS).collect();
        for heads in heads.chunks(CHUNK_CELLS) {
            let mut chunk = vec![0; heads.len() * CELL_WORDS];
            let mut balls = Vec::with_capacity(heads.len());
            for (i, &from) in heads.iter().enumerate() {
                let to = i * CELL_WORDS;
                let mut head = words[from..from + CELL_WORDS].to_vec();
                let [data, list] = [head[8], head[9]].map(|w| w as usize);
                let counts = head[10];
                // From now on they count from the head.
                head[8] = (chunk.len() - to) as u32;
                head[9] = head[8] + (list - data) as u32;
                chunk.extend(&words[data..list + count_of(counts)]);
                chunk[to..to + CELL_WORDS].copy_from_slice(&head);
                let [x, y, z, radius] = [0, 1, 2, 3].map(|i| f32::from_bits(head[i]));
                balls.push((Vec3::new(x, y, z), radius));
            }
            let (middle, radius) = super::cells::ball(balls.iter().copied());
            let ball = [middle.x, middle.y, middle.z, radius];
            self.chunk(&chunk, heads.len(), ball)?;
        }
        Ok([before as u32, (self.chunks.len() - before) as u32])
    }
}

/// The band that allows an error, as a decimal number, with a little more for rounding.
fn band_of(error: f32) -> f32 {
    if error <= 0.0 {
        NO_FLOOR
    } else {
        (error * 1.002).log2() * grains::PER_DOUBLING + 40.0
    }
}

impl Packed {
    /// Divides a mesh, and hands its data to `put` in the order in which it is there later.
    fn divide(
        mut mesh: Cells,
        put: &mut dyn FnMut(&[u32]) -> std::io::Result<()>,
    ) -> std::io::Result<Self> {
        let mut to = Packer {
            put,
            at: 0,
            chunks: Vec::new(),
            stages: Vec::new(),
        };
        let mut tracks = Vec::new();
        let leaves = std::mem::take(&mut mesh.grains.words);
        let mut head = vec![0; HEAD];
        let word = |i: usize| leaves.get(i).map_or(0, |w| *w as usize);
        let [pieces, bands, piece_bands, first, far] = [0, 1, 2, 3, 4].map(word);
        head[..5].copy_from_slice(&[pieces, bands, piece_bands, first, far].map(|v| v as u32));
        let tables = word(5);
        let count_of_rungs = bands + pieces * piece_bands;
        let mut rungs = vec![0; count_of_rungs * 2];
        let entry = |row: usize| {
            let packed = leaves[tables + row * 2 + 1];
            let count = (packed & (LONG - 1)) as usize;
            (
                leaves[tables + row * 2] as usize,
                count,
                packed & !(LONG - 1),
            )
        };
        let mut set = |row: usize, [first, count]: [u32; 2], flags: u32| {
            rungs[row * 2] = first;
            rungs[row * 2 + 1] = count | flags;
        };
        let floor = |row: usize| {
            if row == 0 {
                NO_FLOOR
            } else {
                (first + row) as f32
            }
        };
        let far_row = far.saturating_sub(first);
        // From far away on pieces are parts of the whole.
        for row in (far_row..bands).rev() {
            let begins = to.chunks.len();
            let (mut at, count, _) = entry(row);
            let end = at + count * CELL_WORDS;
            if row < piece_bands {
                for piece in 0..pieces {
                    let own = bands + piece * piece_bands + row;
                    let (first, count, flags) = entry(own);
                    set(own, to.leaves(&leaves, first, count)?, flags);
                    at = at.max(first + count * CELL_WORDS);
                }
            }
            to.leaves(&leaves, at, (end - at) / CELL_WORDS)?;
            let count = to.chunks.len() - begins;
            set(row, [begins as u32, count as u32], 0);
            to.stage(begins, floor(row));
        }
        tracks.push([0, to.stages.len() as u32]);

        let before = to.stages.len();
        let [corner_first, list_first] = Self::cells(&mut mesh, &mut to)?;
        tracks.push([before as u32, (to.stages.len() - before) as u32]);

        for piece in 0..pieces {
            let before = to.stages.len();
            let mut long = None;
            for row in (0..far_row).rev() {
                let own = bands + piece * piece_bands + row;
                let (first, count, flags) = entry(own);
                if flags & SECOND != 0 {
                    // It is the same rung as the band before.
                    long = Some((own, flags));
                    continue;
                }
                let begins = to.chunks.len();
                let range = to.leaves(&leaves, first, count)?;
                set(own, range, flags);
                if let Some((other, flags)) = long.take() {
                    set(other, range, flags);
                }
                to.stage(begins, floor(row));
            }
            tracks.push([before as u32, (to.stages.len() - before) as u32]);
        }
        if pieces > 0 {
            head.extend(&leaves[grains::HEAD_WORDS..][..pieces * 4]);
        }
        head[10] = corner_first;
        head[11] = list_first;
        head[5] = head.len() as u32;
        head.extend(&rungs);
        // Two words for each chunk, and one for each track.
        head[6] = head.len() as u32;
        head[7] = head[6] + to.chunks.len() as u32 * 2;
        Ok(Self {
            cells: mesh.cells,
            depth: mesh.depth,
            head,
            chunks: to.chunks,
            stages: to.stages,
            tracks,
            source: Source::Memory(Vec::new()),
        })
    }

    /// The tree of cells by its depth: whoever has the first stages can draw all of it, only
    /// coarser. Returns the first chunks with corners and with lists.
    fn cells(mesh: &mut Cells, to: &mut Packer<'_>) -> std::io::Result<[u32; 2]> {
        let count = mesh.cells.len();
        if count == 0 {
            return Ok([0; 2]);
        }
        let mut depths = vec![0_u32; count];
        for i in (0..count).rev() {
            let cell = &mesh.cells[i];
            let below = cell.children as usize..(cell.children + cell.child_count) as usize;
            let depth = depths[i] + 1;
            depths[below].fill(depth);
        }
        let deepest = depths.iter().copied().max().unwrap_or(0);
        // How many words the cells and corners of each stage have, and where they go.
        let mut place = vec![u32::MAX; mesh.corners.len()];
        let mut corners: Vec<Vec<u32>> = Vec::new();
        let mut lists: Vec<Vec<usize>> = Vec::new();
        let mut floors = Vec::new();
        let (mut own, mut own_cells, mut words) = (Vec::new(), Vec::new(), 0);
        let mut by_depth = vec![Vec::new(); deepest as usize + 1];
        for (i, depth) in depths.iter().enumerate() {
            by_depth[*depth as usize].push(i);
        }
        let mut begins = 0;
        for (depth, cells) in (0..).zip(&by_depth) {
            let mut error = 0.0_f32;
            for &i in cells {
                let cell = &mesh.cells[i];
                error = error.max(cell.error);
                let list = &mesh.words[cell.words as usize..][..cell.corner_count as usize];
                for word in list {
                    let mut now = word & 0x07ff_ffff;
                    // Parents that are there have theirs too.
                    while place[now as usize] == u32::MAX {
                        place[now as usize] = begins + own.len() as u32;
                        own.push(now);
                        now = mesh.corners[now as usize].parent;
                    }
                }
                words += (cell.corner_count + cell.triangle_count) as usize;
                own_cells.push(i);
            }
            let is_enough = words + own.len() * CORNER_WORDS >= STAGE_WORDS;
            if depth == deepest || is_enough && error.is_finite() {
                begins = (begins + own.len() as u32).next_multiple_of(CORNERS as u32);
                corners.push(std::mem::take(&mut own));
                lists.push(std::mem::take(&mut own_cells));
                floors.push(band_of(error));
                words = 0;
            }
        }
        // Chunks of corners are found by their number, so all of them are named one after the
        // other, and so are those with lists.
        let of_corners: usize = corners.iter().map(|c| c.len().div_ceil(CORNERS)).sum();
        let list_chunks: Vec<Vec<Vec<usize>>> = lists
            .iter()
            .map(|cells| {
                let mut chunks: Vec<Vec<usize>> = Vec::new();
                let mut size = usize::MAX;
                for &i in cells {
                    let cell = &mesh.cells[i];
                    let own = (cell.corner_count + cell.triangle_count) as usize;
                    if size.saturating_add(own) > LIST_WORDS {
                        chunks.push(Vec::new());
                        size = 0;
                    }
                    size += own;
                    chunks.last_mut().expect("one was begun").push(i);
                }
                chunks
            })
            .collect();
        let first = to.chunks.len();
        let list_first = first + of_corners;
        let (mut next_corner, mut next_list) = (first, list_first);
        // In the file each stage stands together, but the numbers of its chunks do not.
        let mut named = Vec::new();
        for ((own, cells), floor) in corners.iter().zip(&list_chunks).zip(floors) {
            let [corner, list] = [next_corner, next_list];
            for own in own.chunks(CORNERS) {
                let mut words = Vec::with_capacity(own.len() * CORNER_WORDS);
                for i in own {
                    let corner: CornerRecord = mesh.corners[*i as usize];
                    words.extend(corner.position.map(f32::to_bits));
                    words.push(place[corner.parent as usize]);
                    words.extend(corner.normal.map(f32::to_bits));
                    words.push(corner.error.to_bits());
                    words.extend(corner.uv.map(f32::to_bits));
                }
                to.chunk(&words, 0, [0.0; 4])?;
                named.push((next_corner, to.chunks.pop().expect("it was just made")));
                next_corner += 1;
            }
            for cells in cells {
                let mut words = Vec::new();
                for &i in cells {
                    let cell = &mut mesh.cells[i];
                    let from = cell.words as usize;
                    let all =
                        &mesh.words[from..][..(cell.corner_count + cell.triangle_count) as usize];
                    let (own, triangles) = all.split_at(cell.corner_count as usize);
                    cell.words = ((next_list - list_first) << 16 | words.len()) as u32;
                    let moved = |w: &u32| place[(w & 0x07ff_ffff) as usize] | w & 0xf800_0000;
                    words.extend(own.iter().map(moved));
                    words.extend(triangles);
                }
                to.chunk(&words, 0, [0.0; 4])?;
                named.push((next_list, to.chunks.pop().expect("it was just made")));
                next_list += 1;
            }
            let ranges = [[corner, next_corner - corner], [list, next_list - list]];
            let ranges = ranges.map(|r| r.map(|v| v as u32));
            let is_own = |(number, _): &&(usize, Chunk)| {
                (corner..next_corner).contains(number) || (list..next_list).contains(number)
            };
            to.stages.push(Stage {
                floor,
                words: named.iter().filter(is_own).map(|c| c.1.words).sum(),
                ranges,
            });
        }
        named.sort_by_key(|c| c.0);
        to.chunks.extend(named.into_iter().map(|c| c.1));
        Ok([first as u32, list_first as u32])
    }

    /// A mesh with its data in memory.
    pub fn new(mesh: Cells) -> Self {
        let mut data = Vec::new();
        let packed = Self::divide(mesh, &mut |words| {
            data.extend(words);
            Ok(())
        });
        let mut packed = packed.expect("memory cannot fail");
        packed.source = Source::Memory(data);
        packed
    }

    /// The mesh from a file, or a new one that is kept there for the next time. A file that is
    /// damaged, or that was made from something else, is written again.
    pub fn kept(file: &Path, source: u64, make: impl Fn() -> Cells) -> Self {
        if let Some(ready) = Self::open(file, source) {
            return ready;
        }
        let mesh = make();
        // It stays in memory if it cannot be kept, which works too.
        if let Some(folder) = file.parent() {
            _ = std::fs::create_dir_all(folder);
        }
        // Whoever reads at the same time finds the old one or the new one, never a part.
        let mut half = file.as_os_str().to_owned();
        half.push(format!(".{}", std::process::id()));
        let half = Path::new(&half);
        let Ok(to) = File::create(half) else {
            log::debug!(file = %file.display(), "a mesh cannot be kept");
            return Self::new(mesh);
        };
        let written = Self::write(mesh, std::io::BufWriter::new(to), source);
        let written = written.and_then(|()| std::fs::rename(half, file));
        if written.is_ok()
            && let Some(ready) = Self::open(file, source)
        {
            return ready;
        }
        _ = std::fs::remove_file(half);
        log::warn!(file = %file.display(), "a mesh could not be kept");
        Self::new(make())
    }

    fn write(mesh: Cells, mut to: impl Write + Seek, source: u64) -> std::io::Result<()> {
        to.write_all(bytemuck::bytes_of(&Header::zeroed()))?;
        let mut put = |words: &[u32]| to.write_all(bytemuck::cast_slice(words));
        let packed = Self::divide(mesh, &mut put)?;
        let lists = packed.lists();
        for list in lists {
            to.write_all(list)?;
        }
        let last = packed.chunks.iter().map(|c| c.at + u64::from(c.words));
        let header = Header {
            name: *b"AEGM",
            version: VERSION,
            source,
            sum: lists.iter().fold(0, |all, list| sum(all, list)),
            data: last.max().unwrap_or(0),
            cells: packed.cells.len() as u32,
            depth: packed.depth,
            head: packed.head.len() as u32,
            chunks: packed.chunks.len() as u32,
            stages: packed.stages.len() as u32,
            tracks: packed.tracks.len() as u32,
        };
        to.seek(SeekFrom::Start(0))?;
        to.write_all(bytemuck::bytes_of(&header))?;
        to.flush()
    }

    fn lists(&self) -> [&[u8]; 5] {
        [
            bytemuck::cast_slice(&self.cells),
            bytemuck::cast_slice(&self.head),
            bytemuck::cast_slice(&self.chunks),
            bytemuck::cast_slice(&self.stages),
            bytemuck::cast_slice(&self.tracks),
        ]
    }

    /// Reads all but the data. That is checked when it is needed.
    fn open(path: &Path, source: u64) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let size = file.metadata().ok()?.len();
        let mut header = Header::zeroed();
        file.read_exact(bytemuck::bytes_of_mut(&mut header)).ok()?;
        let is_ours = header.name == *b"AEGM" && header.version == VERSION;
        let lists = [
            (header.cells, size_of::<CellRecord>()),
            (header.head, 4),
            (header.chunks, size_of::<Chunk>()),
            (header.stages, size_of::<Stage>()),
            (header.tracks, 8),
        ];
        // Before room is made for anything that a damaged file asks for.
        let own = size_of::<Header>() as u64;
        let of_lists: u64 = lists
            .iter()
            .map(|(n, size)| u64::from(*n) * *size as u64)
            .sum();
        let whole = header.data.checked_mul(4)?.checked_add(own + of_lists)?;
        if !is_ours || header.source != source || whole != size {
            return None;
        }
        file.seek(SeekFrom::Start(own + header.data * 4)).ok()?;
        let mut all = 0;
        let packed = Self {
            cells: take(&mut file, header.cells, &mut all)?,
            depth: header.depth,
            head: take(&mut file, header.head, &mut all)?,
            chunks: take(&mut file, header.chunks, &mut all)?,
            stages: take(&mut file, header.stages, &mut all)?,
            tracks: take(&mut file, header.tracks, &mut all)?,
            source: Source::File(Mutex::new(file), own),
        };
        (all == header.sum && packed.is_sound(header.data)).then_some(packed)
    }

    /// Whether everything points at something that is there.
    fn is_sound(&self, data: u64) -> bool {
        let chunks = self.chunks.len() as u64;
        let chunk_is_sound = |c: &Chunk| {
            let end = c.at.checked_add(c.words.into());
            end.is_some_and(|end| end <= data) && c.words <= 1 << 22
        };
        let range_is_sound =
            |[first, count]: &[u32; 2], of: u64| u64::from(*first) + u64::from(*count) <= of;
        let cell_is_sound = |(i, cell): (usize, &CellRecord)| {
            let children = u64::from(cell.children) + u64::from(cell.child_count);
            cell.corner_count <= 384
                && cell.triangle_count as usize <= super::cells::CELL_TRIANGLES
                && cell.child_count <= 2
                && (cell.child_count == 0 || children <= i as u64)
        };
        let head = &self.head;
        let word = |i: usize| head.get(i).map_or(0, |w| u64::from(*w));
        let [pieces, bands, piece_bands] = [0, 1, 2].map(word);
        // None of these is larger than 32 bits.
        let rungs = bands.saturating_add(pieces.saturating_mul(piece_bands));
        let tables = word(5).saturating_add(rungs.saturating_mul(2));
        head.len() >= HEAD
            && self.depth <= 32
            && word(5) == HEAD as u64 + pieces * 4
            && tables == head.len() as u64
            && word(6) == tables
            && word(7) == tables + chunks * 2
            && word(10) <= chunks
            && word(11) <= chunks
            && self.tracks.len() as u64 == pieces + PIECES as u64
            && self.chunks.iter().all(chunk_is_sound)
            && (self.stages.iter()).all(|s| s.ranges.iter().all(|r| range_is_sound(r, chunks)))
            && (self.tracks.iter()).all(|t| range_is_sound(t, self.stages.len() as u64))
            && self.cells.iter().enumerate().all(cell_is_sound)
            && head[HEAD + pieces as usize * 4..]
                .as_chunks::<2>()
                .0
                .iter()
                .all(|[first, count]| range_is_sound(&[*first, count & (LONG - 1)], chunks))
    }

    /// The bands from which on it is drawn as a whole, and at which its pieces end.
    pub fn bands(&self) -> [f32; 2] {
        [self.head[4], self.head[3] + self.head[2]].map(|w| w as f32)
    }

    pub fn has_leaves(&self) -> bool {
        self.head[1] > 0
    }

    pub fn stages_of(&self, track: usize) -> &[Stage] {
        let [first, count] = self.tracks[track];
        &self.stages[first as usize..][..count as usize]
    }

    /// How many stages of a track are always there.
    pub fn roots(&self, track: usize) -> usize {
        if track >= PIECES {
            return 0;
        }
        let mut words = 0;
        let stages = self.stages_of(track).iter();
        let fits = |s: &&Stage| {
            words += s.words;
            words <= ROOT_WORDS
        };
        stages
            .take_while(fits)
            .count()
            .max(1)
            .min(self.tracks[track][1] as usize)
    }

    /// The data of a chunk, or none if the file is not what it was.
    pub fn read(&self, chunk: u32) -> Option<Vec<u32>> {
        let chunk = self.chunks.get(chunk as usize)?;
        let words = self.source.read(chunk.at, chunk.words as usize)?;
        (sum(0, bytemuck::cast_slice(&words)) == chunk.sum).then_some(words)
    }

    /// All triangles of the finest cells whose balls this is true for.
    pub fn finest(&self, is_near: impl Fn(Vec3, f32) -> bool) -> Vec<[Vec3; 3]> {
        let mut all = Vec::new();
        for piece in PIECES..self.tracks.len() {
            let Some(last) = self.stages_of(piece).last() else {
                continue;
            };
            for number in last.chunks() {
                let chunk = &self.chunks[number as usize];
                let [x, y, z, radius] = chunk.ball;
                if !is_near(Vec3::new(x, y, z), radius) {
                    continue;
                }
                if let Some(words) = self.read(number) {
                    for cell in 0..chunk.cells as usize {
                        grains::triangles_of(&words, cell * CELL_WORDS, &is_near, &mut all);
                    }
                }
            }
        }
        // Several cells need the same chunks.
        let mut read: HashMap<u32, Option<Vec<u32>>> = HashMap::new();
        let near = self.cells.iter().filter(|cell| {
            cell.child_count == 0 && is_near(cell.seen_middle.into(), cell.seen_radius)
        });
        for cell in near {
            let number = self.head[11] + (cell.words >> 16);
            let list = read.entry(number).or_insert_with(|| self.read(number));
            let from = (cell.words & 0xffff) as usize;
            let count = (cell.corner_count + cell.triangle_count) as usize;
            let list = list.as_ref().and_then(|l| l.get(from..from + count));
            let Some((corners, triangles)) = list.map(|l| l.to_vec()).map(|mut l| {
                let triangles = l.split_off(cell.corner_count as usize);
                (l, triangles)
            }) else {
                continue;
            };
            let places: Vec<Option<Vec3>> = corners
                .iter()
                .map(|word| {
                    let corner = word & 0x07ff_ffff;
                    let number = self.head[10] + corner / CORNERS as u32;
                    let words = read.entry(number).or_insert_with(|| self.read(number));
                    let from = corner as usize % CORNERS * CORNER_WORDS;
                    let words = words.as_ref()?.get(from..from + 3)?;
                    Some(Vec3::new(
                        f32::from_bits(words[0]),
                        f32::from_bits(words[1]),
                        f32::from_bits(words[2]),
                    ))
                })
                .collect();
            for word in triangles {
                let at = [0, 10, 20].map(|by| places.get((word >> by & 1023) as usize));
                if let [Some(Some(a)), Some(Some(b)), Some(Some(c))] = at {
                    all.push([*a, *b, *c]);
                }
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::super::cells::tests::land;
    use super::super::detail::Part;
    use super::*;

    fn all(mesh: &Packed) -> Vec<Vec<u32>> {
        let chunks = 0..mesh.chunks.len() as u32;
        chunks.map(|i| mesh.read(i).unwrap()).collect()
    }

    fn is_same(a: &Packed, b: &Packed) -> bool {
        a.lists() == b.lists() && all(a) == all(b)
    }

    #[test]
    fn what_is_kept_is_only_used_if_it_fits() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("meshes/land.mesh");
        let (vertices, parts) = land(32);
        let parts = parts.each_ref().map(|indices| Part {
            indices,
            has_texture: true,
            both_sides: false,
            opacity: None,
        });
        let new = Packed::new(Cells::new(&vertices, &parts));
        let source = Cells::source(&vertices, &parts);
        let kept = |source| Packed::kept(&file, source, || Cells::new(&vertices, &parts));
        assert!(is_same(&kept(source), &new));
        let whole = std::fs::read(&file).unwrap();
        // This time it comes from the file.
        let again = Packed::kept(&file, source, || panic!("it is there"));
        assert!(is_same(&again, &new));
        let folder = std::fs::read_dir(folder.path().join("meshes")).unwrap();
        assert_eq!(folder.count(), 1);

        // Damaged in its lists, cut off, or of another mesh: it is made again.
        let mut damaged = whole.clone();
        damaged[whole.len() - 40] ^= 4;
        for bytes in [&damaged[..], &whole[..whole.len() - 9], b"AEGM", b""] {
            std::fs::write(&file, bytes).unwrap();
            assert!(is_same(&kept(source), &new));
            assert_eq!(std::fs::read(&file).unwrap(), whole);
        }
        drop(kept(source + 1));
        assert_ne!(std::fs::read(&file).unwrap(), whole);

        // Damaged data is found when it is read.
        let mut damaged = whole.clone();
        damaged[size_of::<Header>() + 8] ^= 1;
        std::fs::write(&file, &damaged).unwrap();
        let damaged = kept(source);
        assert!(damaged.read(0).is_none() && damaged.read(1).is_some());
    }

    #[test]
    fn coarse_stages_need_nothing_of_finer_ones() {
        let (vertices, parts) = land(128);
        let parts = parts.each_ref().map(|indices| Part {
            indices,
            has_texture: true,
            both_sides: false,
            opacity: None,
        });
        let mesh = Packed::new(Cells::new(&vertices, &parts));
        assert!(!mesh.has_leaves());
        let stages = mesh.stages_of(CELLS);
        assert!(stages.len() > 2, "{stages:?}");
        assert!(stages.is_sorted_by(|a, b| a.floor > b.floor));
        assert_eq!(stages.last().unwrap().floor, NO_FLOOR);
        let mut there: Vec<u32> = Vec::new();
        let mut names = 0;
        for stage in stages {
            there.extend(stage.chunks());
            let words: u32 = stage.chunks().map(|c| mesh.chunks[c as usize].words).sum();
            assert_eq!(words, stage.words);
            let corner_is_there = |i: u32| there.contains(&(mesh.head[10] + (i >> 12)));
            for number in stage.chunks() {
                let words = mesh.read(number).unwrap();
                if number < mesh.head[11] {
                    let corners = words.as_chunks::<CORNER_WORDS>().0;
                    assert!(corners.iter().all(|c| corner_is_there(c[3])));
                    continue;
                }
                for cell in &mesh.cells {
                    if mesh.head[11] + (cell.words >> 16) == number {
                        let from = (cell.words & 0xffff) as usize;
                        let own = &words[from..][..cell.corner_count as usize];
                        assert!(own.iter().all(|w| corner_is_there(w & 0x07ff_ffff)));
                        names += 1;
                    }
                }
            }
        }
        assert_eq!(names, mesh.cells.len());
        // For picking, all triangles are there once.
        assert_eq!(mesh.finest(|_, _| true).len(), 128 * 128 * 4);
    }
}
