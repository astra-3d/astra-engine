//! The way to one place, for everybody who goes there.
//!
//! The search runs from the goal to those who ask, from gate to gate. It keeps what it knows, so
//! the next one who asks mostly gets an answer at once. In the tiles where somebody walks, each
//! cell then has an arrow.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use astra_engine::prelude::*;

use crate::tile::{Door, Field, Gate, LINK, NONE, SIDE, Size, Tile, TileId, WAYS};

/// Ways that are this much longer than the best one so far are not looked at, in metres.
const SLACK: f32 = 4.0;
/// More gates are not looked at for one goal.
const MOST: usize = 200_000;

/// How much lower the ground beside a goal on a small thing can be, and how far away, in metres.
pub(crate) const BESIDE: f32 = 1.45;
/// A floor that has less room than this can be the top of a thing, in square metres.
const SMALL: f32 = 3.0;

/// The arrows of a tile take about as long as this many gates.
const ARROWS: usize = 50;

/// Where somebody stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Spot {
    pub tile: TileId,
    pub floor: u16,
}

/// All tiles that are known.
#[derive(Default)]
pub(crate) struct Tiles(pub HashMap<TileId, Arc<Tile>>);

pub(crate) enum Found {
    Spot(Spot),
    /// This tile has to be made first.
    Missing(TileId),
    Nothing,
}

impl Tiles {
    pub fn get(&self, id: TileId) -> Option<&Tile> {
        self.0.get(&id).map(|tile| &**tile)
    }

    pub fn place(&self, spot: Spot) -> Option<Position> {
        let floor = self.get(spot.tile)?.floors.get(usize::from(spot.floor))?;
        Some(spot.tile.corner() + floor.at)
    }

    pub fn piece(&self, spot: Spot) -> Option<u16> {
        let floor = self.get(spot.tile)?.floors.get(usize::from(spot.floor))?;
        Some(floor.piece)
    }

    /// The floor beside one, also in the next tile.
    pub fn next(&self, spot: Spot, way: usize) -> Result<Spot, Option<TileId>> {
        let tile = self.get(spot.tile).ok_or(Some(spot.tile))?;
        if usize::from(spot.floor) >= tile.floors.len() {
            return Err(None);
        }
        let (id, cell, layer) = tile.leads(spot.tile, spot.floor, way).ok_or(None)?;
        let next = if id == spot.tile {
            tile
        } else {
            self.get(id).ok_or(Some(id))?
        };
        let mut floors = next.floors_at(cell);
        let floor = floors.nth(usize::from(layer)).ok_or(None)?;
        Ok(Spot { tile: id, floor })
    }

    /// The floor under some feet, or the nearest one up to some cells away. It can be a little
    /// above, and `below` metres under them.
    pub fn find(&self, size: Size, feet: Position, cells: i32, below: f32) -> Found {
        self.find_only(size, feet, cells, below, |_| true)
    }

    fn find_only(
        &self,
        size: Size,
        feet: Position,
        cells: i32,
        below: f32,
        is_good: impl Fn(Spot) -> bool,
    ) -> Found {
        let (id, [x, z]) = size.at(feet);
        let local = feet - id.corner();
        let above = size.step() + 0.5;
        let mut best: Option<(f32, Spot)> = None;
        for ring in 0..=cells {
            for dz in -ring..=ring {
                for dx in -ring..=ring {
                    if dx.abs().max(dz.abs()) != ring {
                        continue;
                    }
                    let (tile, cell) = id.reach([x + dx, z + dz]);
                    let Some(there) = self.get(tile) else {
                        return Found::Missing(tile);
                    };
                    let aside = tile.corner() - id.corner();
                    for floor in there.floors_at(cell) {
                        let way = there.floor(floor).at + aside - local;
                        if way.y > above || way.y < -below {
                            continue;
                        }
                        let far = way.length_squared();
                        let spot = Spot { tile, floor };
                        if best.is_none_or(|(least, _)| far < least) && is_good(spot) {
                            best = Some((far, spot));
                        }
                    }
                }
            }
            if let Some((_, spot)) = best {
                return Found::Spot(spot);
            }
        }
        Found::Nothing
    }

