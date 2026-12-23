//! An island with beaches, a lagoon behind a reef, a lake in the hills, and a river from there
//! to the sea.

pub mod boat;

use std::io::Result;

use ae_gem_terrain_client::*;
use ae_gem_water_client::{Bed, Lake, LakeShape, Refused, River, RiverPoint};
use astra_engine_client::prelude::*;

/// Sectors along a side of the land. The middle of the island is the middle of sector (0, 0).
pub const SECTORS: i32 = 8;
const MIDDLE: f64 = SECTORS as f64 / 2.0 * 1024.0 + 512.0;

/// Where the lake is, its height and how far it goes.
pub const LAKE: ([f32; 2], f32, f32) = ([250.0, -150.0], 60.0, 175.0);

/// The river: places along x and z, and the height of its water.
pub const RIVER: [[f32; 3]; 9] = [
    [330.0, -90.0, 60.0],
    [420.0, -30.0, 59.6],
    [530.0, 60.0, 50.0],
    [640.0, 210.0, 36.0],
    [790.0, 290.0, 22.0],
    [940.0, 420.0, 10.0],
    [1_080.0, 560.0, 3.5],
    [1_250.0, 700.0, 0.6],
    [1_480.0, 880.0, 0.0],
];

/// Half the width of the river.
pub const RIVER_WIDE: f32 = 9.0;

