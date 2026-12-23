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

/// The time to the shore that the number 0 stands for is this many seconds after a wave has
/// passed it: on land, times are negative.
pub const BED_BEFORE: f32 = 32.0;

/// How far below 0 the depth for waves goes on under land, so that the level can rise a bit.
const TIDE: f32 = 2.0;

/// A point of the bed as it is stored and sent to a GPU, as four whole numbers:
///
/// 0. The height of the ground: `level - 256 + n / 128` metres.
/// 1. The depth that waves feel, as in [`Shallow::calm`]: `n / 128 - 2` metres.
/// 2. How long a wave takes from here to the shore: `n / 128 - 32` seconds. Up to about 60 m
///    from the shore on land, the seconds since it has passed the shore, and negative.
/// 3. The way to the shore along x in the lower byte and along z in the upper one, both signed
///    and multiplied by 127. The vector is 1 long up to 300 m from land, and gets shorter from
///    there. At 600 m it is 0, as on land that no wave reaches, and there the third number is 0 too and means nothing.
pub type BedPoint = [u16; 4];

// Sixteen optional 256 m squares of 2 m triangles. The propagation grid stays at 8 m.
type Tiles = [Option<Arc<[u16]>>; 16];

/// The bed of one sector.
#[derive(Clone, Debug, PartialEq)]
pub struct Page(Arc<[BedPoint]>, Option<Arc<Tiles>>);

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
            && match (&self.1, &other.1) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            }
    }

    fn new(points: Vec<BedPoint>) -> Self {
        debug_assert_eq!(points.len(), BED_SIDE * BED_SIDE);
        if points.iter().all(|point| *point == points[0]) {
            Self::flat(points[0])
        } else {
            Self(points.into(), None)
        }
    }

    fn flat(point: BedPoint) -> Self {
        Self([point].into(), None)
    }

    /// Fine ground heights, encoded like the first number of a [`BedPoint`].
    /// See [`Bed::fit_shore`] for the layout.
    pub fn contact(&self, tile: usize) -> Option<&[u16]> {
        self.1.as_ref()?.get(tile)?.as_deref()
    }

    // Heights relative to the bed level. Split each square along its low-low to high-high diagonal.
    fn ground(&self, local: Vec3) -> Option<f32> {
        self.1.as_ref()?;
        let at = [local.x, local.z].map(|v| (v + SECTOR_SIZE * 0.5) * (4.0 / BED_SPACING));
        let [x, z] = at.map(|v| (v as usize).min(4 * BED_QUADS - 1));
        let [u, v] = [at[0] - x as f32, at[1] - z as f32];
        let tile = self.contact(x / BED_QUADS + 4 * (z / BED_QUADS))?;
        let i = x % BED_QUADS + BED_SIDE * (z % BED_QUADS);
        let [a, b, c, d] = [i, i + 1, i + BED_SIDE, i + BED_SIDE + 1]
            .map(|n| f32::from(tile[n]) - BED_LOWEST * BED_STEPS);
        let [dx, dz] = if u > v {
            [b - a, d - b]
        } else {
            [d - c, c - a]
        };
        Some((a + dx * u + dz * v) / BED_STEPS)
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
    /// fast as the root of gravity times depth. Breaking ones pile up water, which counts as
    /// half a metre.
    pub time: f32,
    /// The way to the shore, 1 long.
    pub towards: Vec2,
    /// 1 near the shore, and less from 300 m on, down to 0 at 600 m.
    pub near: f32,
}

/// What a wave that runs to the shore needs to know of a place.
///
/// Waves follow a smooth parabola over the nine closest points. Near the waterline only
/// depth follows the detailed triangles when available. This keeps travel and slope smooth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coast {
    /// The depth of the water at rest. Negative on land.
    pub depth: f32,
    /// How the smoothed depth changes along x and z, in metres per metre.
    pub slope: Vec2,
    /// The seconds to the shore, negative on land.
    pub time: f32,
    /// The way to the shore, at most 1 long. Shorter far away from the shore, and 0 where no
    /// wave runs to it.
    pub towards: Vec2,
}

