//! What the GPU holds of Regolith meshes: one buffer of a fixed size, the *pool*.
//!
//! The shaders tell for each track how fine it was asked for in a frame, see `pack.rs`. From that
//! follows which stages should be there. If they are more than the pool can hold, everything is
//! asked for a little coarser, so the same picture always gets the same detail. Stages are read
//! in another thread, the coarsest first. What is not there yet is hidden by the floor of its
//! track, a band that shaders never go below. It goes down slowly when a stage has arrived, so
//! nothing jumps.

use std::collections::{BTreeMap, VecDeque};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use ae_core::log;

use super::pack::{ASK_WORD, CELLS, NO_FLOOR, PIECES, Packed, ROOT_WORD, WHOLE};
use crate::Gpu;

/// How much of the GPU's memory the meshes get, if nobody asks for something else.
pub(super) const BUDGET: u64 = 256 << 20;
/// Bytes that are sent in a frame at most, but for new meshes.
const SENT: u64 = 8 << 20;
/// Bytes that are read at a time. What comes after them can still change.
const READING: u64 = 16 << 20;
/// Room is given out in steps of so many words.
const STEP: u32 = 16;
/// So much of the room is filled on purpose. The rest makes it easy to find gaps that are large
/// enough.
const FULL: f64 = 0.9;
/// Frames after which something is tried again that did not find room.
const REST: u64 = 60;

/// How a shader writes a band that it asks for: larger is finer, and 0 is nothing.
fn asked(word: u32) -> Option<f32> {
    (word > 0).then(|| 200.0 - (word - 1) as f32 / 16.0)
}

struct Track {
    /// Stages that are there, and those that should be.
    there: usize,
    target: usize,
    /// How many of them are never given up.
    roots: usize,
    /// Chunks of the next stage that have not arrived.
    waits: u32,
    asked: Option<f32>,
    /// The frame in which it was asked for last.
    last: u64,
    floor: f32,
    /// It is not tried before this frame.
    rests: u64,
}

struct Mesh {
    packed: Arc<Packed>,
    /// The place of its head in the pool.
    head: u32,
    tracks: Vec<Track>,
    /// The place of each chunk, or `u32::MAX`.
    places: Vec<u32>,
    first_track: u32,
}

struct Job {
    mesh: usize,
    track: usize,
    chunk: u32,
    packed: Arc<Packed>,
}

struct Done {
    mesh: usize,
    track: usize,
    chunk: u32,
    words: Option<Vec<u32>>,
}

/// Places in the pool, in words.
#[derive(Default)]
struct Room {
    /// Where each gap begins, and how long it is.
    gaps: BTreeMap<u32, u32>,
    size: u32,
    used: u64,
}

impl Room {
    fn need(words: u32) -> u32 {
        words.next_multiple_of(STEP)
    }

    fn take(&mut self, words: u32) -> Option<u32> {
        let need = Self::need(words);
        let (&at, &long) = self.gaps.iter().find(|(_, long)| **long >= need)?;
        self.gaps.remove(&at);
        if long > need {
            self.gaps.insert(at + need, long - need);
        }
        self.used += u64::from(need);
        Some(at)
    }

    fn give(&mut self, at: u32, words: u32) {
        let need = Self::need(words);
        self.used -= u64::from(need);
        self.add_gap(at, need);
    }

    fn add_gap(&mut self, mut at: u32, mut long: u32) {
        if let Some((&before, &own)) = self.gaps.range(..at).next_back()
            && before + own == at
        {
            self.gaps.remove(&before);
            (at, long) = (before, own + long);
        }
        if let Some(own) = self.gaps.remove(&(at + long)) {
            long += own;
        }
        self.gaps.insert(at, long);
    }

    fn grow(&mut self, size: u32) {
        let before = std::mem::replace(&mut self.size, size);
        self.add_gap(before, size - before);
    }
}

/// What [`Streams::update`] has done.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Streamed {
    /// Whether something is still on its way.
    pub is_busy: bool,
    /// Bytes that are missing for the detail that was asked for.
    pub missing: u64,
    /// How much coarser everything is because there is no room, as a factor.
    pub coarser: f32,
}

