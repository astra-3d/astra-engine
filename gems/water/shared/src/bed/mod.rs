//! How deep the sea is.

mod cook;
mod file;

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::Arc;

use astra_engine::prelude::*;
use astra_engine::world::SECTOR_SIZE;

pub use file::BedFile;

use crate::shallow::Shallow;

/// How many squares of the bed there are along a side of a sector.
pub const BED_QUADS: usize = 128;
/// How many points there are along a side. The last ones are also the first ones of the next
/// sector.
pub const BED_SIDE: usize = BED_QUADS + 1;
/// The way from one point to the next, in metres.
pub const BED_SPACING: f32 = SECTOR_SIZE / BED_QUADS as f32;
/// The bed is known down to this many metres below the level. No wave feels what is deeper, so
/// that counts as being just this deep.
pub const BED_LOWEST: f32 = 256.0;
/// And up to this many metres above the level. Higher land counts as being this high.
pub const BED_HIGHEST: f32 = 8.0;
/// How many steps of a point's numbers make a metre, or a second.
pub const BED_STEPS: f32 = 128.0;

/// How far below 0 the depth for waves goes on under land, so that the level can rise a bit.
const TIDE: f32 = 2.0;

/// A point of the bed as it is stored and sent to a GPU, as four whole numbers:
///
/// 0. The height of the ground: `level - 256 + n / 128` metres.
/// 1. The depth that waves feel, as in [`Shallow::calm`]: `n / 128 - 2` metres.
/// 2. How long a wave takes from here to the shore: `n / 128` seconds.
/// 3. The way to the shore along x in the lower byte and along z in the upper one, both signed
///    and multiplied by 127. The vector is 1 long up to 300 m from land, and gets shorter from
///    there. At 600 m it is 0, and there the third number is 0 too and means nothing.
pub type BedPoint = [u16; 4];

/// The bed of one sector.
#[derive(Clone, Debug, PartialEq)]
pub struct Page(Arc<[BedPoint]>);

impl Page {
    /// All points, first along x and then along z, beginning at the lowest x and z:
    /// [`BED_SIDE`] squared of them. Or only one, if all are the same.
    pub fn points(&self) -> &[BedPoint] {
        &self.0
    }

    /// Whether all points are the same, and [`points`](Self::points) has only one.
    pub fn is_flat(&self) -> bool {
        self.0.len() == 1
    }

    /// Whether both are copies of one page, without looking at the points.
    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    fn new(points: Vec<BedPoint>) -> Self {
        debug_assert_eq!(points.len(), BED_SIDE * BED_SIDE);
        if points.iter().all(|point| *point == points[0]) {
            Self::flat(points[0])
        } else {
            Self(points.into())
        }
    }

    fn flat(point: BedPoint) -> Self {
        Self([point].into())
    }

    /// The points around a place in the sector, and how far it is between them.
    #[inline]
    fn around(&self, x: f32, z: f32) -> ([BedPoint; 4], [f32; 2]) {
        if self.is_flat() {
            return ([self.0[0]; 4], [0.0; 2]);
        }
        let at = [x, z].map(|v| ((v + SECTOR_SIZE / 2.0) / BED_SPACING).max(0.0));
        let quad = at.map(|v| (v as usize).min(BED_QUADS - 1));
        let i = quad[1] * BED_SIDE + quad[0];
        let points = [i, i + 1, i + BED_SIDE, i + BED_SIDE + 1].map(|i| self.0[i]);
        let part = [0, 1].map(|axis| (at[axis] - quad[axis] as f32).clamp(0.0, 1.0));
        (points, part)
    }
}

/// Between four values, by the part of the way along x and z.
#[inline]
fn between([a, b, c, d]: [f32; 4], [x, z]: [f32; 2]) -> f32 {
    let (low, high) = (a + (b - a) * x, c + (d - c) * x);
    low + (high - low) * z
}

/// How the sea reaches the shore at a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shore {
    /// How many seconds a wave takes from here to the shore. Waves in shallow water are as
    /// fast as the root of gravity times depth.
    pub time: f32,
    /// The way to the shore, 1 long.
    pub towards: Vec2,
    /// 1 near the shore, and less from 300 m on, down to 0 at 600 m.
    pub near: f32,
}

/// The bed of the sea: how high the ground is below it.
///
/// Servers and clients have it from the same file, so that they agree on the depth. Between
/// its points it is bilinear. Sectors that it does not have are deep sea, or land in a
/// [`dry`](Self::dry) world.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Bed {
    level: f32,
    outside: BedPoint,
    pages: HashMap<Sector, Page, Quick>,
}

impl Default for Bed {
    fn default() -> Self {
        Self::deep(0.0)
    }
}

impl Bed {
    /// Deep sea everywhere. `level` is the height of the water at rest that pages are made
    /// for.
    pub fn deep(level: f32) -> Self {
        Self {
            level,
            outside: DEEP,
            pages: HashMap::default(),
        }
    }

    /// A world without a sea.
    pub fn dry() -> Self {
        Self {
            outside: DRY,
            ..Self::deep(0.0)
        }
    }

    /// The level that it was made for.
    pub fn level(&self) -> f32 {
        self.level
    }

    /// What stands for every sector without a page.
    pub fn outside(&self) -> BedPoint {
        self.outside
    }

