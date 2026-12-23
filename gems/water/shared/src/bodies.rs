//! All lakes and rivers, and which of them are at a place.

use std::collections::HashMap;

use astra_engine::prelude::*;
use astra_engine::world::SECTOR_SIZE;

use crate::bed::Quick;
use crate::lake::InLake;
use crate::river::InRiver;
use crate::{Lake, River};

/// How many cells there are along a side of a sector.
const CELLS: usize = 32;
const CELL: f32 = SECTOR_SIZE / CELLS as f32;
/// From the middle of a cell to its corner.
const CORNER: f32 = CELL * std::f32::consts::SQRT_2 / 2.0;

/// A lake or a river.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    /// Water that stands.
    Lake(Lake),
    /// Water that flows.
    River(River),
}

impl From<Lake> for Body {
    fn from(lake: Lake) -> Self {
        Self::Lake(lake)
    }
}

impl From<River> for Body {
    fn from(river: River) -> Self {
        Self::River(river)
    }
}

impl Body {
    /// The sector whose middle its points are given from.
    pub fn sector(&self) -> Sector {
        match self {
            Self::Lake(lake) => lake.sector(),
            Self::River(river) => river.sector(),
        }
    }

    /// The lowest and the highest x and z that it reaches, from the middle of its sector.
    pub fn bounds(&self) -> [[f32; 2]; 2] {
        match self {
            Self::Lake(lake) => lake.bounds(),
            Self::River(river) => {
                let mut low = Vec2::INFINITY;
                let mut high = Vec2::NEG_INFINITY;
                for sample in river.samples() {
                    low = low.min(Vec2::from(sample.at) - sample.half);
                    high = high.max(Vec2::from(sample.at) + sample.half);
                }
                [low.into(), high.into()]
            }
        }
    }

    /// The sectors that it reaches into.
    pub fn sectors(&self) -> impl Iterator<Item = Sector> + use<> {
        let [low, high] = self.bounds().map(|corner| {
            let [x, z] = corner;
            Position::new(self.sector(), Vec3::new(x, 0.0, z)).sector
        });
        (low.z..=high.z).flat_map(move |z| (low.x..=high.x).map(move |x| Sector::new(x, z)))
    }

    /// The lines that say where it is: the banks of a lake, or the middle of a river.
    fn lines(&self) -> Vec<(u32, [f32; 2], [f32; 2])> {
        match self {
            Self::Lake(lake) => {
                let points = lake.points();
                let lines = points.iter().enumerate();
                lines
                    .map(|(i, point)| (i as u32, *point, points[lake.next(i)]))
                    .collect()
            }
            Self::River(river) => {
                let lines = river.samples().windows(2).enumerate();
                lines
                    .map(|(i, pair)| (i as u32, pair[0].at, pair[1].at))
                    .collect()
            }
        }
    }
}

/// All lakes and rivers of a world, in a grid.
///
/// [`WaterGem`](crate::WaterGem) keeps it in step with entities that have a [`Lake`] or a
/// [`River`]. Without entities, use [`insert`](Self::insert) and [`remove`](Self::remove), with
/// any entity as the name.
///
/// Two lakes should not overlap, but if they do, the higher one counts.
#[derive(Resource, Clone, Debug, Default)]
pub struct Bodies {
    list: Vec<Option<(Entity, Body)>>,
    places: HashMap<Entity, u32>,
    tiles: HashMap<Sector, Tile, Quick>,
}

/// What there is in a sector.
#[derive(Clone, Debug, Default)]
struct Tile {
    bodies: Vec<u32>,
    /// Where the parts of each cell begin, and the end. Empty if every cell has all parts.
    cells: Vec<u32>,
    parts: Vec<Part>,
    lines: Vec<Line>,
}

/// A body in a cell.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Part {
    body: u32,
    /// The lines that can be the nearest one from somewhere in the cell. If there are none,
    /// the cell is in a lake, and the bank is far away.
    first: u32,
    count: u32,
}

