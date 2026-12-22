//! Finds what is near a place.

use std::collections::HashMap;

use astra_engine::world::{Position, SECTOR_SIZE};

/// Steps in a metre. Whole numbers are exact everywhere in the world, and the way between two
/// places is a single subtraction.
pub const STEPS: f32 = 64.0;

/// A place seen from above.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i64,
    pub z: i64,
}

impl From<Position> for Point {
    fn from(at: Position) -> Self {
        let on = |sector: i32, local: f32| {
            i64::from(sector) * (SECTOR_SIZE * STEPS) as i64 + (local * STEPS) as i64
        };
        Self {
            x: on(at.sector.x, at.local.x),
            z: on(at.sector.z, at.local.z),
        }
    }
}

impl Point {
    /// Metres between two places, squared.
    pub fn squared_distance(self, other: Self) -> f32 {
        let x = (self.x - other.x) as f32 / STEPS;
        let z = (self.z - other.z) as f32 / STEPS;
        x * x + z * z
    }
}

/// What decides whether a client sees an entity and when it gets news. Small, because every
/// client looks at it in every tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spot {
    pub at: Point,
    /// The groups that may see it, if it is not for everyone.
    pub audience: u64,
    /// The name of the entity. 0 is none.
    pub id: u32,
    /// The last tick in which something changed that is for everyone.
    pub newest: u32,
    /// Multiplies how urgent news about it are.
    pub importance: f32,
    /// One without a place is near everything.
    pub has_place: bool,
    pub is_for_everyone: bool,
    /// Some clients get to know more about it than others.
    pub has_circle: bool,
}

/// A cell has a side of 128 m, or this many bits of steps.
const CELL_BITS: u32 = 13;
const CELL_SIZE: f32 = (1 << CELL_BITS) as f32 / STEPS;

type Cell = (i64, i64);

/// All entities by the cell that they are in, made anew in every tick.
#[derive(Debug, Default)]
pub struct Grid {
    sorted: Vec<(Cell, u32)>,
    /// Where in `sorted` a cell begins and ends.
    cells: HashMap<Cell, (u32, u32)>,
    placeless: Vec<u32>,
}

fn cell(at: Point) -> Cell {
    (at.x >> CELL_BITS, at.z >> CELL_BITS)
}

impl Grid {
    pub fn build(&mut self, spots: &[Spot]) {
        self.sorted.clear();
        self.cells.clear();
        self.placeless.clear();
        for (place, spot) in spots.iter().enumerate().filter(|(_, spot)| spot.id != 0) {
            if spot.has_place {
                self.sorted.push((cell(spot.at), place as u32));
            } else {
                self.placeless.push(place as u32);
            }
        }
        self.sorted.sort_unstable();
        let mut start = 0;
        for cell in self.sorted.chunk_by(|a, b| a.0 == b.0) {
            let end = start + cell.len() as u32;
            self.cells.insert(cell[0].0, (start, end));
            start = end;
        }
    }

    /// Calls `found` for all entities within a square around a place, and maybe for others.
    pub fn near(&self, at: Point, radius: f32, mut found: impl FnMut(u32)) {
        let across = 2.0 * radius / CELL_SIZE + 2.0;
        if across * across > self.cells.len() as f32 {
            // There are fewer cells with something in them than cells to look at.
            return self.sorted.iter().for_each(|(_, place)| found(*place));
        }
        let steps = (radius * STEPS).ceil() as i64;
        let corner = |steps| {
            cell(Point {
                x: at.x + steps,
                z: at.z + steps,
            })
        };
        let (from, to) = (corner(-steps), corner(steps));
        for x in from.0..=to.0 {
            for z in from.1..=to.1 {
                if let Some(&(start, end)) = self.cells.get(&(x, z)) {
                    let cell = &self.sorted[start as usize..end as usize];
                    cell.iter().for_each(|(_, place)| found(*place));
                }
            }
        }
    }

    /// Entities that are nowhere, such as the score.
    pub fn placeless(&self) -> &[u32] {
        &self.placeless
    }
}

#[cfg(test)]
mod tests {
    use astra_engine::prelude::*;

    use super::*;

    #[test]
    fn nothing_near_is_missed() {
        let far = Sector::new(976_563, -976_563);
        let spots: Vec<Spot> = (0..10_000)
            .map(|i| {
                let (x, z) = ((i * 7_919 % 5_003) as f32, (i * 104_729 % 4_999) as f32);
                Spot {
                    id: i + 1,
                    has_place: true,
                    at: Point::from(Position::new(far, Vec3::new(x - 2_500.0, 0.0, z - 2_500.0))),
                    ..Spot::default()
                }
            })
            .collect();
        let mut grid = Grid::default();
        grid.build(&spots);
        for (x, radius) in [
            (0.0, 300.0),
            (511.9, 1.0),
            (-512.0, 128.0),
            (90.0, f32::INFINITY),
        ] {
            let at = Point::from(Position::new(far, Vec3::new(x, 0.0, 77.0)));
            let mut found = Vec::new();
            grid.near(at, radius, |place| found.push(place));
            let is_near =
                |place: &u32| spots[*place as usize].at.squared_distance(at) <= radius * radius;
            let expected = (0..10_000).filter(is_near).count();
            assert_eq!(found.iter().filter(|p| is_near(p)).count(), expected);
            assert!(radius > 1_000.0 || found.len() < 2_000, "{}", found.len());
            found.sort_unstable();
            found.dedup();
            assert_eq!(
                found.iter().filter(|p| is_near(p)).count(),
                expected,
                "none twice"
            );
        }
    }
}
