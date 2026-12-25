//! The room in the air: where something that flies has room, and the search for a way through it.
//!
//! The air is cut into cells. Blocks of them are measured when a search comes there, and kept
//! until something in them changes. Most of the air is free, and then a block costs one question.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::Arc;

use ae_gem_physics::{Look, Physics};
use astra_engine::prelude::*;
use astra_engine::world::SECTOR_SIZE;

/// The side of a block, in cells.
const SIDE: i32 = 8;
/// A search counts what is left a bit more than what lies behind it. It finds its way with much
/// less work, and that is at most this much longer.
const HASTE: f32 = 1.25;

/// For whom the air is measured, and how finely.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Grain {
    /// Of the ball around it, in tenths of a metre.
    radius: u16,
    /// Cells are twice as wide for each of these.
    pub coarse: u8,
    layers: u32,
}

impl Grain {
    pub fn new(radius: f32, layers: u32) -> Self {
        Self {
            radius: (radius * 10.0 - 0.01).ceil().clamp(1.0, 1000.0) as u16,
            coarse: 0,
            layers,
        }
    }

    pub fn radius(self) -> f32 {
        f32::from(self.radius) / 10.0
    }

    pub fn cell(self) -> f32 {
        self.radius() * 1.5 * f32::from(1_u16 << self.coarse.min(12))
    }

    /// Coarse enough that a way of some metres is not more than so many cells.
    pub fn for_way(self, metres: f32, cells: f32) -> Self {
        let times = (metres / (self.cell() * cells)).max(1.0);
        Self {
            coarse: times.log2().ceil().min(8.0) as u8,
            ..self
        }
    }

    /// With cells that are half as wide.
    pub fn finer(self) -> Self {
        Self {
            coarse: self.coarse.saturating_sub(1),
            ..self
        }
    }

    fn look(self) -> Look {
        Look {
            layers: self.layers,
            only_still: true,
            ..Look::default()
        }
    }
}

/// A cell, counted from the middle of the world.
type Cell = [i32; 3];

fn along(sector: i32, local: f32, cell: f32) -> f64 {
    (f64::from(sector) * f64::from(SECTOR_SIZE) + f64::from(local)) / f64::from(cell)
}

fn cell_of(place: Position, cell: f32) -> Cell {
    [
        along(place.sector.x, place.local.x, cell).floor() as i32,
        along(0, place.local.y, cell).floor() as i32,
        along(place.sector.z, place.local.z, cell).floor() as i32,
    ]
}