/// One line of a body, from the middle of the tile's sector.
#[derive(Clone, Copy, Debug)]
struct Line {
    ends: [[f32; 2]; 2],
    index: u32,
}

/// The lake and the rivers at a place.
#[derive(Clone, Copy, Default)]
pub(crate) struct Found {
    pub lake: Option<(u32, InLake)>,
    /// A river that is not in another water.
    pub river: Option<(u32, InRiver)>,
    /// One that is on its way into another water, or comes from there.
    pub joined: Option<(u32, InRiver)>,
}

impl Bodies {
    /// Adds a lake or a river under a name, and replaces what had that name.
    pub fn insert(&mut self, name: Entity, body: impl Into<Body>) {
        let body = body.into();
        self.remove(name);
        let place = match self.list.iter().position(Option::is_none) {
            Some(free) => free,
            None => {
                self.list.push(None);
                self.list.len() - 1
            }
        };
        let lines = body.lines();
        let sectors = body.sectors();
        self.list[place] = Some((name, body));
        self.places.insert(name, place as u32);
        for sector in sectors {
            let tile = self.tiles.entry(sector).or_default();
            if tile.add(sector, place as u32, &self.list, &lines) {
                tile.bodies.push(place as u32);
            } else if tile.bodies.is_empty() {
                self.tiles.remove(&sector);
            }
        }
    }

    /// Forgets a lake or a river. Returns whether it was there.
    pub fn remove(&mut self, name: Entity) -> bool {
        let Some(place) = self.places.remove(&name) else {
            return false;
        };
        let Some((_, body)) = self.list[place as usize].take() else {
            return false;
        };
        for sector in body.sectors() {
            if let Some(tile) = self.tiles.get_mut(&sector) {
                tile.take(place);
                if tile.bodies.is_empty() {
                    self.tiles.remove(&sector);
                }
            }
        }
        true
    }

    /// The lake or river with this name.
    pub fn get(&self, name: Entity) -> Option<&Body> {
        let place = *self.places.get(&name)?;
        self.list[place as usize].as_ref().map(|(_, body)| body)
    }

    /// All lakes and rivers, with their names.
    pub fn iter(&self) -> impl Iterator<Item = (Entity, &Body)> {
        self.list.iter().flatten().map(|(name, body)| (*name, body))
    }

    pub(crate) fn name(&self, place: u32) -> Entity {
        self.list[place as usize]
            .as_ref()
            .expect("it is in a tile")
            .0
    }

    pub(crate) fn body(&self, place: u32) -> &Body {
        &self.list[place as usize]
            .as_ref()
            .expect("it is in a tile")
            .1
    }

    /// What is at a place.
    #[inline]
    pub(crate) fn find(&self, position: Position) -> Found {
        let mut found = Found::default();
        let Some(tile) = self.tiles.get(&position.sector) else {
            return found;
        };
        let point = [position.local.x, position.local.z];
        for part in tile.at(point) {
            match self.body(part.body) {
                Body::Lake(lake) => {
                    let is_higher = || {
                        found.lake.is_none_or(|(other, _)| {
                            let Body::Lake(other) = self.body(other) else {
                                return true;
                            };
                            lake.level() > other.level()
                        })
                    };
                    if let Some(place) = tile.in_lake(lake, part, point)
                        && place.away > 0.0
                        && is_higher()
                    {
                        found.lake = Some((part.body, place));
                    }
                }
                Body::River(river) => {
                    let Some(place) = river.find(point, tile.lines(part)) else {
                        continue;
                    };
                    let best = if place.is_joined {
                        &mut found.joined
                    } else {
                        &mut found.river
                    };
                    let is_deeper = |(_, other): &(u32, InRiver)| place.depth > other.depth;
                    if best.as_ref().is_none_or(is_deeper) {
                        *best = Some((part.body, place));
                    }
                }
            }
        }
        found
    }