pub(super) struct Streams {
    pool: wgpu::Buffer,
    room: Room,
    /// In words.
    budget: u32,
    meshes: Vec<Mesh>,
    track_count: u32,
    jobs: Option<Sender<Job>>,
    /// Only a `Mutex` so that other threads may look at the rest.
    done: Mutex<Receiver<Done>>,
    arrived: VecDeque<Done>,
    /// Bytes that are being read or wait to be sent.
    reading: u64,
    /// How many bands coarser everything is asked for.
    bias: f32,
    frame: u64,
    before: Instant,
    sent: u64,
}

impl Streams {
    pub fn new(gpu: &Gpu) -> Self {
        let (jobs, work) = channel::<Job>();
        let (to, done) = channel();
        let thread = std::thread::Builder::new().name("regolith".into());
        let thread = thread.spawn(move || {
            for job in work {
                let done = Done {
                    mesh: job.mesh,
                    track: job.track,
                    chunk: job.chunk,
                    words: job.packed.read(job.chunk),
                };
                if to.send(done).is_err() {
                    return;
                }
            }
        });
        if let Err(error) = &thread {
            log::warn!("fine meshes cannot be loaded: {error}");
        }
        let size = 1 << 16;
        let mut room = Room::default();
        room.grow(size);
        Self {
            pool: Self::create(gpu, size),
            room,
            budget: (BUDGET / 4) as u32,
            meshes: Vec::new(),
            track_count: 0,
            jobs: thread.is_ok().then_some(jobs),
            done: Mutex::new(done),
            arrived: VecDeque::new(),
            reading: 0,
            bias: 0.0,
            frame: 0,
            before: Instant::now(),
            sent: 0,
        }
    }