/// The bed of the sea: how high the ground is below it.
///
/// Servers and clients have it from the same file, so that they agree on the depth. Between
/// its points it is bilinear except where fitted to shore triangles. Sectors that it does not have are deep sea, or land in a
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

    /// Fits the shoreline to 129 × 129 ground heights in metres at 2 m intervals.
    /// The sector contains 4 × 4 tiles. Both tiles and heights run first along x,
    /// then z, from the lowest corner. Adjacent tiles share their edge vertices.
    ///
    /// # Errors
    ///
    /// The sector must be loaded, the tile in 0..16 and all heights finite.
    pub fn fit_shore(
        &mut self,
        sector: Sector,
        tile: usize,
        heights: impl ExactSizeIterator<Item = f32>,
    ) -> std::io::Result<()> {
        use std::io::{Error, ErrorKind};
        let bad = || {
            Error::new(
                ErrorKind::InvalidInput,
                "invalid shore tile or missing bed page",
            )
        };
        let page = self.pages.get_mut(&sector).ok_or_else(bad)?;
        if tile >= 16 || heights.len() != BED_SIDE * BED_SIDE {
            return Err(bad());
        }
        let mut values = Vec::with_capacity(heights.len());
        for height in heights {
            if !height.is_finite() {
                return Err(bad());
            }
            let n = ((height - self.level + BED_LOWEST) * BED_STEPS).round();
            values.push(n.clamp(0.0, f32::from(MOST_HEIGHT)) as u16);
        }
        if values.len() != BED_SIDE * BED_SIDE {
            return Err(bad());
        }
        let tiles = page.1.get_or_insert_with(|| Arc::new(Default::default()));
        Arc::make_mut(tiles)[tile] = Some(values.into());
        Ok(())
    }

    /// Forgets a page. Returns whether it was there.
    pub fn remove(&mut self, sector: Sector) -> bool {
        self.pages.remove(&sector).is_some()
    }

    /// Keeps the waves that run to the shore away from a place, such as the mouth of a river or
    /// a harbour. There are none up to half of `radius` metres away, and all of them from
    /// `radius` on. Waves of the open sea still come.
    ///
    /// Rivers have no such waves, so without this there can be a step where one flows into the
    /// sea.
    pub fn shelter(&mut self, position: Position, radius: f32) {
        let reach = radius.max(0.0) + BED_SPACING;
        let steps = (reach / SECTOR_SIZE).ceil().min(64.0) as i32;
        for z in -steps..=steps {
            for x in -steps..=steps {
                let sector = Sector::new(
                    position.sector.x.wrapping_add(x),
                    position.sector.z.wrapping_add(z),
                );
                let Some(page) = self.pages.get_mut(&sector) else {
                    continue;
                };
                if page.is_flat() {
                    continue;
                }
                let corner = Vec2::new(x as f32, z as f32) * SECTOR_SIZE
                    - Vec2::splat(SECTOR_SIZE / 2.0)
                    - Vec2::new(position.local.x, position.local.z);
                let mut points = page.points().to_vec();
                for (i, point) in points.iter_mut().enumerate() {
                    let at = Vec2::new((i % BED_SIDE) as f32, (i / BED_SIDE) as f32);
                    let away = (corner + at * BED_SPACING).length();
                    let part = (away / radius.max(1e-3) * 2.0 - 1.0).clamp(0.0, 1.0);
                    if part < 1.0 {
                        let way = point[3].to_le_bytes();
                        let way = way.map(|v| (f32::from(v as i8) * part).round() as i8 as u8);
                        point[3] = u16::from_le_bytes(way);
                    }
                }
                if points != page.points() {
                    page.0 = Page::new(points).0;
                }
            }
        }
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
        if let Some(height) = self
            .page(position.sector)
            .and_then(|p| p.ground(position.local))
        {
            return self.level + height;
        }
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
            time: between(points.map(|p| f32::from(p[2])), part) / BED_STEPS - BED_BEFORE,
            towards: way.normalize(),
            near,
        })
    }

    /// The point that is this many points along x and z from the lowest corner of a sector.
    #[inline]
    fn point(&self, sector: Sector, at: [i32; 2]) -> BedPoint {
        let side = BED_QUADS as i32;
        let sector = Sector::new(
            sector.x.wrapping_add(at[0].div_euclid(side)),
            sector.z.wrapping_add(at[1].div_euclid(side)),
        );
        let [x, z] = at.map(|n| n.rem_euclid(side) as usize);
        match self.pages.get(&sector) {
            Some(page) if page.is_flat() => page.0[0],
            Some(page) => page.0[z * BED_SIDE + x],
            None => self.outside,
        }
    }

    /// What waves that run to the shore need to know of a place, for water with this level.
    /// `ground_at` in `points.wgsl` does the same.
    pub fn coast(&self, position: Position, level: f32) -> Coast {
        let at =
            [position.local.x, position.local.z].map(|v| (v + SECTOR_SIZE / 2.0) / BED_SPACING);
        let nearest = at.map(|v| (v + 0.5).floor());
        let [x, z] = [0, 1].map(|axis| {
            let off = at[axis] - nearest[axis];
            [
                0.5 * (0.5 - off) * (0.5 - off),
                0.75 - off * off,
                0.5 * (0.5 + off) * (0.5 + off),
            ]
        });
        // How the weights change.
        let [more_x, more_z] = [0, 1].map(|axis| {
            let off = at[axis] - nearest[axis];
            [off - 0.5, -2.0 * off, off + 0.5]
        });
        let first = nearest.map(|v| v as i32 - 1);
        let mut sums = [0.0_f32; 4];
        let mut slope = Vec2::ZERO;
        for k in 0..9 {
            let (i, j) = (k % 3, k / 3);
            let point = self.point(position.sector, [first[0] + i as i32, first[1] + j as i32]);
            let [low, high] = point[3].to_le_bytes();
            let parts = [
                f32::from(point[0]) - BED_LOWEST * BED_STEPS,
                f32::from(point[2]),
                f32::from(low as i8) / 127.0,
                f32::from(high as i8) / 127.0,
            ];
            let weight = x[i] * z[j];
            for (sum, part) in sums.iter_mut().zip(parts) {
                *sum += part * weight;
            }
            slope += Vec2::new(more_x[i] * z[j], x[i] * more_z[j]) * parts[0];
        }
        let mut depth = (level - self.level) - sums[0] / BED_STEPS;
        if depth.abs() < 4.0
            && let Some(height) = self
                .page(position.sector)
                .and_then(|p| p.ground(position.local))
        {
            let t = ((4.0 - depth.abs()) / 1.5).min(1.0);
            depth += ((level - self.level) - height - depth) * (t * t * (3.0 - 2.0 * t));
        }
        Coast {
            depth,
            slope: slope / -(BED_STEPS * BED_SPACING),
            time: sums[1] / BED_STEPS - BED_BEFORE,
            towards: Vec2::new(sums[2], sums[3]),
        }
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
