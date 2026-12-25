//! Finer land than there is: a page from the one above it.
//!
//! Every second height is that of the coarse page, so the two meet. Those between are on a
//! smooth curve, a little up or down where the ground is steep, as rock is and meadows are not.
//! What is at the edge of a page depends only on what is at the same edge of the coarse one. The
//! page on the other side has the same there, so both agree without knowing each other. All
//! computers get the same land.

use crate::page::{HEIGHT_SIDE, HOLE, WEIGHT_SIDE, slope_normal};
use crate::{PAGE_QUADS, Page, PageId, SPACING, Scale, WEIGHT_QUADS};

/// How far up or down, for each metre between two heights and ground of 45°.
const ROUGH: f32 = 0.055;

/// So many places of the coarse page on each side have a part in a height.
pub(crate) const REACH: i64 = 2;

/// The half of the way from `i` to the next one, on a curve through them and those around. Values
/// beyond the ends go on straight.
fn between(at: impl Fn(usize) -> f32, i: usize, last: usize) -> f32 {
    let (b, c) = (at(i), at(i + 1));
    let a = if i > 0 { at(i - 1) } else { 2.0 * b - c };
    let d = if i + 1 < last { at(i + 2) } else { 2.0 * c - b };
    (9.0 * (b + c) - a - d) / 16.0
}

/// From -1 to 1, without order, but the same on every computer.
fn chance(x: i64, z: i64, level: u8) -> f32 {
    let mut n = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (u64::from(level) << 56);
    n = (n ^ z as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    n = (n ^ (n >> 29)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((n ^ (n >> 32)) as u32 >> 8) as f32 / 8_388_608.0 - 1.0
}

/// The page `id`, from its [parent](PageId::parent).
pub(crate) fn finer(id: PageId, coarse: &Page, scale: Scale) -> Page {
    let mut page = Page::flat(coarse.range[0]);
    let half = PAGE_QUADS / 2;
    let [right, down] = [id.x, id.z].map(|v| (v & 1) as usize * half);
    let is_level = coarse.range[0] == coarse.range[1];
    if !is_level {
        heights(id, coarse, scale, [right, down], &mut page);
    }
    normals(id, coarse, scale, [right, down], is_level, &mut page);

    let [right, down] = [right / 2, down / 2];
    for (to, from) in page.weights.iter_mut().zip(&coarse.weights) {
        for (i, to) in to.iter_mut().enumerate() {
            let (x, z) = (i % WEIGHT_SIDE, i / WEIGHT_SIDE);
            let (x0, z0) = (right + x / 2, down + z / 2);
            let (x1, z1) = (x0 + x % 2, z0 + z % 2);
            debug_assert!(x1 <= WEIGHT_QUADS && z1 <= WEIGHT_QUADS);
            let at = |x: usize, z: usize| from[z * WEIGHT_SIDE + x].map(u16::from);
            let all = [at(x0, z0), at(x1, z0), at(x0, z1), at(x1, z1)];
            for (n, to) in to.iter_mut().enumerate() {
                *to = ((all.iter().map(|w| w[n]).sum::<u16>() + 2) / 4) as u8;
            }
        }
    }
    page.find_range();
    page
}

fn heights(id: PageId, coarse: &Page, scale: Scale, [right, down]: [usize; 2], page: &mut Page) {
    let from = |x: usize, z: usize| f32::from(coarse.heights[z * HEIGHT_SIDE + x]);
    let spacing = SPACING * (1_u32 << id.level) as f32;
    // In numbers of the scale.
    let rough = ROUGH * spacing / scale.step;
    let quads = PAGE_QUADS as i64;
    let up = |x: usize, z: usize| {
        let [a, b] = coarse.normals[z * HEIGHT_SIDE + x].map(f32::from);
        // A hole says nothing about the slope.
        if a < -127.0 {
            return 0.0;
        }
        let level = a * a + b * b;
        (level / (16_129.0 - level).max(1_000.0)).sqrt()
    };
    // Rows of the coarse page, with twice as many places along x.
    let wide = |z: usize, x: usize| {
        let i = right + x / 2;
        if x.is_multiple_of(2) {
            from(i, z)
        } else {
            between(|i| from(i, z), i, PAGE_QUADS)
        }
    };
    let rows: Vec<f32> = (0..HEIGHT_SIDE)
        .flat_map(|z| (0..HEIGHT_SIDE).map(move |x| (x, z)))
        .map(|(x, z)| wide(z, x))
        .collect();
    for z in 0..HEIGHT_SIDE {
        for x in 0..HEIGHT_SIDE {
            let row = down + z / 2;
            let i = z * HEIGHT_SIDE + x;
            let (is_between_x, is_between_z) = (x % 2 == 1, z % 2 == 1);
            if !is_between_x && !is_between_z {
                page.heights[i] = coarse.heights[row * HEIGHT_SIDE + right + x / 2];
                continue;
            }
            let height = if is_between_z {
                between(|z| rows[z * HEIGHT_SIDE + x], row, PAGE_QUADS)
            } else {
                rows[row * HEIGHT_SIDE + x]
            };
            let (x0, x1) = (right + x / 2, right + x.div_ceil(2));
            let (z0, z1) = (row, down + z.div_ceil(2));
            let steep = (up(x0, z0) + up(x1, z1)) / 2.0;
            let chance = chance(id.x * quads + x as i64, id.z * quads + z as i64, id.level);
            let height = height + chance * rough * steep.min(2.0);
            page.heights[i] = height.round().clamp(0.0, 65_535.0) as u16;
        }
    }
}

fn normals(
    id: PageId,
    coarse: &Page,
    scale: Scale,
    [right, down]: [usize; 2],
    is_level: bool,
    page: &mut Page,
) {
    if is_level && coarse.normals.iter().all(|n| *n == [0; 2]) {
        return;
    }
    let times = scale.step / (2.0 * SPACING * (1_u32 << id.level) as f32);
    for i in 0..page.normals.len() {
        let (x, z) = (i % HEIGHT_SIDE, i / HEIGHT_SIDE);
        let (x0, z0) = (right + x / 2, down + z / 2);
        let (x1, z1) = (x0 + x % 2, z0 + z % 2);
        let at = |x: usize, z: usize| coarse.normals[z * HEIGHT_SIDE + x];
        let is_inside = |v: usize| v > 0 && v < PAGE_QUADS;
        page.normals[i] = if at(x0, z0) == HOLE {
            HOLE
        } else if is_inside(x) && is_inside(z) {
            let h = |i: usize| f32::from(page.heights[i]);
            slope_normal(
                (h(i - 1) - h(i + 1)) * times,
                (h(i - HEIGHT_SIDE) - h(i + HEIGHT_SIDE)) * times,
            )
        } else {
            // What is behind the edge is not known here.
            let all = [at(x0, z0), at(x1, z0), at(x0, z1), at(x1, z1)];
            let all = all.map(|n| if n == HOLE { [0; 2] } else { n });
            [0, 1].map(|n| {
                let sum: i32 = all.iter().map(|v| i32::from(v[n])).sum();
                (sum as f32 / 4.0).round() as i8
            })
        };
    }
}