    /// Adds the page of a sector, or replaces it. For worlds that are too large to be loaded
    /// whole; see [`BedFile::read`].
    pub fn insert(&mut self, sector: Sector, page: Page) {
        self.pages.insert(sector, page);
    }

    /// Forgets a page. Returns whether it was there.
    pub fn remove(&mut self, sector: Sector) -> bool {
        self.pages.remove(&sector).is_some()
    }

    /// The page of a sector. None if it is all like [`outside`](Self::outside), or not loaded.
    pub fn page(&self, sector: Sector) -> Option<&Page> {
        self.pages.get(&sector)
    }

    /// All pages, in no order.
    pub fn pages(&self) -> impl Iterator<Item = (Sector, &Page)> {
        self.pages.iter().map(|(sector, page)| (*sector, page))
    }

    #[inline]
    fn around(&self, position: Position) -> ([BedPoint; 4], [f32; 2]) {
        match self.pages.get(&position.sector) {
            Some(page) => page.around(position.local.x, position.local.z),
            None => ([self.outside; 4], [0.0; 2]),
        }
    }

    /// The height of the ground in metres, between [`BED_LOWEST`] below the level and
    /// [`BED_HIGHEST`] above it.
    pub fn height(&self, position: Position) -> f32 {
        let (points, part) = self.around(position);
        self.level - BED_LOWEST + between(points.map(|p| f32::from(p[0])), part) / BED_STEPS
    }

    /// How deep water with this level is at a place. Negative on land.
    pub fn depth(&self, position: Position, level: f32) -> f32 {
        level - self.height(position)
    }

    /// What the waves of a sea with this level feel at a place. The level may be up to 2 m
    /// above the one that the bed was made for.
    pub fn shallow(&self, position: Position, level: f32) -> Shallow {
        let (points, part) = self.around(position);
        self.shallow_between(points, part, level)
    }

    #[inline]
    fn shallow_between(&self, points: [BedPoint; 4], part: [f32; 2], level: f32) -> Shallow {
        let numbers = points.map(|p| f32::from(p[1]));
        let calm = between(numbers, part) / BED_STEPS - TIDE + (level - self.level);
        if calm <= 0.0 {
            return Shallow {
                calm: 0.0,
                slope: [0.0; 2],
                ..Shallow::DEEP
            };
        }
        let [a, b, c, d] = numbers;
        let step = BED_STEPS * BED_SPACING;
        Shallow {
            calm,
            slope: [
                (b - a + (d - c - b + a) * part[1]) / step,
                (c - a + (d - b - c + a) * part[0]) / step,
            ],
            ..Shallow::DEEP
        }
    }

    /// The same for many places around one, each given by the metres from `position` along x
    /// and z. What [`Waves::surface_over`](crate::Waves::surface_over) asks for.
    pub fn under(&self, position: Position, level: f32) -> impl Fn([f32; 2]) -> Shallow + '_ {
        let page = self.pages.get(&position.sector);
        let half = SECTOR_SIZE / 2.0;
        move |[x, z]| {
            let local = position.local + Vec3::new(x, 0.0, z);
            if local.x.abs() <= half && local.z.abs() <= half {
                let (points, part) = match page {
                    Some(page) => page.around(local.x, local.z),
                    None => ([self.outside; 4], [0.0; 2]),
                };
                self.shallow_between(points, part, level)
            } else {
                self.shallow(Position::new(position.sector, local), level)
            }
        }
    }

    /// How the sea reaches the shore from here. None on land, and 600 m or more from it.
    pub fn shore(&self, position: Position) -> Option<Shore> {
        let (points, part) = self.around(position);
        let way = [0, 1].map(|byte| {
            let parts = points.map(|p| f32::from(p[3].to_le_bytes()[byte] as i8) / 127.0);
            between(parts, part)
        });
        let way = Vec2::from(way);
        let near = way.length().min(1.0);
        if near < 1e-3 || self.depth(position, self.level) <= 0.0 {
            return None;
        }
        Some(Shore {
            time: between(points.map(|p| f32::from(p[2])), part) / BED_STEPS,
            towards: way.normalize(),
            near,
        })
    }
}

/// The highest number for a height.
const MOST_HEIGHT: u16 = ((BED_LOWEST + BED_HIGHEST) * BED_STEPS) as u16;
/// The highest number for the depth that waves feel.
const MOST_CALM: u16 = ((BED_LOWEST + TIDE) * BED_STEPS) as u16;
/// A point of deep sea.
const DEEP: BedPoint = [0, MOST_CALM, 0, 0];
/// A point of high land.
const DRY: BedPoint = [MOST_HEIGHT, 0, 0, 0];

/// Hashes sectors fast. Nobody can choose them to do harm: they come from files and places.
pub(crate) type Quick = BuildHasherDefault<Mix>;

#[derive(Default)]
pub(crate) struct Mix(u64);

impl Hasher for Mix {
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_i32(i32::from(byte));
        }
    }

    #[inline]
    fn write_i32(&mut self, number: i32) {
        let mixed = self.0.rotate_left(26) ^ u64::from(number as u32);
        self.0 = mixed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }

    #[inline]
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }
}

#[cfg(test)]
mod tests;