    /// Where a place is in one lake. None far outside of it.
    pub(crate) fn in_lake(&self, body: u32, position: Position) -> Option<InLake> {
        let (tile, part, point) = self.part(body, position)?;
        match self.body(body) {
            Body::Lake(lake) => tile.in_lake(lake, &part, point),
            Body::River(_) => None,
        }
    }

    /// Where a place is in one river. None outside of it.
    pub(crate) fn in_river(&self, body: u32, position: Position) -> Option<InRiver> {
        let (tile, part, point) = self.part(body, position)?;
        match self.body(body) {
            Body::River(river) => river.find(point, tile.lines(&part)),
            Body::Lake(_) => None,
        }
    }

    fn part(&self, body: u32, position: Position) -> Option<(&Tile, Part, [f32; 2])> {
        let tile = self.tiles.get(&position.sector)?;
        let point = [position.local.x, position.local.z];
        let part = tile.at(point).iter().find(|part| part.body == body)?;
        Some((tile, *part, point))
    }
}

/// The square of the distance from a point to a line.
fn square_to(point: [f32; 2], [a, b]: [[f32; 2]; 2]) -> f32 {
    let along = [b[0] - a[0], b[1] - a[1]];
    let to = [point[0] - a[0], point[1] - a[1]];
    let square = along[0] * along[0] + along[1] * along[1];
    let part = ((to[0] * along[0] + to[1] * along[1]) / square).clamp(0.0, 1.0);
    let off = [to[0] - along[0] * part, to[1] - along[1] * part];
    off[0] * off[0] + off[1] * off[1]
}

impl Tile {
    #[inline]
    fn at(&self, point: [f32; 2]) -> &[Part] {
        if self.cells.is_empty() {
            return &self.parts;
        }
        let [x, z] = point.map(|v| (((v + SECTOR_SIZE / 2.0) / CELL) as usize).min(CELLS - 1));
        let cell = z * CELLS + x;
        &self.parts[self.cells[cell] as usize..self.cells[cell + 1] as usize]
    }

    #[inline]
    fn lines(&self, part: &Part) -> impl Iterator<Item = (usize, [f32; 2], [f32; 2])> {
        let lines = &self.lines[part.first as usize..(part.first + part.count) as usize];
        lines
            .iter()
            .map(|line| (line.index as usize, line.ends[0], line.ends[1]))
    }

    #[inline]
    fn in_lake(&self, lake: &Lake, part: &Part, point: [f32; 2]) -> Option<InLake> {
        if part.count == 0 {
            return Some(InLake {
                away: lake.told(),
                inward: [0.0; 2],
            });
        }
        lake.nearest_of(point, self.lines(part), lake.told())
    }