    fn create(gpu: &Gpu, words: u32) -> wgpu::Buffer {
        use wgpu::BufferUsages as Usage;
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("regolith pool"),
            size: u64::from(words) * 4,
            usage: Usage::STORAGE | Usage::COPY_DST | Usage::COPY_SRC,
            mapped_at_creation: false,
        })
    }

    pub fn pool(&self) -> &wgpu::Buffer {
        &self.pool
    }

    /// Of all meshes together.
    pub fn track_count(&self) -> u32 {
        self.track_count
    }

    /// Bytes that are in use.
    pub fn used(&self) -> u64 {
        self.room.used * 4
    }

    /// Bytes that were sent since this was asked last.
    pub fn take_sent(&mut self) -> u64 {
        std::mem::take(&mut self.sent)
    }

    pub fn set_budget(&mut self, bytes: u64) {
        self.budget = (bytes / 4).min(u64::from(u32::MAX / 2)) as u32;
    }

    fn write(&mut self, gpu: &Gpu, at: u32, words: &[u32]) {
        let bytes: &[u8] = bytemuck::cast_slice(words);
        gpu.queue.write_buffer(&self.pool, u64::from(at) * 4, bytes);
        self.sent += bytes.len() as u64;
    }

    /// Makes the pool larger. `must` is for what a mesh cannot do without, also beyond the budget.
    fn grow(&mut self, gpu: &Gpu, words: u32, must: bool) -> bool {
        let most = (gpu.device.limits().max_buffer_size)
            .min(gpu.device.limits().max_storage_buffer_binding_size)
            / 4;
        let most = most.min(u64::from(u32::MAX / 2)) as u32;
        let least = self.room.size.saturating_add(Room::need(words));
        let mut size = (self.room.size.saturating_mul(2)).min(self.budget);
        if size < least {
            if !must && least > self.budget {
                return false;
            }
            if least > self.budget {
                log::warn!("the budget is too small for the coarsest detail of all meshes");
            }
            size = least.max(size).next_multiple_of(1 << 16);
        }
        let size = size.min(most);
        if size < least {
            return false;
        }
        let pool = Self::create(gpu, size);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let before = u64::from(self.room.size) * 4;
        encoder.copy_buffer_to_buffer(&self.pool, 0, &pool, 0, Some(before));
        gpu.queue.submit([encoder.finish()]);
        self.pool = pool;
        self.room.grow(size);
        true
    }

    /// Adds a mesh with its first stages, and returns the place of its head and 1. `root` is the
    /// place of the cell of the whole mesh and 1.
    pub fn add(&mut self, gpu: &Gpu, packed: Arc<Packed>, root: u32) -> u32 {
        let number = self.meshes.len();
        let mut head = packed.head.clone();
        let floors = head.len() + packed.chunks.len() * 2;
        head.resize(floors + packed.tracks.len(), 0);
        head[ROOT_WORD] = root;
        head[ASK_WORD] = self.track_count;
        let place = self.must_take(gpu, head.len() as u32);
        let tracks = (0..packed.tracks.len()).map(|track| Track {
            there: 0,
            target: 0,
            roots: packed.roots(track),
            waits: 0,
            asked: None,
            last: 0,
            floor: 1000.0,
            rests: 0,
        });
        let mut mesh = Mesh {
            head: place,
            tracks: tracks.collect(),
            places: vec![u32::MAX; packed.chunks.len()],
            first_track: self.track_count,
            packed: Arc::clone(&packed),
        };
        self.track_count += mesh.tracks.len() as u32;
        for (i, track) in mesh.tracks.iter_mut().enumerate() {
            for stage in &packed.stages_of(i)[..track.roots] {
                for chunk in stage.chunks() {
                    let Some(words) = packed.read(chunk) else {
                        log::warn!("a mesh that was kept is damaged");
                        continue;
                    };
                    let at = self.must_take(gpu, words.len() as u32);
                    self.write(gpu, at, &words);
                    mesh.places[chunk as usize] = at;
                }
                track.there += 1;
            }
            track.target = track.there;
        }
        for (i, at) in mesh
            .places
            .iter()
            .enumerate()
            .filter(|(_, at)| **at != u32::MAX)
        {
            let entry = packed.head.len() + i * 2;
            head[entry..entry + 2].copy_from_slice(&[at + 1, packed.chunks[i].cells]);
        }
        for i in 0..mesh.tracks.len() {
            mesh.tracks[i].floor = mesh.goal(i, self.bias > 0.0);
            head[floors + i] = mesh.tracks[i].floor.to_bits();
        }
        self.write(gpu, place, &head);
        self.meshes.push(mesh);
        debug_assert_eq!(self.meshes.len(), number + 1);
        place + 1
    }

    fn must_take(&mut self, gpu: &Gpu, words: u32) -> u32 {
        loop {
            if let Some(at) = self.room.take(words) {
                return at;
            }
            if !self.grow(gpu, words, true) {
                // The GPU cannot have more. What is drawn is wrong then, but nothing else is.
                log::error!("no room on the GPU for a mesh");
                return 0;
            }
        }
    }

    /// Takes what the shaders have asked for, and brings the pool closer to it. With `waits`, all of
    /// it is there at once.
    pub fn update(&mut self, gpu: &Gpu, asks: Option<&[u32]>, waits: bool) -> Streamed {
        self.frame += 1;
        // One slow frame does not make a large step.
        let seconds = self.before.elapsed().as_secs_f32().min(1.0 / 30.0);
        self.before = Instant::now();
        if let Some(asks) = asks {
            self.hear(asks);
        }
        self.choose();
        let mut streamed = Streamed::default();
        loop {
            streamed.missing = self.ask(waits);
            let done = self.done.get_mut().unwrap_or_else(PoisonError::into_inner);
            self.arrived.extend(done.try_iter());
            if waits
                && self.arrived.is_empty()
                && self.reading > 0
                && let Ok(done) = done.recv()
            {
                self.arrived.push_back(done);
            }
            self.take(gpu, waits);
            if !waits || self.reading == 0 && self.ask(true) == 0 {
                break;
            }
            if self.reading == 0 {
                // What is left has no room.
                break;
            }
        }
        // The budget may be smaller than it was.
        let mut spare = None;
        while self.room.used > u64::from(self.budget) && self.give_up(&mut spare) {}
        let moves = self.ease(gpu, if waits { f32::INFINITY } else { seconds });
        streamed.is_busy = moves || self.reading > 0 || self.jobs.is_some() && streamed.missing > 0;
        streamed.coarser = (self.bias / super::grains::PER_DOUBLING).exp2();
        streamed
    }

    fn hear(&mut self, asks: &[u32]) {
        for mesh in &mut self.meshes {
            let first = mesh.first_track as usize;
            let Some(own) = asks.get(first..first + mesh.tracks.len()) else {
                // It came after that frame.
                continue;
            };
            for (track, ask) in mesh.tracks.iter_mut().zip(own) {
                track.asked = asked(*ask);
            }
            if mesh.packed.has_leaves() {
                // Pieces and cells are drawn when all of the whole is there, and the thick parts are
                // at least as fine as it.
                let far = mesh.packed.bands()[0];
                let near = |t: &Track| t.asked.is_some();
                let is_near = mesh.tracks[CELLS..].iter().any(near);
                let [whole, cells] = &mut mesh.tracks[..PIECES] else {
                    continue;
                };
                if is_near || whole.asked.is_some_and(|band| band <= far) {
                    whole.asked = Some(far);
                    cells.asked = Some(cells.asked.map_or(far, |band| band.min(far)));
                }
            }
            for track in mesh.tracks.iter_mut().filter(|t| t.asked.is_some()) {
                track.last = self.frame;
            }
        }
    }

    /// How many bytes too many there would be with everything coarser by so many bands.
    fn need(&self, bias: f32) -> f64 {
        let mut words = 0;
        for mesh in &self.meshes {
            words += u64::from(Room::need(mesh.packed.head.len() as u32));
            for (i, track) in mesh.tracks.iter().enumerate() {
                let stages = &mesh.packed.stages_of(i)[..mesh.wanted(i, bias).max(track.roots)];
                words += stages.iter().map(|s| u64::from(s.words)).sum::<u64>();
            }
        }
        words as f64
    }

    /// Decides which stages should be there.
    fn choose(&mut self) {
        let room = f64::from(self.budget) * FULL;
        while self.bias < 60.0 && self.need(self.bias) > room {
            self.bias += 1.0;
        }
        // Only if there will be room for a while, or it would go back and forth.
        while self.bias > 0.0 && self.need(self.bias - 1.0) < room * 0.85 {
            self.bias -= 1.0;
        }
        for mesh in &mut self.meshes {
            for i in 0..mesh.tracks.len() {
                let wanted = mesh.wanted(i, self.bias);
                let track = &mut mesh.tracks[i];
                track.target = if track.asked.is_some() {
                    wanted.max(track.roots)
                } else {
                    // Nobody sees it, so it stays as long as there is room.
                    track.there
                };
            }
        }
    }

    /// Lets the next stages be read. Returns how many bytes are missing.
    fn ask(&mut self, waits: bool) -> u64 {
        for mesh in &mut self.meshes {
            for (i, track) in mesh.tracks.iter_mut().enumerate() {
                // A piece may have nothing in a stage.
                let stages = mesh.packed.stages_of(i);
                while track.there < track.target && stages[track.there].words == 0 {
                    track.there += 1;
                }
            }
        }
        let mut missing = 0;
        let mut next = Vec::new();
        for (m, mesh) in self.meshes.iter().enumerate() {
            let whole = &mesh.tracks[WHOLE];
            let is_open = whole.there == mesh.packed.stages_of(WHOLE).len();
            for (i, track) in mesh.tracks.iter().enumerate() {
                if track.there >= track.target || track.rests > self.frame {
                    continue;
                }
                let stages = &mesh.packed.stages_of(i)[track.there..track.target];
                missing += stages.iter().map(|s| u64::from(s.words) * 4).sum::<u64>();
                if track.waits == 0 && (i < PIECES || is_open) {
                    // Those that are the furthest away from what they should be come first.
                    let far = mesh.goal(i, self.bias > 0.0) - track.asked.unwrap_or(0.0);
                    next.push((far, m, i));
                }
            }
        }
        next.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, m, i) in next {
            if self.reading >= READING && !waits {
                break;
            }
            let Some(jobs) = &self.jobs else { break };
            let mesh = &mut self.meshes[m];
            let stage = &mesh.packed.stages_of(i)[mesh.tracks[i].there];
            let mut count = 0;
            for chunk in stage.chunks() {
                let job = Job {
                    mesh: m,
                    track: i,
                    chunk,
                    packed: Arc::clone(&mesh.packed),
                };
                if jobs.send(job).is_ok() {
                    count += 1;
                    self.reading += u64::from(mesh.packed.chunks[chunk as usize].words) * 4;
                }
            }
            mesh.tracks[i].waits = count;
        }
        missing
    }

    /// Puts what has arrived into the pool.
    fn take(&mut self, gpu: &Gpu, waits: bool) {
        let mut sent = 0;
        let mut spare = None;
        while (waits || sent < SENT)
            && let Some(done) = self.arrived.pop_front()
        {
            let mesh = &self.meshes[done.mesh];
            let size = mesh.packed.chunks[done.chunk as usize].words;
            self.reading -= u64::from(size) * 4;
            let is_given_up = mesh.tracks[done.track].rests > self.frame;
            let mut place = None;
            match &done.words {
                Some(words) if !is_given_up => {
                    sent += u64::from(size) * 4;
                    place = self.find(gpu, size, &mut spare);
                    if let Some(at) = place {
                        self.write(gpu, at, words);
                    }
                }
                Some(_) => {}
                None => log::warn!("a mesh that was kept is damaged"),
            }
            let is_damaged = done.words.is_none();
            let mesh = &mut self.meshes[done.mesh];
            let track = &mut mesh.tracks[done.track];
            track.waits -= 1;
            if let Some(at) = place {
                mesh.places[done.chunk as usize] = at;
            } else if is_damaged {
                track.rests = u64::MAX;
            } else {
                track.rests = track.rests.max(self.frame + REST);
            }
            if mesh.tracks[done.track].waits > 0 {
                continue;
            }
            let there = mesh.tracks[done.track].there;
            let stage = mesh.packed.stages_of(done.track)[there];
            if mesh.tracks[done.track].rests > self.frame {
                // A part of it is no use to anybody.
                mesh.drop(&mut self.room, &stage);
                continue;
            }
            mesh.tracks[done.track].there += 1;
            let table = mesh.head + mesh.packed.head.len() as u32;
            let entries: Vec<_> = stage
                .chunks()
                .map(|c| {
                    [
                        mesh.places[c as usize] + 1,
                        mesh.packed.chunks[c as usize].cells,
                    ]
                })
                .collect();
            let numbers: Vec<u32> = stage.chunks().collect();
            // Neighbours are sent together.
            let mut from = 0;
            for run in numbers.chunk_by(|a, b| a + 1 == *b) {
                let words = entries[from..from + run.len()].as_flattened();
                self.write(gpu, table + run[0] * 2, words);
                from += run.len();
            }
        }
    }

    /// Finds room, and gives up what was not needed for the longest time if there is none.
    fn find(
        &mut self,
        gpu: &Gpu,
        words: u32,
        spare: &mut Option<Vec<(u64, usize, usize)>>,
    ) -> Option<u32> {
        loop {
            if let Some(at) = self.room.take(words) {
                return Some(at);
            }
            if self.room.size < self.budget && self.grow(gpu, words, false) {
                continue;
            }
            if !self.give_up(spare) {
                return None;
            }
        }
    }

    /// Gives up the stage that was not needed for the longest time. `spare` is the list of all that
    /// can go, and is made when it is needed.
    fn give_up(&mut self, spare: &mut Option<Vec<(u64, usize, usize)>>) -> bool {
        let spare = spare.get_or_insert_with(|| {
            let mut all = Vec::new();
            for (m, mesh) in self.meshes.iter().enumerate() {
                for (i, track) in mesh.tracks.iter().enumerate() {
                    if mesh.can_drop(i) {
                        all.push((track.last, m, i));
                    }
                }
            }
            // The last one goes first.
            all.sort_unstable_by(|a, b| b.cmp(a));
            all
        });
        while let Some(&(_, m, i)) = spare.last() {
            let mesh = &mut self.meshes[m];
            if !mesh.can_drop(i) {
                spare.pop();
                continue;
            }
            mesh.tracks[i].there -= 1;
            let there = mesh.tracks[i].there;
            let stage = mesh.packed.stages_of(i)[there];
            mesh.drop(&mut self.room, &stage);
            mesh.tracks[i].target = mesh.tracks[i].target.min(there);
            mesh.tracks[i].floor = mesh.tracks[i].floor.max(mesh.goal(i, self.bias > 0.0));
            return true;
        }
        false
    }

    /// Moves the floors. Returns whether some are still on their way.
    fn ease(&mut self, gpu: &Gpu, seconds: f32) -> bool {
        let mut moves = false;
        let mut writes = Vec::new();
        for mesh in &mut self.meshes {
            let before: Vec<u32> = mesh.tracks.iter().map(|t| t.floor.to_bits()).collect();
            // Cells before the whole, which waits for them.
            for i in [CELLS, WHOLE].into_iter().chain(PIECES..mesh.tracks.len()) {
                let goal = mesh.goal(i, self.bias > 0.0);
                let track = &mut mesh.tracks[i];
                let Some(asked) = track.asked else {
                    track.floor = goal;
                    continue;
                };
                // Nobody sees a floor below what was asked for.
                let to = goal.max(asked);
                let now = track.floor.max(asked);
                let step = seconds * (4.0 + 1.5 * (now - to).abs());
                let next = if now < to {
                    (now + step).min(to)
                } else {
                    (now - step).max(to)
                };
                let is_there = next == to;
                track.floor = if is_there { goal } else { next };
                moves |= !is_there;
            }
            let after: Vec<u32> = mesh.tracks.iter().map(|t| t.floor.to_bits()).collect();
            if after != before {
                let floors = mesh.packed.head.len() + mesh.packed.chunks.len() * 2;
                writes.push((mesh.head + floors as u32, after));
            }
        }
        for (at, floors) in writes {
            self.write(gpu, at, &floors);
        }
        moves
    }
}

