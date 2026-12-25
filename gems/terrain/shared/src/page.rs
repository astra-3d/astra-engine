//! Pages, and where they are.

use std::io::Result;

use astra_engine::prelude::*;
use astra_engine::world::SECTOR_SIZE;

/// How many levels there are. A page of the last is 32 km wide.
pub const LEVELS: u8 = 8;

/// Quads along a side of a page. It has one more height than that, because neighbours both
/// have the heights on their common edge.
pub const PAGE_QUADS: usize = 128;

/// The width of a quad at level 0, in metres.
pub const SPACING: f32 = 2.0;

/// Weights of ground layers are half as dense as heights.
pub const WEIGHT_QUADS: usize = PAGE_QUADS / 2;

/// The ground layers, in the order of the weights in a page.
pub const LAYERS: [&str; 8] = [
    "grass", "rock", "sand", "snow", "forest", "built", "roads", "water",
];

/// The level at which a page is as large as a sector.
pub(crate) const SECTOR_LEVEL: u8 = 2;

pub(crate) const HEIGHT_SIDE: usize = PAGE_QUADS + 1;
pub(crate) const WEIGHT_SIDE: usize = WEIGHT_QUADS + 1;

/// Names a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PageId {
    /// 0 is the finest.
    pub level: u8,
    /// Pages of this level to the right of the sector at the origin.
    pub x: i64,
    /// Pages of this level towards the viewer.
    pub z: i64,
}

impl PageId {
    /// The page that covers exactly this sector.
    pub fn of_sector(sector: Sector) -> Self {
        Self {
            level: SECTOR_LEVEL,
            x: sector.x.into(),
            z: sector.z.into(),
        }
    }

    /// The page of a level that a place is in.
    pub fn at(position: Position, level: u8) -> Self {
        let size = SPACING * PAGE_QUADS as f32;
        let along = |sector: i32, local: f32| {
            let fine = ((local + SECTOR_SIZE / 2.0) / size).floor() as i64;
            ((i64::from(sector) << SECTOR_LEVEL) + fine) >> level
        };
        Self {
            level,
            x: along(position.sector.x, position.local.x),
            z: along(position.sector.z, position.local.z),
        }
    }

    /// The length of a side, in metres.
    pub fn size(self) -> f32 {
        SPACING * (PAGE_QUADS << self.level) as f32
    }

    /// The way from the middle of a sector to the corner with the lowest x and z.
    pub fn corner_from(self, sector: Sector) -> Vec3 {
        let size = (PAGE_QUADS << self.level) as i64 * SPACING as i64;
        let side = SECTOR_SIZE as i64;
        let along =
            |page: i64, sector: i32| (page * size - i64::from(sector) * side - side / 2) as f32;
        Vec3::new(along(self.x, sector.x), 0.0, along(self.z, sector.z))
    }

    /// The page of the next level that covers this one. None at the last level.
    pub fn parent(self) -> Option<Self> {
        (self.level + 1 < LEVELS).then_some(Self {
            level: self.level + 1,
            x: self.x >> 1,
            z: self.z >> 1,
        })
    }

    /// The four pages of the level below on the same ground: by x, then by z. None at
    /// level 0.
    pub fn children(self) -> Option<[Self; 4]> {
        let level = self.level.checked_sub(1)?;
        Some([(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, z)| Self {
            level,
            x: self.x * 2 + x,
            z: self.z * 2 + z,
        }))
    }
}

/// The land of one page. Rows go from low to high z, and in a row x grows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// The lowest and the highest value in `heights`.
    pub range: [u16; 2],
    /// 129 × 129. A [`Scale`](crate::Scale) turns them into metres.
    pub heights: Vec<u16>,
    /// 129 × 129: x and z of the direction away from the ground, where 127 is 1.
    pub normals: Vec<[i8; 2]>,
    /// 65 × 65 each: how much there is of the first four and the last four [`LAYERS`].
    pub weights: [Vec<[u8; 4]>; 2],
}

impl Page {
    /// Level ground of the first layer.
    pub fn flat(height: u16) -> Self {
        const HEIGHTS: usize = HEIGHT_SIDE * HEIGHT_SIDE;
        const WEIGHTS: usize = WEIGHT_SIDE * WEIGHT_SIDE;
        Self {
            range: [height; 2],
            heights: vec![height; HEIGHTS],
            normals: vec![[0; 2]; HEIGHTS],
            weights: [vec![[255, 0, 0, 0]; WEIGHTS], vec![[0; 4]; WEIGHTS]],
        }
    }

    /// Whether there is a hole at a height, by its number.
    pub fn is_hole(&self, height: usize) -> bool {
        self.normals[height] == HOLE
    }

    pub(crate) fn find_range(&mut self) {
        let start = [u16::MAX, u16::MIN];
        let wider = |[low, high]: [u16; 2], &h: &u16| [low.min(h), high.max(h)];
        self.range = self.heights.iter().fold(start, wider);
    }