    /// Adds a body to all cells that it is in. Returns whether there were any.
    fn add(
        &mut self,
        sector: Sector,
        place: u32,
        list: &[Option<(Entity, Body)>],
        lines: &[(u32, [f32; 2], [f32; 2])],
    ) -> bool {
        let (_, body) = list[place as usize].as_ref().expect("it was just added");
        let to_tile = body.sector().way_from(sector);
        let lines: Vec<Line> = lines
            .iter()
            .map(|&(index, a, b)| Line {
                ends: [a, b].map(|[x, z]| [x + to_tile.x, z + to_tile.z]),
                index,
            })
            .collect();
        // How far away a line can be and still matter.
        let far = match body {
            Body::Lake(lake) => lake.told(),
            Body::River(river) => river.widest() / 2.0,
        } + CORNER;
        let square_to_tile = |line: &Line| {
            // The middle of the sector is its 0. A line outside of the circle is too far.
            square_to([0.0; 2], line.ends)
        };
        let reach = far + SECTOR_SIZE * std::f32::consts::SQRT_2 / 2.0;
        let near: Vec<Line> = lines
            .into_iter()
            .filter(|line| square_to_tile(line) <= reach * reach)
            .collect();
        let is_inside = |point: [f32; 2]| match body {
            Body::Lake(lake) => {
                let here = Vec3::new(point[0], 0.0, point[1]);
                lake.distance(Position {
                    sector,
                    local: here,
                }) > 0.0
            }
            Body::River(_) => false,
        };
        if near.is_empty() {
            if !is_inside([0.0; 2]) {
                return false;
            }
            let part = Part {
                body: place,
                first: 0,
                count: 0,
            };
            self.append(|_| Some(part));
            return true;
        }
        let mut new: Vec<Option<Part>> = Vec::with_capacity(CELLS * CELLS);
        let mut row: Vec<(f32, Line)> = Vec::new();
        for z in 0..CELLS {
            // Whether the cell before has no line close by, and is in the lake.
            let mut before = None;
            let mid = |i: usize| (i as f32 + 0.5) * CELL - SECTOR_SIZE / 2.0;
            for x in 0..CELLS {
                let middle = [mid(x), mid(z)];
                row.clear();
                row.extend(
                    near.iter()
                        .map(|line| (square_to(middle, line.ends).sqrt(), *line)),
                );
                let nearest = row
                    .iter()
                    .fold(f32::INFINITY, |least, (d, _)| least.min(*d));
                if nearest > far {
                    let is_in = before.unwrap_or_else(|| is_inside(middle));
                    before = Some(is_in);
                    new.push(is_in.then_some(Part {
                        body: place,
                        first: 0,
                        count: 0,
                    }));
                    continue;
                }
                before = None;
                let first = self.lines.len() as u32;
                // A little more, against rounding.
                let most = nearest + 2.0 * CORNER + 0.01;
                let matter = row.iter().filter(|(distance, _)| *distance <= most);
                self.lines.extend(matter.map(|(_, line)| *line));
                new.push(Some(Part {
                    body: place,
                    first,
                    count: self.lines.len() as u32 - first,
                }));
            }
        }
        let is_there = new.iter().any(Option::is_some);
        if is_there {
            self.append(|cell| new[cell]);
        }
        is_there
    }

    /// Adds up to one part to each cell.
    fn append(&mut self, part: impl Fn(usize) -> Option<Part>) {
        let mut cells = vec![0];
        let mut parts = Vec::with_capacity(self.parts.len() + CELLS * CELLS);
        for cell in 0..CELLS * CELLS {
            let old = match self.cells.get(cell..cell + 2) {
                Some(ends) => ends[0] as usize..ends[1] as usize,
                None => 0..self.parts.len(),
            };
            parts.extend_from_slice(&self.parts[old]);
            parts.extend(part(cell));
            cells.push(parts.len() as u32);
        }
        self.parts = parts;
        self.cells = cells;
        self.shorten();
    }

    /// Takes a body out of all cells.
    fn take(&mut self, place: u32) {
        self.bodies.retain(|body| *body != place);
        let old = std::mem::take(self);
        self.bodies = old.bodies;
        let mut cells = vec![0];
        for cell in 0..CELLS * CELLS {
            let ends = match old.cells.get(cell..cell + 2) {
                Some(ends) => ends[0] as usize..ends[1] as usize,
                None => 0..old.parts.len(),
            };
            for part in old.parts[ends].iter().filter(|part| part.body != place) {
                let first = self.lines.len() as u32;
                let lines = part.first as usize..(part.first + part.count) as usize;
                self.lines.extend_from_slice(&old.lines[lines]);
                self.parts.push(Part { first, ..*part });
            }
            cells.push(self.parts.len() as u32);
        }
        self.cells = cells;
        self.shorten();
    }