impl Mesh {
    /// How many stages of a track are needed for what was asked for.
    fn wanted(&self, track: usize, bias: f32) -> usize {
        let Some(asked) = self.tracks[track].asked else {
            return 0;
        };
        let stages = self.packed.stages_of(track);
        let until = |band: f32| {
            let fine = stages.iter().position(|s| s.floor <= band);
            fine.map_or(stages.len(), |i| i + 1)
        };
        let far = self.packed.bands()[0];
        let is_near = |t: &Track| t.asked.is_some_and(|band| band + bias < far);
        if track >= PIECES {
            // What is as coarse as the whole can be is a part of it.
            return if is_near(&self.tracks[track]) {
                until(asked + bias)
            } else {
                0
            };
        }
        if self.tracks[PIECES..].iter().any(is_near) {
            // Pieces are only drawn when all of the whole is there, and thick parts as fine as it.
            return until((asked + bias).min(far));
        }
        until(asked + bias)
    }

    /// The floor that a track should have.
    fn goal(&self, i: usize, is_full: bool) -> f32 {
        let track = &self.tracks[i];
        let stages = self.packed.stages_of(i);
        let far = self.packed.bands()[0];
        // Without enough room, what is finer than it should be can go at any time.
        let there = if is_full && track.asked.is_some() {
            track.there.min(track.target)
        } else {
            track.there
        };
        let goal = match there.checked_sub(1) {
            Some(last) => stages.get(last).map_or(NO_FLOOR, |s| s.floor),
            None if i >= PIECES => far,
            // There is nothing of it.
            None => NO_FLOOR,
        };
        let cells = &self.tracks[CELLS];
        let has_cells = !self.packed.stages_of(CELLS).is_empty();
        if i == WHOLE && has_cells && cells.floor > far + 0.01 {
            // A little above, which lets all of it be drawn as a whole.
            goal.max(far + 0.05)
        } else {
            goal
        }
    }