    /// The page `id`, from those of the level below. The ground is at `empty` where `below`
    /// has none.
    ///
    /// The pages around the four on the same ground are read as well, so that a mean at an
    /// edge is the same in both pages that have it.
    pub(crate) fn above(
        id: PageId,
        empty: u16,
        below: impl Fn(PageId) -> Result<Option<Page>>,
    ) -> Result<Self> {
        let mut page = Self::flat(empty);
        let mut heights = Around::new(PAGE_QUADS);
        let mut normals = Around::new(PAGE_QUADS);
        let mut weights = [(); 2].map(|()| Around::new(WEIGHT_QUADS));
        for (x, z) in (-1..=2).flat_map(|z| (-1..=2).map(move |x| (x, z))) {
            let child = PageId {
                level: id.level - 1,
                x: id.x * 2 + x,
                z: id.z * 2 + z,
            };
            let Some(child) = below(child)? else { continue };
            heights.put([x, z], &child.heights);
            normals.put([x, z], &child.normals);
            for (around, values) in weights.iter_mut().zip(&child.weights) {
                around.put([x, z], values);
            }
        }
        // Every second height, never a mean: then a coarse page meets a fine one.
        heights.halve(&mut page.heights, |at| {
            at(0, 0).expect("asked only where there is one")
        });
        normals.halve(&mut page.normals, mean_normal);
        for (around, values) in weights.iter().zip(&mut page.weights) {
            around.halve(values, mean);
        }
        page.find_range();
        Ok(page)
    }
}

/// The values of two by two pages and one more on each side, as far as they are known.
struct Around<T> {
    quads: usize,
    values: Vec<Option<T>>,
}

impl<T: Copy> Around<T> {
    fn new(quads: usize) -> Self {
        let side = quads * 2 + 3;
        Self {
            quads,
            values: vec![None; side * side],
        }
    }

    /// Puts in what there is room for of the page at these steps from the first.
    fn put(&mut self, [right, down]: [i64; 2], page: &[T]) {
        let quads = self.quads as i64;
        let side = quads * 2 + 3;
        // From the first to the last value that has a place here.
        let span =
            |step: i64| (-1 - step * quads).max(0)..=(quads * 2 + 1 - step * quads).min(quads);
        for z in span(down) {
            let (first, last) = span(right).into_inner();
            let from = (z * (quads + 1) + first) as usize..=(z * (quads + 1) + last) as usize;
            let to = (z + down * quads + 1) * side + first + right * quads + 1;
            for (value, &from) in self.values[to as usize..].iter_mut().zip(&page[from]) {
                *value = Some(from);
            }
        }
    }

    /// Every second value, where it is known. `pick` gets those around it by their distance
    /// from it.
    fn halve(&self, to: &mut [T], pick: impl Fn(&dyn Fn(isize, isize) -> Option<T>) -> T) {
        let side = self.quads * 2 + 3;
        for (i, to) in to.iter_mut().enumerate() {
            let (x, z) = (i % (self.quads + 1), i / (self.quads + 1));
            let middle = (z * 2 + 1) * side + x * 2 + 1;
            if self.values[middle].is_some() {
                *to = pick(&|dx, dz| {
                    self.values[middle.wrapping_add_signed(dz * side as isize + dx)]
                });
            }
        }
    }
}

/// What the means are made of.
pub(crate) trait Channel: Copy {
    fn wide(self) -> i32;
    fn narrow(value: i32) -> Self;
}

impl Channel for u8 {
    fn wide(self) -> i32 {
        self.into()
    }
    fn narrow(value: i32) -> Self {
        value as u8
    }
}

impl Channel for i8 {
    fn wide(self) -> i32 {
        self.into()
    }
    fn narrow(value: i32) -> Self {
        value as i8
    }
}

/// In place of a normal where the ground has a hole. No normal is like this, as they are at most
/// 127 long.
pub(crate) const HOLE: [i8; 2] = [-128; 2];

/// The way out of ground with these slopes along x and z. Every computer gets the same.
pub(crate) fn slope_normal(x: f32, z: f32) -> [i8; 2] {
    let long = (x * x + z * z + 1.0).sqrt();
    [x, z].map(|v| (v / long * 127.0).round() as i8)
}

/// The same as [`mean`], without holes. A hole stays one where a coarse page has its middle.
pub(crate) fn mean_normal(at: &dyn Fn(isize, isize) -> Option<[i8; 2]>) -> [i8; 2] {
    if at(0, 0) == Some(HOLE) {
        return HOLE;
    }
    mean(&|dx, dz| at(dx, dz).filter(|normal| *normal != HOLE))
}

/// The mean of the up to nine values around, the near ones counting more.
pub(crate) fn mean<C: Channel, const N: usize>(
    at: &dyn Fn(isize, isize) -> Option<[C; N]>,
) -> [C; N] {
    let mut sum = [0_i32; N];
    let mut count = 0;
    for (dx, dz) in (-1..=1_isize).flat_map(|z| (-1..=1_isize).map(move |x| (x, z))) {
        let Some(values) = at(dx, dz) else { continue };
        let weight = ((2 - dx.abs()) * (2 - dz.abs())) as i32;
        count += weight;
        for (sum, value) in sum.iter_mut().zip(values) {
            *sum += value.wide() * weight;
        }
    }
    sum.map(|sum| C::narrow((sum + count / 2).div_euclid(count)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_inside_its_page_at_every_level() {
        for sector in [
            Sector::ORIGIN,
            Sector::new(-1, 5),
            Sector::new(i32::MIN, i32::MAX),
        ] {
            for local in [
                Vec3::ZERO,
                Vec3::new(-511.0, 0.0, 300.0),
                Vec3::new(255.9, 0.0, -0.1),
            ] {
                let position = Position::new(sector, local);
                let mut below: Option<PageId> = None;
                for level in 0..LEVELS {
                    let page = PageId::at(position, level);
                    let way = local - page.corner_from(sector);
                    assert!((0.0..page.size()).contains(&way.x), "{page:?} {way}");
                    assert!((0.0..page.size()).contains(&way.z), "{page:?} {way}");
                    if let Some(below) = below {
                        assert_eq!(below.parent(), Some(page));
                        assert!(page.children().unwrap().contains(&below));
                    }
                    below = Some(page);
                }
                assert_eq!(PageId::at(position, 2), PageId::of_sector(sector));
            }
        }
    }
}