/// A number from 0 to 1 for every corner of a grid, and smooth ones between them.
fn noise(x: f64, z: f64) -> f64 {
    let corner = |x: f64, z: f64| {
        let mut n = (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        n = (n ^ (z as i64 as u64)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        n = (n ^ (n >> 29)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (n >> 40) as f64 / (1_u64 << 24) as f64
    };
    let (left, top) = (x.floor(), z.floor());
    let ease = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (across, down) = (ease(x - left), ease(z - top));
    let row = |z| corner(left, z) * (1.0 - across) + corner(left + 1.0, z) * across;
    row(top) * (1.0 - down) + row(top + 1.0) * down
}

fn rough(x: f64, z: f64, length: f64) -> f64 {
    let part = |i: i32| {
        let size = length / 2_f64.powi(i);
        noise(x / size + 17.3 * f64::from(i), z / size) / 2_f64.powi(i + 1)
    };
    (0..5).map(part).sum::<f64>()
}

fn step(from: f64, to: f64, v: f64) -> f64 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far a place is from the river, and the height of the river there.
fn river(x: f64, z: f64) -> (f64, f64) {
    let mut best = (f64::MAX, 0.0);
    for pair in RIVER.windows(2) {
        let [a, b] = [pair[0], pair[1]].map(|p| p.map(f64::from));
        let way = [b[0] - a[0], b[1] - a[1]];
        let part = ((x - a[0]) * way[0] + (z - a[1]) * way[1]) / (way[0].powi(2) + way[1].powi(2));
        let part = part.clamp(0.0, 1.0);
        let away = (x - a[0] - way[0] * part).hypot(z - a[1] - way[1] * part);
        if away < best.0 {
            best = (away, a[2] + (b[2] - a[2]) * part);
        }
    }
    best
}

/// The height of the ground, for metres from the middle of the island.
pub fn height(x: f64, z: f64) -> f64 {
    let around = x.hypot(z);
    let coast = 1_150.0 + 700.0 * rough(x + 9_000.0, z + 5_000.0, 900.0);
    let inland = coast - around;
    // Waves have made the sand smooth.
    let bumps = (rough(x, z, 60.0) * 1.2 - 0.6) * (1.0 - 0.8 * (-(inland / 110.0).powi(2)).exp());
    let mut height = if inland < 0.0 {
        // Steep where waves run up and down, and gentle where they break.
        let shelf = -0.8 * (1.0 - (inland / 15.0).exp()) - 8.6 * (1.0 - (inland / 420.0).exp());
        let reef = 4.2 * (-((inland + 330.0) / 45.0).powi(2)).exp() * rough(x, z, 160.0) * 1.6;
        shelf + reef - 90.0 * step(-380.0, -1_100.0, inland) + bumps
    } else {
        let hills = 40.0 + 190.0 * rough(x, z, 700.0).powi(2) * 1.6;
        let beach = 0.8 * (1.0 - (-inland / 15.0).exp()) + inland.min(90.0) / 34.0;
        beach + step(50.0, 800.0, inland) * hills + bumps
    };
    let ([lake_x, lake_z], level, wide) = LAKE;
    let away = (x - f64::from(lake_x)).hypot(z - f64::from(lake_z));
    let edge = f64::from(wide) * (0.86 + 0.28 * rough(x + 400.0, z, 220.0));
    let shore = f64::from(level) + 1.5;
    height += (shore - height) * step(edge * 1.9, edge * 1.1, away);
    if away < edge * 1.12 {
        height -= 16.0 * (1.0 - (away / (edge * 1.12)).powi(2));
    }
    let (off, water) = river(x, z);
    let wide = f64::from(RIVER_WIDE);
    height += (water + 1.0 - height).min(0.0) * step(70.0, wide * 1.3, off);
    if height > water - 4.0 {
        let bed = water - 2.4 * (1.0 - (off / wide).powi(2)).max(-0.4);
        // Banks are raised where the land is too low, but not in the lake or the sea.
        let on_land = step(edge * 1.0, edge * 1.12, away) * step(10.0, 90.0, inland);
        let change = bed - height;
        let part = if change > 0.0 { on_land } else { 1.0 };
        height += change * part * step(wide * 1.35, wide * 0.95, off);
    }
    height
}

/// The island as land that can be cooked.
pub struct Island;

impl Ground for Island {
    fn height(&self, x: f64, z: f64) -> f32 {
        height(x - MIDDLE, z - MIDDLE) as f32
    }

    fn layers(&self, x: f64, z: f64) -> [f32; 8] {
        let height = self.height(x, z);
        let slope = |other: f32| (other - height) / 4.0;
        let steep = slope(self.height(x + 4.0, z)).hypot(slope(self.height(x, z + 4.0)));
        let part = |from: f32, to: f32, v: f32| ((v - from) / (to - from)).clamp(0.0, 1.0);
        let rock = part(0.6, 0.9, steep);
        let (off, _) = river(x - MIDDLE, z - MIDDLE);
        let bank = part(RIVER_WIDE * 2.0, RIVER_WIDE * 1.2, off as f32);
        let sand = part(4.5, 3.0, height).max(bank * 0.8) * (1.0 - rock);
        let patches = noise(x / 90.0, z / 90.0) as f32;
        let forest =
            part(0.5, 0.6, patches) * part(8.0, 14.0, height) * (1.0 - rock) * (1.0 - sand);
        [1.0 - rock - sand, rock, sand, 0.0, forest, 0.0, 0.0, 0.0]
    }
}

impl Source for Island {
    type Ground<'a> = Self;

    fn ground(&self, _: [f64; 2], _: f64) -> Result<Self> {
        Ok(Self)
    }
}

/// Cooks the island into an empty folder.
pub fn cook_island(folder: &std::path::Path) -> Result<Land> {
    let half = SECTORS / 2;
    let area = Area {
        first: Sector::new(-half, -half),
        size: [SECTORS as u32; 2],
    };
    let mut scale = Scale::for_range(-120.0, 400.0);
    // Outside of the land there is deep water, and not a floor as high as the sea.
    scale.empty = -120.0;
    cook(&Island, area, scale, folder)
}

/// Read the very same quantized vertices that the nearest terrain mesh draws.
/// Retain only the tiles that can meet the surf.
pub fn fit_beach(island: &Land, bed: &mut Bed) -> Result<()> {
    let scale = island.scale();
    let near = |range: [u16; 2]| {
        let [low, high] = range.map(|h| scale.metres(h));
        low <= 4.0 && high >= -4.0
    };
    let half = SECTORS / 2;
    for z in -half..half {
        for x in -half..half {
            let sector = Sector::new(x, z);
            if bed.page(sector).is_none() {
                continue;
            }
            let base = PageId::of_sector(sector);
            for tile in 0..16 {
                let id = PageId {
                    level: 0,
                    x: base.x * 4 + tile % 4,
                    z: base.z * 4 + tile / 4,
                };
                let page = island.read(id)?;
                if near(page.range) {
                    bed.fit_shore(
                        sector,
                        tile as usize,
                        page.heights.into_iter().map(|n| scale.metres(n)),
                    )?;
                }
            }
        }
    }
    Ok(())
}

/// Keeps the surf out of the mouth of the river.
pub fn shelter(bed: &mut Bed, river: &River) {
    let mut line = river.line().map(|at| Position::new(river.sector(), at));
    if let Some(mouth) = line.find(|at| bed.depth(*at, 0.0) > 0.0) {
        bed.shelter(mouth, 160.0);
    }
}

/// The lake and the river of the island. Their banks are where the ground is as high as the
/// water.
pub fn waters(bed: &Bed) -> std::result::Result<(Lake, River), Refused> {
    let ([x, z], level, wide) = LAKE;
    let outline = (0..180).map(|i| {
        let way = Vec2::from_angle(-f32::to_radians(i as f32 * 2.0));
        let mut away = wide * 0.5;
        // Where the river leaves, there is no bank.
        while away < wide * 1.12 {
            let at = Vec2::new(x, z) + way * away;
            if height(f64::from(at.x), f64::from(at.y)) as f32 > level {
                break;
            }
            away += 0.25;
        }
        Vec2::new(x, z) + way * away
    });
    let mut shape = LakeShape {
        outline: outline.collect(),
        level,
        ..LakeShape::default()
    };
    shape.fit(Sector::ORIGIN, |place| {
        let way = place - Position::default();
        Some(height(f64::from(way.x), f64::from(way.z)) as f32)
    })?;
    let lake = Lake::new(Sector::ORIGIN, shape)?;
    let points = RIVER.map(|[x, z, water]| RiverPoint {
        place: Vec3::new(x, water, z),
        width: RIVER_WIDE * 2.0,
        depth: 2.4,
        speed: 1.2,
    });
    let river = River::new(Sector::ORIGIN, &points)?
        .out_of_water(lake.level(), |place| lake.distance(place) > 0.0)?
        .into_water(0.0, |place| bed.depth(place, 0.0) > 0.0)?;
    Ok((lake, river))
}