    /// The ground beside a small floor that is higher or lower than all around it, such as the top
    /// of a pedestal or of a chest.
    fn beside(&self, size: Size, spot: Spot, feet: Position) -> Found {
        let is_small = |spot: Spot| {
            let tile = self.get(spot.tile);
            tile.is_none_or(|tile| {
                let piece = tile.floor(spot.floor).piece;
                let is_passage = |gate: &Gate| gate.link.is_some() && gate.piece == piece;
                let own = tile.floors.iter().filter(|floor| floor.piece == piece);
                own.count() as f32 * size.cell().powi(2) < SMALL
                    && !tile.gates.iter().any(is_passage)
            })
        };
        let Some(top) = self.place(spot).filter(|_| is_small(spot)) else {
            return Found::Nothing;
        };
        let cells = (BESIDE / size.cell()).ceil() as i32;
        self.find_only(size, feet, cells, BESIDE, |spot| {
            let place = self.place(spot);
            place.is_some_and(|place| (place - top).y.abs() > size.step()) && !is_small(spot)
        })
    }

    /// Whether one can go straight from a spot to a place, on level or sloped ground.
    pub fn is_clear(&self, from: Spot, to: Position, most: usize) -> bool {
        let Some(start) = self.place(from) else {
            return false;
        };
        let cell = from.tile.size.cell();
        let corner = from.tile.corner();
        let (a, b) = (start - corner, to - corner);
        let way = b - a;
        let goal = [b.x, b.z].map(|v| (v / cell).floor() as i32);
        let mut at = [a.x, a.z].map(|v| (v / cell).floor() as i32);
        let steps = goal[0].abs_diff(at[0]) + goal[1].abs_diff(at[1]);
        if steps as usize > most {
            return false;
        }
        // When the line meets the next edge along x and along z.
        let meets = |from: f32, way: f32, cell_at: i32| {
            if way.abs() < 1e-6 {
                return (f32::INFINITY, f32::INFINITY);
            }
            let edge = if way > 0.0 { cell_at + 1 } else { cell_at } as f32 * cell;
            ((edge - from) / way, cell / way.abs())
        };
        let (mut next_x, every_x) = meets(a.x, way.x, at[0]);
        let (mut next_z, every_z) = meets(a.z, way.z, at[1]);
        let mut spot = from;
        let cost = self
            .get(from.tile)
            .map_or(1.0, |t| t.floor(from.floor).cost);
        while at != goal {
            let is_x = if at[0] == goal[0] {
                false
            } else {
                at[1] == goal[1] || next_x < next_z
            };
            let step = if is_x {
                next_x += every_x;
                if way.x > 0.0 { 0 } else { 2 }
            } else {
                next_z += every_z;
                if way.z > 0.0 { 1 } else { 3 }
            };
            at = [at[0] + WAYS[step][0], at[1] + WAYS[step][1]];
            let Ok(next) = self.next(spot, step) else {
                return false;
            };
            spot = next;
            let Some(floor) = self.get(spot.tile).map(|t| t.floor(spot.floor)) else {
                return false;
            };
            // Into something worse, only the arrows know the best way.
            if (floor.is_moved && at != goal) || floor.cost > cost {
                return false;
            }
        }
        self.place(spot).is_some_and(|p| (p - to).y.abs() < 1.5)
    }
}

struct Node {
    tile: TileId,
    gate: u16,
    /// Seen from the goal.
    at: Vec3,
    /// To the goal.
    far: f32,
    is_closed: bool,
    /// The way goes on in the next tile, through this one.
    crosses: Option<u32>,
}

/// Somebody who wants to know the way: from which piece of which tile, and where, seen from the
/// goal.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ask {
    pub tile: TileId,
    pub piece: u16,
    pub place: Position,
}

pub(crate) struct Goal {
    /// Where somebody wants to go.
    pub wanted: Position,
    size: Size,
    spot: Option<(Spot, Position, u16)>,
    /// The ground beside it with its piece, if it is on something onto which nobody can walk.
    beside: Option<(Spot, u16)>,
    /// It is nowhere near a floor.
    is_nowhere: bool,
    nodes: Vec<Node>,
    /// Where the nodes of a tile begin. There is one for each of its gates.
    first: HashMap<TileId, u32>,
    open: BinaryHeap<Reverse<(u32, u32)>>,
    closed: usize,
    aim: Vec3,
    pub asks: Vec<Ask>,
    /// What is known: the arrows, or that there is no way.
    answers: HashMap<(TileId, u16), Option<Arc<Field>>>,
    /// The last tick in which somebody needed it.
    pub used: AtomicU64,
}