    /// One list is enough if all cells have the same, as in the middle of a large lake.
    fn shorten(&mut self) {
        let count = self.cells[1] as usize;
        let first = &self.parts[..count];
        let is_same = first.iter().all(|part| part.count == 0)
            && self.parts.len() == count * CELLS * CELLS
            && self.cells.is_sorted_by(|a, b| b - a == count as u32)
            && self.parts.chunks(count.max(1)).all(|cell| cell == first);
        if is_same {
            self.parts.truncate(count);
            self.cells.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lake::tests::round;
    use crate::{LakeShape, RiverPoint};

    fn names(count: usize) -> Vec<Entity> {
        let mut world = World::new();
        (0..count).map(|_| world.spawn_empty().id()).collect()
    }

    fn lake(sector: Sector, radius: f32, level: f32) -> Lake {
        let mut outline = round([300.0, -200.0], radius, 200);
        // Not a circle, so that every line counts.
        for (i, point) in outline.iter_mut().enumerate() {
            *point += Vec2::new((i % 7) as f32, (i % 5) as f32) * radius * 0.003;
        }
        let shape = LakeShape {
            outline,
            islands: vec![round([300.0, -200.0], radius * 0.2, 40)],
            level,
            ..LakeShape::default()
        };
        Lake::new(sector, shape).unwrap()
    }

    #[test]
    fn the_grid_finds_what_the_whole_list_finds() {
        for radius in [40.0, 700.0, 3_000.0] {
            let sector = Sector::new(-7, 3);
            let lake = lake(sector, radius, 50.0);
            let mut bodies = Bodies::default();
            bodies.insert(names(1)[0], lake.clone());
            let mut inside = 0;
            for i in 0..20_000 {
                let way = Vec2::new((i % 141) as f32 / 70.0 - 1.0, (i / 141) as f32 / 70.0 - 1.0);
                let place = Vec3::new(300.0 + way.x * radius, 0.0, -200.0 + way.y * radius);
                let place = Position::new(sector, place);
                let exact = lake.distance(place);
                let found = bodies.find(place).lake.map(|(_, place)| place.away);
                if exact > 0.0 {
                    inside += 1;
                    let found = found.unwrap_or_else(|| panic!("{exact} m from the bank"));
                    assert!(
                        (found - exact.min(lake.told())).abs() < 0.002,
                        "{exact} {found}"
                    );
                } else {
                    assert_eq!(found, None, "{exact}");
                }
            }
            assert!(inside > 9_000, "{inside}");
        }
    }

    #[test]
    fn what_is_taken_out_leaves_nothing_behind() {
        let names = names(3);
        let sector = Sector::new(5, 5);
        let one = lake(sector, 400.0, 1.0);
        let higher = lake(sector, 400.0, 2.0);
        let points = [-900.0, 0.0, 900.0].map(|x: f32| RiverPoint {
            place: Vec3::new(x, 30.0 - x * 0.01, 0.0),
            width: 30.0,
            depth: 3.0,
            speed: 1.0,
        });
        let river = River::new(sector, &points).unwrap();
        let mut bodies = Bodies::default();
        bodies.insert(names[0], one.clone());
        bodies.insert(names[1], higher);
        bodies.insert(names[2], river.clone());
        let place = Position::new(sector, Vec3::new(450.0, 0.0, 0.0));
        let found = bodies.find(place);
        assert_eq!(bodies.name(found.lake.unwrap().0), names[1]);
        assert_eq!(bodies.name(found.river.unwrap().0), names[2]);
        assert!(bodies.remove(names[1]));
        assert!(!bodies.remove(names[1]));
        let found = bodies.find(place);
        assert_eq!(bodies.name(found.lake.unwrap().0), names[0]);
        let exact = one.distance(place).min(one.told());
        assert!((found.lake.unwrap().1.away - exact).abs() < 1e-3);
        assert!((found.river.unwrap().1.away - 15.0).abs() < 0.1);
        // The same name again replaces it.
        bodies.insert(names[0], river);
        assert!(bodies.find(place).lake.is_none());
        assert_eq!(bodies.iter().count(), 2);
        bodies.remove(names[0]);
        bodies.remove(names[2]);
        assert!(bodies.tiles.is_empty());
    }
}
