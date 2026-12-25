//! A square piece of the world, cut into cells: where somebody can stand, and from where to where
//! they can go.

#[path = "leap.rs"]
mod leap;

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use ae_gem_physics::{Look, Physics};
use astra_engine::prelude::*;
use astra_engine::world::SECTOR_SIZE;

use crate::Paths;
use crate::mark::{CAREFUL, Link, Zone};
pub(crate) use leap::HOP;

/// Cells along a side of a tile.
pub(crate) const SIDE: usize = 32;
/// With one more on each side, to know what the cells at the edge lead to.
const WIDE: usize = SIDE + 2;
/// Floors above each other in one cell.
const LAYERS: usize = 6;
/// Cells at the edge that are one gate to the next tile.
const GATE: usize = 8;
/// Nothing is higher or lower than this, in metres.
const HIGH: f32 = 8192.0;
/// Ways from here on are passages: the first, the second and so on of a tile.
pub(crate) const LINK: u8 = 8;
/// No floor, or no way.
pub(crate) const NONE: u8 = u8::MAX;
/// What it costs more to walk along a wall, so that nobody scrapes it without need.
const TIGHT: f32 = 1.4;

/// The ways to the cells around: along x and z first, and then across. The way back is `way ^ 2`.
pub(crate) const WAYS: [[i32; 2]; 8] = [
    [1, 0],
    [0, 1],
    [-1, 0],
    [0, -1],
    [1, 1],
    [-1, 1],
    [-1, -1],
    [1, -1],
];

/// For whom a tile is. Everybody with the same size shares it. Lengths are in centimetres.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Size {
    pub radius: u16,
    pub height: u16,
    pub step: u16,
    /// In degrees.
    pub slope: u16,
    pub layers: u32,
    /// What it can do on the way, as bits.
    pub skills: u8,
    /// How far and how high it jumps, and how deep it drops where nobody has marked it, in
    /// decimetres.
    pub leap: [u8; 3],
}

impl Size {
    /// The side of a cell, in metres. Whole numbers of them fit into a sector.
    pub fn cell(self) -> f32 {
        match self.radius {
            0..30 => 0.25,
            30..60 => 0.5,
            60..120 => 1.0,
            _ => 2.0,
        }
    }

    pub fn tile(self) -> f32 {
        self.cell() * SIDE as f32
    }

    pub fn radius(self) -> f32 {
        f32::from(self.radius) / 100.0
    }

    pub fn step(self) -> f32 {
        f32::from(self.step) / 100.0
    }

    /// How far around a tile it looks for the other end of a jump, in metres.
    pub fn leaps(self) -> f32 {
        let [far, _, deep] = self.leap.map(|v| f32::from(v) / 10.0);
        far.max(if deep > 0.0 { 1.6 } else { 0.0 })
    }

    fn look(self) -> Look {
        Look {
            layers: self.layers,
            only_still: true,
            ..Look::default()
        }
    }

    /// The tiles in which an end of a passage may have its floor. It can be at an edge.
    pub fn ends(self, place: Position) -> Vec<TileId> {
        let mut found = Vec::with_capacity(4);
        for [x, z] in &WAYS[4..] {
            let aside = Vec3::new(*x as f32, 0.0, *z as f32) * self.cell() * 1.6;
            let (id, _) = self.at(place + aside);
            if !found.contains(&id) {
                found.push(id);
            }
        }
        found
    }