impl Goal {
    pub fn new(wanted: Position, size: Size, tick: u64) -> Self {
        Self {
            wanted,
            size,
            spot: None,
            beside: None,
            is_nowhere: false,
            nodes: Vec::new(),
            first: HashMap::new(),
            open: BinaryHeap::new(),
            closed: 0,
            aim: Vec3::ZERO,
            asks: Vec::new(),
            answers: HashMap::new(),
            used: AtomicU64::new(tick),
        }
    }

    /// Whether what it knows depends on a tile.
    pub fn knows(&self, tile: TileId) -> bool {
        self.first.contains_key(&tile)
            || self.spot.is_none()
            || self.ends().any(|(spot, _)| spot.tile == tile)
    }

    /// Where the way can end, with the piece of each.
    fn ends(&self) -> impl Iterator<Item = (Spot, u16)> + use<> {
        let own = self.spot.map(|(spot, _, piece)| (spot, piece));
        own.into_iter().chain(self.beside)
    }

    /// The arrows of a piece of a tile. Nothing if nobody has asked yet, and nothing in it if
    /// there is no way.
    pub fn answer(&self, tile: TileId, piece: u16, tick: u64) -> Option<Option<&Field>> {
        if self.used.load(Ordering::Relaxed) != tick {
            self.used.store(tick, Ordering::Relaxed);
        }
        if self.is_nowhere {
            return Some(None);
        }
        self.answers.get(&(tile, piece)).map(Option::as_deref)
    }

    fn nodes_of(&mut self, tiles: &Tiles, id: TileId) -> Option<u32> {
        if let Some(first) = self.first.get(&id) {
            return Some(*first);
        }
        let tile = tiles.get(id)?;
        let (_, goal, _) = self.spot?;
        let first = self.nodes.len() as u32;
        let corner = id.corner() - goal;
        self.nodes
            .extend((tile.gates.iter().enumerate()).map(|(i, gate)| Node {
                tile: id,
                gate: i as u16,
                at: corner + tile.floor(gate.middle).at,
                far: f32::INFINITY,
                is_closed: false,
                crosses: None,
            }));
        self.first.insert(id, first);
        Some(first)
    }

    fn reach(&mut self, node: u32, far: f32, crosses: Option<u32>) {
        let one = &mut self.nodes[node as usize];
        if !one.is_closed && far < one.far {
            one.far = far;
            one.crosses = crosses;
            let guess = far + one.at.distance(self.aim);
            self.open.push(Reverse((guess.to_bits(), node)));
        }
    }

    /// Lets the search go on towards somebody else. What is closed stays right.
    fn turn_to(&mut self, aim: Vec3) {
        if aim == self.aim {
            return;
        }
        self.aim = aim;
        let nodes = &self.nodes;
        let mut all = std::mem::take(&mut self.open).into_vec();
        all.retain(|Reverse((_, i))| !nodes[*i as usize].is_closed);
        for Reverse((guess, i)) in &mut all {
            let node = &nodes[*i as usize];
            *guess = (node.far + node.at.distance(aim)).to_bits();
        }
        self.open = all.into();
    }

    /// Looks for the goal itself. False if a tile is missing.
    fn begin(&mut self, tiles: &Tiles, missing: &mut Vec<TileId>) -> bool {
        if self.spot.is_some() || self.is_nowhere {
            return true;
        }
        let spot = match tiles.find(self.size, self.wanted, 4, 4.0) {
            Found::Spot(spot) => spot,
            Found::Missing(tile) => {
                missing.push(tile);
                return false;
            }
            Found::Nothing => {
                self.is_nowhere = true;
                return true;
            }
        };
        let (Some(place), Some(tile)) = (tiles.place(spot), tiles.get(spot.tile)) else {
            return true;
        };
        let piece = tile.floor(spot.floor).piece;
        self.beside = match tiles.beside(self.size, spot, self.wanted) {
            Found::Spot(spot) => tiles.piece(spot).map(|piece| (spot, piece)),
            Found::Missing(tile) => {
                missing.push(tile);
                return false;
            }
            Found::Nothing => None,
        };
        self.spot = Some((spot, place, piece));
        for (spot, _) in self.ends() {
            let Some(tile) = tiles.get(spot.tile) else {
                continue;
            };
            let field = tile.field(&[(spot.floor, 0.0, NONE)], self.size.cell());
            if let Some(first) = self.nodes_of(tiles, spot.tile) {
                for (i, gate) in tile.gates.iter().enumerate() {
                    let far = field.far[usize::from(gate.middle)];
                    if far.is_finite() {
                        self.reach(first + i as u32, far, None);
                    }
                }
            }
        }
        true
    }

