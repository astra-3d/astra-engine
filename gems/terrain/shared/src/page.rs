//! Pages, and where they are.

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

    pub(crate) fn find_range(&mut self) {
        let start = [u16::MAX, u16::MIN];
        let wider = |[low, high]: [u16; 2], &h: &u16| [low.min(h), high.max(h)];
        self.range = self.heights.iter().fold(start, wider);
    }

    /// The page above four others. A page that is missing leaves `ground` as it is there.
    pub(crate) fn above(children: [Option<&Page>; 4], ground: u16) -> Self {
        let mut page = Self::flat(ground);
        for (i, child) in children.iter().enumerate() {
            let Some(child) = child else { continue };
            let quarter = [i % 2, i / 2];
            // Every second height, never a mean: then a coarse page meets a fine one.
            halve(
                &child.heights,
                &mut page.heights,
                PAGE_QUADS,
                quarter,
                |at| at(0, 0),
            );
            halve(&child.normals, &mut page.normals, PAGE_QUADS, quarter, mean);
            for (from, to) in child.weights.iter().zip(&mut page.weights) {
                halve(from, to, WEIGHT_QUADS, quarter, mean);
            }
        }
        page.find_range();
        page
    }
}

/// Fills a quarter of a grid from a whole one with twice the density. `pick` gets the values
/// around a place by their distance from it.
///
/// On an edge of the page it only gets values of that edge, and in a corner only the corner.
/// The neighbour has the same ones, so both come to the same result.
fn halve<T: Copy>(
    from: &[T],
    to: &mut [T],
    quads: usize,
    [right, down]: [usize; 2],
    pick: impl Fn(&dyn Fn(isize, isize) -> T) -> T,
) {
    let side = quads + 1;
    for z in 0..=quads / 2 {
        for x in 0..=quads / 2 {
            let (cx, cz) = (x * 2, z * 2);
            let step = |center: usize, by: isize| {
                let is_edge = center == 0 || center == quads;
                center.wrapping_add_signed(if is_edge { 0 } else { by })
            };
            let at = |dx, dz| from[step(cz, dz) * side + step(cx, dx)];
            let place = (z + down * quads / 2) * side + x + right * quads / 2;
            to[place] = pick(&at);
        }
    }
}

/// What the means are made of.
trait Channel: Copy {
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

/// The mean of the nine values around, the near ones counting more.
fn mean<C: Channel, const N: usize>(at: &dyn Fn(isize, isize) -> [C; N]) -> [C; N] {
    let mut sum = [0_i32; N];
    for dz in -1..=1_isize {
        for dx in -1..=1_isize {
            let weight = (2 - dx.abs()) * (2 - dz.abs());
            for (sum, value) in sum.iter_mut().zip(at(dx, dz)) {
                *sum += value.wide() * weight as i32;
            }
        }
    }
    sum.map(|sum| C::narrow((sum + 8).div_euclid(16)))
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