    /// The tile and the cell in it at a place.
    pub fn at(self, place: Position) -> (TileId, [i32; 2]) {
        let cells = (SECTOR_SIZE / self.cell()) as i64;
        let side = SIDE as i64;
        let along = |sector: i32, local: f32| {
            let cell = ((local + SECTOR_SIZE / 2.0) / self.cell()).floor() as i64;
            let cell = i64::from(sector) * cells + cell;
            (cell.div_euclid(side) as i32, cell.rem_euclid(side) as i32)
        };
        let (x, in_x) = along(place.sector.x, place.local.x);
        let (z, in_z) = along(place.sector.z, place.local.z);
        (TileId { size: self, x, z }, [in_x, in_z])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TileId {
    pub size: Size,
    pub x: i32,
    pub z: i32,
}

impl TileId {
    /// The corner with the lowest x and z, at height 0.
    pub fn corner(self) -> Position {
        let tiles = (SECTOR_SIZE / self.size.tile()) as i32;
        let along = |v: i32| {
            let local = v.rem_euclid(tiles) as f32 * self.size.tile() - SECTOR_SIZE / 2.0;
            (v.div_euclid(tiles), local)
        };
        let ((x, in_x), (z, in_z)) = (along(self.x), along(self.z));
        Position::new(Sector::new(x, z), Vec3::new(in_x, 0.0, in_z))
    }

    pub fn beside(self, x: i32, z: i32) -> Self {
        Self {
            x: self.x.wrapping_add(x),
            z: self.z.wrapping_add(z),
            ..self
        }
    }

    /// The tile and the cell in it, for a cell that may be outside of this one.
    pub fn reach(self, [x, z]: [i32; 2]) -> (Self, [i32; 2]) {
        let side = SIDE as i32;
        let id = self.beside(x.div_euclid(side), z.div_euclid(side));
        (id, [x.rem_euclid(side), z.rem_euclid(side)])
    }
}

/// Somewhere to stand.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Floor {
    /// Seen from the corner of the tile. Not always the middle of the cell, but where there is
    /// room.
    pub at: Vec3,
    pub cell: [u8; 2],
    /// For each way the layer in the next cell to which it leads, or [`NONE`].
    pub links: [u8; 8],
    /// Which of the pieces that hang together within the tile it is in.
    pub piece: u16,
    /// How much longer a metre here seems.
    pub cost: f32,
    /// Next to something.
    pub is_tight: bool,
    /// There is no room in the middle of its cell.
    pub is_moved: bool,
}

/// Cells beside each other through which one gets to the next tile.
#[derive(Debug)]
pub(crate) struct Gate {
    /// The way out, or [`usize::MAX`] for an end of a passage.
    pub way: usize,
    /// The passage that begins or ends here.
    pub link: Option<Door>,
    pub floors: Vec<u16>,
    /// The one that stands for all.
    pub middle: u16,
    pub piece: u16,
}

/// An end of a passage.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Door {
    pub link: Link,
    /// The way goes in here, and not out.
    pub is_start: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Tile {
    pub floors: Vec<Floor>,
    /// Where the floors of each cell begin. One more than there are cells.
    first: Vec<u16>,
    pub gates: Vec<Gate>,
    /// How far it is from each gate to each other.
    far: Vec<f32>,
}

/// A floor while its tile is made.
#[derive(Clone, Copy)]
struct Raw {
    at: Vec3,
    cost: f32,
    links: [u8; 8],
    is_moved: bool,
}

struct Maker<'a> {
    physics: &'a Physics,
    look: Look,
    size: Size,
    corner: Position,
    zones: Vec<&'a Zone>,
    columns: Vec<Vec<Raw>>,
}