    /// Whether the last stage of a track can go without anybody seeing it.
    fn can_drop(&self, i: usize) -> bool {
        let track = &self.tracks[i];
        let least = if track.asked.is_some() {
            track.target.max(track.roots)
        } else {
            track.roots
        };
        if track.there <= least || track.waits > 0 {
            return false;
        }
        if i < PIECES
            && self.tracks[PIECES..]
                .iter()
                .any(|t| t.there + t.waits as usize > 0)
        {
            // Pieces need the whole and the thick parts.
            return false;
        }
        let below = track.there.checked_sub(2);
        let floor = match below {
            Some(below) => self.packed.stages_of(i)[below].floor,
            None => self.packed.bands()[0],
        };
        track.asked.is_none() || track.floor >= floor - 0.001
    }

    fn drop(&mut self, room: &mut Room, stage: &super::pack::Stage) {
        for chunk in stage.chunks() {
            let place = &mut self.places[chunk as usize];
            if *place != u32::MAX {
                room.give(*place, self.packed.chunks[chunk as usize].words);
                *place = u32::MAX;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_is_never_given_twice_and_comes_back() {
        let mut room = Room::default();
        room.grow(4096);
        let mut taken = Vec::new();
        let mut seed = 7_u32;
        for _ in 0..5000 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if seed >> 31 == 0 || taken.is_empty() {
                let words = seed >> 8 & 255 | 1;
                if let Some(at) = room.take(words) {
                    let end = at + words;
                    assert!(end <= room.size);
                    let apart = |(other, long): &(u32, u32)| end <= *other || other + long <= at;
                    assert!(taken.iter().all(apart));
                    taken.push((at, words));
                }
            } else {
                let (at, words) = taken.swap_remove(seed as usize % taken.len());
                room.give(at, words);
            }
        }
        for (at, words) in taken {
            room.give(at, words);
        }
        assert_eq!(room.used, 0);
        assert_eq!(room.gaps, BTreeMap::from([(0, 4096)]));
        room.grow(8192);
        assert_eq!(room.take(8192), Some(0));
    }
}