    /// Works on what was asked, and takes the gates that it looks at from the budget. Tells which tiles it needs.
    pub fn work(&mut self, tiles: &Tiles, budget: &mut usize, missing: &mut Vec<TileId>) {
        if *budget == 0 || !self.begin(tiles, missing) {
            return;
        }
        while let Some(ask) = self.asks.last().copied() {
            if self.is_nowhere || self.answers.contains_key(&(ask.tile, ask.piece)) {
                self.asks.pop();
                continue;
            }
            let Some(found) = self.search(tiles, ask, budget, missing) else {
                return;
            };
            let field = found.then(|| self.arrows(tiles, ask.tile)).flatten();
            self.answers
                .insert((ask.tile, ask.piece), field.map(Arc::new));
            self.asks.pop();
            *budget = budget.saturating_sub(ARROWS);
            if *budget == 0 {
                return;
            }
        }
    }

    /// Whether there is a way, or nothing if it takes longer.
    fn search(
        &mut self,
        tiles: &Tiles,
        ask: Ask,
        budget: &mut usize,
        missing: &mut Vec<TileId>,
    ) -> Option<bool> {
        let (_, goal, _) = self.spot?;
        let Some(tile) = tiles.get(ask.tile) else {
            missing.push(ask.tile);
            return None;
        };
        let is_end = |(spot, piece): (Spot, u16)| spot.tile == ask.tile && piece == ask.piece;
        if self.ends().any(is_end) {
            return Some(true);
        }
        let first = self.nodes_of(tiles, ask.tile)?;
        let aim = ask.place - goal;
        self.turn_to(aim);
        // The best way from the piece of whoever asks, as far as it is known.
        let best = |goal: &Self| {
            let gates = tile.gates.iter().zip(&goal.nodes[first as usize..]);
            let gates = gates.filter(|(gate, node)| gate.piece == ask.piece && node.is_closed);
            let far = gates.map(|(_, node)| node.far + node.at.distance(aim));
            far.fold(f32::INFINITY, f32::min)
        };
        let mut least = best(self);
        loop {
            let Some(Reverse((guess, at))) = self.open.peek().copied() else {
                return Some(least.is_finite());
            };
            if f32::from_bits(guess) > least + SLACK {
                return Some(true);
            }
            if self.nodes[at as usize].is_closed {
                self.open.pop();
                continue;
            }
            if self.closed > MOST {
                return Some(least.is_finite());
            }
            if *budget == 0 || !self.close(tiles, at, missing) {
                return None;
            }
            *budget -= 1;
            if self.nodes[at as usize].tile == ask.tile {
                least = best(self);
            }
        }
    }

    /// Goes on from a gate, into its tile and into the next one. False if that is missing.
    fn close(&mut self, tiles: &Tiles, at: u32, missing: &mut Vec<TileId>) -> bool {
        let Node {
            tile: id,
            gate,
            far,
            at: place,
            ..
        } = self.nodes[at as usize];
        let Some(tile) = tiles.get(id) else {
            missing.push(id);
            return false;
        };
        let own = &tile.gates[usize::from(gate)];
        if let Some(door) = own.link {
            return self.close_link(tiles, at, tile, &door, missing);
        }
        let next_id = id.beside(WAYS[own.way][0], WAYS[own.way][1]);
        let Some(next) = tiles.get(next_id) else {
            missing.push(next_id);
            // Those around are probably needed soon.
            for [x, z] in &WAYS[..4] {
                let around = next_id.beside(*x, *z);
                if tiles.get(around).is_none() {
                    missing.push(around);
                }
            }
            return false;
        };
        self.open.pop();
        self.nodes[at as usize].is_closed = true;
        self.closed += 1;
        self.spread(tiles, tile, at);
        if let Some(first) = self.nodes_of(tiles, next_id) {
            for (i, other) in next.gates.iter().enumerate() {
                if other.way == own.way ^ 2 && meets(tile, id, own.way, &own.floors, next, other) {
                    let there = self.nodes[first as usize + i].at;
                    let way = there.distance(place) * tile.floor(own.middle).cost;
                    self.reach(first + i as u32, far + way, Some(at));
                }
            }
        }
        true
    }