/// The middle of a cell. It counts from a place near by, so that it is exact anywhere.
fn middle(near: Position, at: Cell, cell: f32) -> Position {
    let way = |at: i32, sector: i32, local: f32| {
        ((f64::from(at) + 0.5 - along(sector, local, cell)) * f64::from(cell)) as f32
    };
    let local = near.local;
    near + Vec3::new(
        way(at[0], near.sector.x, local.x),
        way(at[1], 0, local.y),
        way(at[2], near.sector.z, local.z),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct BlockId {
    grain: Grain,
    at: Cell,
}

/// Which cells of a block are free, a bit for each.
pub(crate) struct Block {
    free: [u64; 8],
    low: Position,
}

impl Block {
    fn make(physics: &Physics, id: BlockId, near: Position) -> Self {
        let cell = id.grain.cell();
        let corner = middle(near, id.at.map(|v| v * SIDE), cell) + Vec3::splat(cell * -0.5);
        let mut block = Self {
            free: [0; 8],
            low: corner,
        };
        block.fill(physics, id.grain, [0; 3], SIDE);
        block
    }

    /// Asks for a cube of cells at once, and only for its eighths if something is in it.
    fn fill(&mut self, physics: &Physics, grain: Grain, from: Cell, side: i32) {
        let cell = grain.cell();
        let half = side as f32 * 0.5;
        let place = self.low + Vec3::from(from.map(|v| (v as f32 + half) * cell));
        // Between two cells that are free, there is room everywhere on the way. A coarse cell
        // counts as free if its middle is, as ways are tested with a ball anyhow.
        let around = if side == 1 {
            0.2 * grain.radius()
        } else {
            half * cell * 3_f32.sqrt()
        };
        let radius = grain.radius() + around;
        let low = place + Vec3::Y * -radius;
        if physics.has_room(low, radius, radius * 2.0, &grain.look()) {
            for z in from[2]..from[2] + side {
                for y in from[1]..from[1] + side {
                    let row = ((1_u64 << side) - 1) << from[0];
                    self.free[z as usize] |= row << (y * SIDE);
                }
            }
            return;
        }
        if side > 1 {
            let half = side / 2;
            for i in 0..8 {
                let next = [i & 1, i >> 1 & 1, i >> 2].map(|v| v * half);
                let next = [0, 1, 2].map(|axis| from[axis] + next[axis]);
                self.fill(physics, grain, next, half);
            }
        }
    }

    fn is_free(&self, cell: Cell) -> bool {
        let [x, y, z] = cell.map(|v| v.rem_euclid(SIDE));
        self.free[z as usize] >> (y * SIDE + x) & 1 == 1
    }
}

/// All that is known about the air.
#[derive(Resource, Default)]
pub(crate) struct Air(HashMap<BlockId, Arc<Block>>);

/// With more blocks than this, all are forgotten. They come back where somebody flies.
const BLOCKS: usize = 65_536;

impl Air {
    /// Forgets what is around a box, as something has changed there.
    pub fn forget(&mut self, [low, high]: [Position; 2]) {
        self.0.retain(|id, block| {
            let side = id.grain.cell() * SIDE as f32;
            let more = id.grain.radius() * 1.3;
            let (from, to) = (low - block.low, high - block.low);
            let is_apart = from.max_element() > side + more || to.min_element() < -more;
            is_apart || !(from.cmplt(Vec3::splat(side + more)) & to.cmpgt(Vec3::splat(-more))).all()
        });
    }

    pub fn keep(&mut self, new: Vec<(BlockId, Arc<Block>)>) {
        if self.0.len() + new.len() > BLOCKS {
            self.0.clear();
        }
        self.0.extend(new);
    }
}

struct Node {
    far: f32,
    /// Where it comes from, as a number from 0 to 26.
    from: u8,
    is_closed: bool,
}

pub(crate) enum Found {
    /// The places from the first corner to the goal.
    Way(Vec<Position>),
    No,
}

/// One half of a search.
struct Half {
    first: Cell,
    nodes: HashMap<Cell, Node>,
    open: BinaryHeap<Reverse<(u32, u32, Cell)>>,
}

impl Half {
    fn new(first: Cell) -> Self {
        let node = Node {
            far: 0.0,
            from: HERE,
            is_closed: false,
        };
        Self {
            first,
            nodes: HashMap::from([(first, node)]),
            open: BinaryHeap::from([Reverse((0, 0, first))]),
        }
    }

    /// The cells from one back to where this half began.
    fn back(&self, from: Cell) -> Vec<Cell> {
        let mut way = vec![from];
        let mut at = from;
        while at != self.first {
            let Some(node) = self.nodes.get(&at).filter(|node| node.from != HERE) else {
                break;
            };
            at = plus(at, step(26 - node.from));
            way.push(at);
        }
        way
    }
}

/// A search for a way, which goes on over some ticks. It begins at both ends and ends where the
/// halves meet. So a room with one small window is left as quickly as it is entered, and one
/// without any is known as soon as all of it was looked at.
pub(crate) struct Quest {
    start: Position,
    goal: Position,
    grain: Grain,
    halves: [Half; 2],
    turn: usize,
    count: u32,
    /// Blocks that it has measured, for all.
    pub new: Vec<(BlockId, Arc<Block>)>,
    recent: Option<(BlockId, Arc<Block>)>,
}

/// A search that has looked at this many cells ends. With coarse cells it is a sixth of that, as
/// finer ones come after them.
const MOST: u32 = 24_000;
/// The step that leads nowhere.
const HERE: u8 = 13;

fn step(i: u8) -> Cell {
    let i = i32::from(i);
    [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1]
}

fn plus(a: Cell, b: Cell) -> Cell {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

impl Quest {
    pub fn new(start: Position, goal: Position, grain: Grain) -> Self {
        let cell = grain.cell();
        let halves = [start, goal].map(|place| Half::new(cell_of(place, cell)));
        Self {
            start,
            goal,
            grain,
            halves,
            turn: 0,
            count: 0,
            new: vec![],
            recent: None,
        }
    }

    /// Where it begins and ends.
    pub fn ends(&self) -> (Position, Position) {
        (self.start, self.goal)
    }

    pub fn grain(&self) -> Grain {
        self.grain
    }

    fn is_free(&mut self, physics: &Physics, air: &Air, cell: Cell) -> bool {
        // It is where it is, and wants to go where it wants.
        if self.halves.iter().any(|half| half.first == cell) {
            return true;
        }
        let id = BlockId {
            grain: self.grain,
            at: cell.map(|v| v.div_euclid(SIDE)),
        };
        if let Some((_, block)) = self.recent.as_ref().filter(|(recent, _)| *recent == id) {
            return block.is_free(cell);
        }
        let known = air.0.get(&id);
        let known = known.or_else(|| self.new.iter().find(|(own, _)| *own == id).map(|(_, b)| b));
        let block = known.cloned().unwrap_or_else(|| {
            let block = Arc::new(Block::make(physics, id, self.start));
            self.new.push((id, Arc::clone(&block)));
            block
        });
        let is_free = block.is_free(cell);
        self.recent = Some((id, block));
        is_free
    }

    /// Looks at some more cells. Nothing as long as it is not over.
    pub fn work(&mut self, physics: &Physics, air: &Air, budget: u32) -> Option<Found> {
        if self.halves[0].first == self.halves[1].first {
            return Some(Found::Way(vec![self.goal]));
        }
        for _ in 0..budget {
            self.turn = 1 - self.turn;
            let turn = self.turn;
            let Some(Reverse((_, _, at))) = self.halves[turn].open.pop() else {
                return Some(Found::No);
            };
            let node = self.halves[turn].nodes.get_mut(&at);
            let Some(node) = node.filter(|node| !node.is_closed) else {
                continue;
            };
            node.is_closed = true;
            let far = node.far;
            if self.halves[1 - turn].nodes.contains_key(&at) {
                return Some(Found::Way(self.way(at)));
            }
            self.count += 1;
            let most = if self.grain.coarse > 0 {
                MOST / 6
            } else {
                MOST
            };
            if self.count > most {
                return Some(Found::No);
            }
            for i in 0..27 {
                let known = |half: &Half, cell| half.nodes.get(&cell).map(|n| (n.is_closed, n.far));
                let way = step(i);
                let next = plus(at, way);
                let old = known(&self.halves[turn], next);
                if i == HERE || old.is_some_and(|(is_closed, _)| is_closed) {
                    continue;
                }
                let long: i32 = way.iter().map(|v| v.abs()).sum();
                let new = far + (long as f32).sqrt();
                if old.is_some_and(|(_, old)| old <= new) || !self.leads(physics, air, at, way) {
                    continue;
                }
                let node = Node {
                    far: new,
                    from: i,
                    is_closed: false,
                };
                let goal = self.halves[1 - turn].first;
                let left = [0, 1, 2].map(|axis| (goal[axis] - next[axis]) as f32);
                let guess = new + Vec3::from(left).length() * HASTE;
                // Among those that are as good, the one that has come further.
                let order = u32::MAX - new.to_bits();
                let half = &mut self.halves[turn];
                half.nodes.insert(next, node);
                half.open.push(Reverse((guess.to_bits(), order, next)));
            }
        }
        None
    }

    /// Whether one can go a step, and not only across the corner of something.
    fn leads(&mut self, physics: &Physics, air: &Air, at: Cell, way: Cell) -> bool {
        if !self.is_free(physics, air, plus(at, way)) {
            return false;
        }
        let sides = [[way[0], 0, 0], [0, way[1], 0], [0, 0, way[2]]];
        let sides = sides
            .iter()
            .filter(|side| **side != [0; 3] && **side != way);
        sides
            .into_iter()
            .all(|side| self.is_free(physics, air, plus(at, *side)))
    }

    /// The way through a cell that both halves have reached.
    fn way(&self, meets: Cell) -> Vec<Position> {
        let mut cells = self.halves[0].back(meets);
        cells.reverse();
        cells.extend(self.halves[1].back(meets).into_iter().skip(1));
        // Both ends are exact and not only the middle of a cell.
        let inner = cells.get(1..cells.len().saturating_sub(1));
        let inner = inner.unwrap_or_default().iter();
        let mut way: Vec<_> = inner
            .map(|cell| middle(self.start, *cell, self.grain.cell()))
            .collect();
        way.push(self.goal);
        way
    }
}