impl Maker<'_> {
    /// Whether somebody has room above a floor. Up to a step, things on it do not matter.
    fn has_room(&self, at: Vec3, up: f32) -> bool {
        let radius = self.size.radius();
        let height = f32::from(self.size.height) / 100.0;
        // On a slope, a round foot is above the point that is below its middle.
        let lift = self.size.step().max(radius * (1.0 / up.max(0.1) - 1.0)) + 0.02;
        let place = self.corner + at + Vec3::Y * lift;
        let physics = self.physics;
        physics.has_room(place, radius - 0.01, height - lift, &self.look)
    }

    /// The first floor below a point, with its normal.
    fn floor(&self, from: Vec3, reach: f32) -> Option<(f32, Vec3)> {
        let hit = (self.physics).ray(self.corner + from, Vec3::NEG_Y, reach, &self.look)?;
        Some((from.y - hit.distance, hit.normal))
    }

    /// All floors of one cell. Its middle is seen from the corner of the tile.
    fn column(&self, middle: Vec3) -> Vec<Raw> {
        let steep = f32::from(self.size.slope).to_radians().cos();
        let mut found = Vec::new();
        let (mut y, mut inside) = (HIGH, 0.25);
        // Things without floors, and the insides of walls, count too.
        for _ in 0..LAYERS * 4 {
            if y <= -HIGH || found.len() == LAYERS {
                break;
            }
            let Some((ground, normal)) = self.floor(middle.with_y(y), y + HIGH) else {
                break;
            };
            if normal == Vec3::ZERO {
                // It began in something solid. No room is lower than half a person.
                y -= inside;
                inside = (inside * 2.0_f32).min(64.0);
                continue;
            }
            inside = 0.25;
            y = ground - 0.05;
            if normal.y < steep {
                continue;
            }
            let at = middle.with_y(ground);
            let new = |at, is_moved| {
                let cost = self.cost(at);
                cost.is_finite().then_some(Raw {
                    at,
                    cost,
                    links: [NONE; 8],
                    is_moved,
                })
            };
            if self.has_room(at, normal.y) {
                found.extend(new(at, false));
                continue;
            }
            // Beside a wall or in a door there may be room a little further.
            let aside = WAYS.iter().find_map(|[x, z]| {
                let way = Vec3::new(*x as f32, 0.0, *z as f32) * self.size.cell() / 3.0;
                let step = self.size.step().max(0.1);
                let (y, normal) = self.floor(at + way + Vec3::Y * step, step * 2.0)?;
                let at = (at + way).with_y(y);
                (normal.y >= steep && self.has_room(at, normal.y)).then_some(at)
            });
            found.extend(aside.and_then(|at| new(at, true)));
        }
        found
    }

    /// How much longer a metre seems at a place, or endless where nobody may go.
    fn cost(&self, at: Vec3) -> f32 {
        let feet = self.corner + at;
        let costs = self.zones.iter().filter(|z| z.holds(feet)).map(|z| z.cost);
        let is_careful = self.size.skills & CAREFUL != 0;
        let costs = costs.filter(|cost| is_careful || !cost.is_finite());
        costs.fold(1.0, f32::max)
    }

    /// The layer to which a way across leads from a floor.
    fn across(&self, i: usize, a: usize, way: usize) -> Option<u8> {
        let [x, z] = WAYS[way];
        let x = if x > 0 { 0 } else { 2 };
        let z = if z > 0 { 1 } else { 3 };
        let go = |i: usize, layer: u8, way: usize| {
            let to = self.columns[i][usize::from(layer)].links[way];
            (to != NONE).then_some((beside(i, way)?, to))
        };
        let round = |one: usize, two: usize| {
            let (next, layer) = go(i, a as u8, one)?;
            go(next, layer, two)
        };
        let (next, layer) = round(x, z).filter(|to| Some(*to) == round(z, x))?;
        let to = &self.columns[next][usize::from(layer)];
        self.is_open(&self.columns[i][a], to).then_some(layer)
    }

    /// Whether somebody can go from one floor to another one beside it.
    fn is_open(&self, a: &Raw, b: &Raw) -> bool {
        let way = b.at - a.at;
        let far = way.with_y(0.0).length();
        let rise = way.y.abs();
        let step = self.size.step().max(0.05);
        let middle = a.at.midpoint(b.at);
        if rise > step {
            let slope = f32::from(self.size.slope).to_radians().tan();
            if rise > slope * far + 0.05 {
                return false;
            }
            // A slope and stairs rise bit by bit, and a ledge does so at once.
            let mut last = a.at.y;
            for part in [0.25, 0.5, 0.75] {
                let place = a.at.lerp(b.at, part);
                let Some((ground, _)) = self.floor(place + Vec3::Y * rise, rise * 2.0) else {
                    return false;
                };
                if (ground - last).abs() > step + 0.02 {
                    return false;
                }
                last = ground;
            }
            if (b.at.y - last).abs() > step + 0.02 {
                return false;
            }
        }
        // Something thin could be between the two.
        let is_near = far < self.size.radius() * 1.9 && !a.is_moved && !b.is_moved;
        is_near || self.has_room(middle.with_y(middle.y + rise * 0.5), 1.0)
    }
}

/// The column beside one, if it is there.
fn beside(i: usize, way: usize) -> Option<usize> {
    let [x, z] = WAYS[way];
    let (x, z) = ((i % WIDE) as i32 + x, (i / WIDE) as i32 + z);
    let is_in = |v: i32| (0..WIDE as i32).contains(&v);
    (is_in(x) && is_in(z)).then(|| z as usize * WIDE + x as usize)
}

/// The floor of a column that is the nearest in height.
fn nearest(column: &[Raw], y: f32) -> Option<usize> {
    let far = |i: &usize| (column[*i].at.y - y).abs();
    (0..column.len()).min_by(|a, b| far(a).total_cmp(&far(b)))
}

/// How far everything is from some floors, and the way to them. For distances within a tile.
#[derive(Debug, Default)]
pub(crate) struct Field {
    /// In metres to the goal, or endless.
    pub far: Vec<f32>,
    /// The first step, or [`NONE`] at the goal and where there is no way.
    pub ways: Vec<u8>,
}