    /// From a gate to all others in its tile.
    fn spread(&mut self, tiles: &Tiles, tile: &Tile, at: u32) {
        let Node {
            tile: id,
            gate,
            far,
            ..
        } = self.nodes[at as usize];
        let piece = tile.gates[usize::from(gate)].piece;
        if let Some(first) = self.nodes_of(tiles, id) {
            for (i, other) in tile.gates.iter().enumerate() {
                let way = tile.between(usize::from(gate), i);
                if other.piece == piece && way.is_finite() {
                    self.reach(first + i as u32, far + way, None);
                }
            }
        }
    }

    /// Goes on from an end of a passage. From where it leads out, that is to where it begins.
    fn close_link(
        &mut self,
        tiles: &Tiles,
        at: u32,
        tile: &Tile,
        door: &Door,
        missing: &mut Vec<TileId>,
    ) -> bool {
        let ends = if door.is_start {
            vec![]
        } else {
            self.size.ends(door.link.from)
        };
        let before = missing.len();
        missing.extend(ends.iter().filter(|id| tiles.get(**id).is_none()));
        if missing.len() > before {
            return false;
        }
        self.open.pop();
        self.nodes[at as usize].is_closed = true;
        self.closed += 1;
        self.spread(tiles, tile, at);
        let far = self.nodes[at as usize].far;
        for id in ends {
            let (Some(there), Some(first)) = (tiles.get(id), self.nodes_of(tiles, id)) else {
                continue;
            };
            for (i, _, link) in there.starts() {
                if link.is_same(&door.link) {
                    self.reach(first + i as u32, far + link.cost, Some(at));
                }
            }
        }
        true
    }

    /// The arrows of a tile, from all that is known about its gates.
    fn arrows(&self, tiles: &Tiles, id: TileId) -> Option<Field> {
        let tile = tiles.get(id)?;
        let (_, goal, _) = self.spot?;
        let corner = id.corner() - goal;
        let mut seeds = Vec::with_capacity(SIDE * 4);
        let ends = self.ends().filter(|(spot, _)| spot.tile == id);
        seeds.extend(ends.map(|(spot, _)| (spot.floor, 0.0, NONE)));
        let first = self
            .first
            .get(&id)
            .map_or(self.nodes.len(), |i| *i as usize);
        for (way, (i, gate, link)) in tile.starts().enumerate() {
            let crosses = self.nodes.get(first + i).and_then(|node| node.crosses);
            if let Some(next) = crosses {
                let far = self.nodes[next as usize].far + link.cost;
                seeds.push((gate.middle, far, LINK + way as u8));
            }
        }
        for (gate, node) in tile.gates.iter().zip(&self.nodes[first..]) {
            if gate.link.is_some() {
                continue;
            }
            let Some(next) = node.crosses.map(|i| &self.nodes[i as usize]) else {
                continue;
            };
            let there = tiles.get(next.tile)?;
            let other = &there.gates[usize::from(next.gate)];
            for floor in &gate.floors {
                if meets(tile, id, gate.way, &[*floor], there, other) {
                    let floor_at = tile.floor(*floor);
                    let way = (corner + floor_at.at).distance(next.at) * floor_at.cost;
                    seeds.push((*floor, next.far + way, gate.way as u8));
                }
            }
        }
        Some(tile.field(&seeds, self.size.cell()))
    }
}

/// Whether one of some floors at the edge of a tile leads to a gate of the next one.
fn meets(tile: &Tile, id: TileId, way: usize, floors: &[u16], next: &Tile, gate: &Gate) -> bool {
    floors.iter().any(|floor| {
        let there = tile.leads(id, *floor, way);
        there.is_some_and(|(_, cell, layer)| {
            let floor = next.floors_at(cell).nth(usize::from(layer));
            floor.is_some_and(|f| gate.floors.contains(&f))
        })
    })
}