impl Tile {
    pub fn make(physics: &Physics, paths: &Paths, id: TileId) -> Self {
        let size = id.size;
        let cell = size.cell();
        let mut maker = Maker {
            physics,
            look: size.look(),
            size,
            corner: id.corner(),
            zones: paths.zones().filter(|zone| zone.meets(id)).collect(),
            columns: Vec::with_capacity(WIDE * WIDE),
        };
        for i in 0..WIDE * WIDE {
            let along = |v: usize| (v as f32 - 0.5) * cell;
            let column = maker.column(Vec3::new(along(i % WIDE), 0.0, along(i / WIDE)));
            maker.columns.push(column);
        }
        for i in 0..WIDE * WIDE {
            for way in 0..2 {
                let Some(next) = beside(i, way) else { continue };
                for a in 0..maker.columns[i].len() {
                    let from = maker.columns[i][a];
                    let Some(b) = nearest(&maker.columns[next], from.at.y) else {
                        continue;
                    };
                    let to = maker.columns[next][b];
                    let is_mutual = nearest(&maker.columns[i], to.at.y) == Some(a);
                    if is_mutual && maker.is_open(&from, &to) {
                        maker.columns[i][a].links[way] = b as u8;
                        maker.columns[next][b].links[way ^ 2] = a as u8;
                    }
                }
            }
        }
        // Across only where both ways round the corner are open, and lead to the same floor.
        for i in 0..WIDE * WIDE {
            for way in 4..8 {
                for a in 0..maker.columns[i].len() {
                    if let Some(layer) = maker.across(i, a, way) {
                        maker.columns[i][a].links[way] = layer;
                    }
                }
            }
        }
        let found = maker.leaps(id);
        let links = paths.links().filter(|link| link.suits(size));
        Self::from_columns(&maker.columns, id, links.chain(&found))
    }

    fn from_columns<'a>(
        columns: &[Vec<Raw>],
        id: TileId,
        links: impl Iterator<Item = &'a Link>,
    ) -> Self {
        let cell = id.size.cell();
        let mut tile = Self::default();
        for z in 0..SIDE {
            for x in 0..SIDE {
                tile.first.push(tile.floors.len() as u16);
                let raw = &columns[(z + 1) * WIDE + x + 1];
                tile.floors.extend(raw.iter().map(|raw| Floor {
                    at: raw.at,
                    cost: raw.cost,
                    cell: [x as u8, z as u8],
                    links: raw.links,
                    piece: u16::MAX,
                    is_moved: raw.is_moved,
                    is_tight: raw.is_moved || raw.links[..4].contains(&NONE),
                }));
            }
        }
        tile.first.push(tile.floors.len() as u16);
        tile.find_pieces();
        for way in 0..4 {
            tile.find_gates(way);
        }
        for link in links {
            tile.add_link(id, link, true);
            tile.add_link(id, link, false);
        }
        let count = tile.gates.len();
        tile.far = vec![f32::INFINITY; count * count];
        for from in 0..count {
            let seed = [(tile.gates[from].middle, 0.0, NONE)];
            let field = tile.field(&seed, cell);
            for to in 0..count {
                tile.far[from * count + to] = field.far[usize::from(tile.gates[to].middle)];
            }
        }
        tile
    }

    fn find_pieces(&mut self) {
        let mut pieces = 0;
        let mut open = Vec::new();
        for start in 0..self.floors.len() {
            if self.floors[start].piece != u16::MAX {
                continue;
            }
            self.floors[start].piece = pieces;
            open.push(start as u16);
            while let Some(at) = open.pop() {
                for way in 0..4 {
                    if let Some(next) = self.next(at, way)
                        && self.floors[usize::from(next)].piece == u16::MAX
                    {
                        self.floors[usize::from(next)].piece = pieces;
                        open.push(next);
                    }
                }
            }
            pieces += 1;
        }
    }

    fn find_gates(&mut self, way: usize) {
        let [x, z] = WAYS[way];
        let edge = |v: i32| if v > 0 { SIDE as i32 - 1 } else { 0 };
        // Along the edge, towards more x or more z.
        let along = if x == 0 { 0 } else { 1 };
        let mut taken: Vec<u16> = Vec::new();
        for i in 0..SIDE as i32 {
            let cell = if x == 0 { [i, edge(z)] } else { [edge(x), i] };
            for start in self.floors_at(cell) {
                let is_out = |f: u16| self.floors[usize::from(f)].links[way] != NONE;
                if !is_out(start) || taken.contains(&start) {
                    continue;
                }
                let mut floors = vec![start];
                let mut at = start;
                for _ in i as usize % GATE + 1..GATE {
                    let Some(next) = self.next(at, along).filter(|n| is_out(*n)) else {
                        break;
                    };
                    floors.push(next);
                    at = next;
                }
                taken.extend(&floors);
                let middle = floors[floors.len() / 2];
                self.gates.push(Gate {
                    way,
                    link: None,
                    middle,
                    piece: self.floors[usize::from(start)].piece,
                    floors,
                });
            }
        }
    }

    /// Adds an end of a passage, if there is a floor for it.
    fn add_link(&mut self, id: TileId, link: &Link, is_start: bool) {
        let place = if is_start { link.from } else { link.to };
        if !id.size.ends(place).contains(&id) {
            return;
        }
        let place = place - id.corner();
        let reach = id.size.cell() * 1.6;
        let near = self.floors.iter().enumerate().filter_map(|(i, floor)| {
            let way = floor.at - place;
            let is_near = way.with_y(0.0).length() < reach && way.y.abs() < 1.0;
            is_near.then_some((way.length_squared(), i as u16))
        });
        let Some((_, floor)) = near.min_by(|a, b| a.0.total_cmp(&b.0)) else {
            return;
        };
        self.gates.push(Gate {
            way: usize::MAX,
            link: Some(Door {
                link: *link,
                is_start,
            }),
            floors: vec![floor],
            middle: floor,
            piece: self.floors[usize::from(floor)].piece,
        });
    }

    /// The passages that begin here, each with its floor. Their ways are [`LINK`] and above.
    pub fn starts(&self) -> impl Iterator<Item = (usize, &Gate, &Link)> {
        let gates = self.gates.iter().enumerate();
        let starts = gates.filter_map(|(i, gate)| {
            let door = gate.link.as_ref().filter(|door| door.is_start)?;
            Some((i, gate, &door.link))
        });
        starts.take(usize::from(NONE - LINK))
    }

    pub fn floors_at(&self, [x, z]: [i32; 2]) -> std::ops::Range<u16> {
        let i = z as usize * SIDE + x as usize;
        match (self.first.get(i), self.first.get(i + 1)) {
            (Some(a), Some(b)) => *a..*b,
            _ => 0..0,
        }
    }

    pub fn floor(&self, index: u16) -> &Floor {
        &self.floors[usize::from(index)]
    }

    /// The floor beside one, within the tile.
    pub fn next(&self, from: u16, way: usize) -> Option<u16> {
        let floor = self.floor(from);
        let layer = floor.links[way];
        if layer == NONE {
            return None;
        }
        let cell = |i: usize| i32::from(floor.cell[i]) + WAYS[way][i];
        let cell = [cell(0), cell(1)];
        let is_in = cell.iter().all(|v| (0..SIDE as i32).contains(v));
        is_in.then(|| self.floors_at(cell).start + u16::from(layer))
    }

    /// The tile, the cell and the layer to which a way leads.
    pub fn leads(&self, id: TileId, from: u16, way: usize) -> Option<(TileId, [i32; 2], u8)> {
        let floor = self.floor(from);
        let layer = floor.links[way];
        if layer == NONE {
            return None;
        }
        let cell = |i: usize| i32::from(floor.cell[i]) + WAYS[way][i];
        let (id, cell) = id.reach([cell(0), cell(1)]);
        Some((id, cell, layer))
    }

    /// How far it is between two gates.
    pub fn between(&self, a: usize, b: usize) -> f32 {
        self.far[a * self.gates.len() + b]
    }

    /// The nearest way from everywhere to some floors. Each of those has what is left from there,
    /// and the step with which that begins.
    pub fn field(&self, seeds: &[(u16, f32, u8)], cell: f32) -> Field {
        let mut field = Field {
            far: vec![f32::INFINITY; self.floors.len()],
            ways: vec![NONE; self.floors.len()],
        };
        // Numbers above zero have the same order as their bits.
        let mut open = BinaryHeap::with_capacity(SIDE * 4);
        for (floor, far, way) in seeds {
            let i = usize::from(*floor);
            if *far < field.far[i] {
                (field.far[i], field.ways[i]) = (*far, *way);
                open.push(Reverse((far.to_bits(), *floor)));
            }
        }
        while let Some(Reverse((bits, at))) = open.pop() {
            let far = f32::from_bits(bits);
            if far > field.far[usize::from(at)] {
                continue;
            }
            for way in 0..8 {
                let Some(next) = self.next(at, way) else {
                    continue;
                };
                let i = usize::from(next);
                let step = if way < 4 {
                    cell
                } else {
                    cell * std::f32::consts::SQRT_2
                } * self.floors[i].cost;
                let tight = if self.floors[i].is_tight { TIGHT } else { 1.0 };
                let new = far + step * tight;
                if new < field.far[i] {
                    (field.far[i], field.ways[i]) = (new, (way ^ 2) as u8);
                    open.push(Reverse((new.to_bits(), next)));
                }
            }
        }
        field
    }
}
