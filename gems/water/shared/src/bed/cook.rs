//! From the height of the ground to the pages of a bed.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::io::{Error, ErrorKind, Result};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use astra_engine::prelude::*;
use astra_engine::world::SECTOR_SIZE;

use super::{
    BED_BEFORE, BED_LOWEST, BED_QUADS, BED_SIDE, BED_SPACING, BED_STEPS, Bed, MOST_CALM,
    MOST_HEIGHT, Page, TIDE,
};
use crate::sea::GRAVITY;
use crate::shallow::STEEPEST;

/// How many points around a sector are looked at, so that sectors agree at their borders.
/// Nothing that is worked out here reaches as far.
const MARGIN: usize = BED_QUADS - 1;
const WIDE: usize = MARGIN + BED_SIDE + MARGIN;
const POINTS: usize = WIDE * WIDE;

/// By how much the depth for waves may grow from one point to the next, and to the next one
/// across.
const GROWS: [i32; 2] = {
    let step = (STEEPEST * BED_SPACING * BED_STEPS) as i32;
    [step, (step as f64 * std::f64::consts::SQRT_2) as i32]
};

/// The way to the shore is told up to here, and fades from half of it.
const SHORE: f32 = 600.0;
/// How many points a wave is followed on its way to the shore.
const FOLLOWED: u16 = 120;
/// The same for the land that it can run up.
const CLIMBED: u16 = 14;
/// Up to this many metres from the shore, more or less.
const BEACH: f32 = 64.0;
/// Water at the shore is this much deeper on average than without waves, so they are not
/// endlessly slow there. In metres.
const PILED: f32 = 0.5;

/// The heights of the points of a sector, as the numbers in [`BedPoint`](super::BedPoint). Without the last
/// ones, which belong to the next sector. Only one, if all are the same.
type Ground = Vec<u16>;

impl Bed {
    /// Makes the bed of a rectangle of sectors: `size` of them along x and z, beginning with
    /// `first`.
    ///
    /// `ground` gives the height of the ground at a place, and is asked by all cores at once,
    /// also up to one sector outside of the rectangle. The same place must always give the
    /// same height. Land from the terrain gem can be asked with `Relief::height`; give a very
    /// low height where there is none. `level` is the height of the sea.
    ///
    /// Beyond the rectangle the sea is deep, so it should go on until land is out of reach.
    ///
    /// ```
    /// use ae_gem_water::Bed;
    /// use astra_engine::prelude::*;
    ///
    /// // A beach that rises towards x.
    /// let height = |place: Position| {
    ///     let way = place - Position::default();
    ///     (way.x * 0.05).clamp(-100.0, 50.0)
    /// };
    /// let bed = Bed::cook(Sector::new(-1, 0), [2, 1], 0.0, height).unwrap();
    /// let place = Position::new(Sector::ORIGIN, Vec3::new(-40.0, 0.0, 3.0));
    /// assert!((bed.depth(place, 0.0) - 2.0).abs() < 0.01);
    /// ```
    ///
    /// # Errors
    ///
    /// If the level or a height is not a number.
    pub fn cook(
        first: Sector,
        size: [u32; 2],
        level: f32,
        ground: impl Fn(Position) -> f32 + Sync,
    ) -> Result<Self> {
        if !level.is_finite() {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "the level is no number",
            ));
        }
        let mut bed = Self::deep(level);
        let [width, depth] = size.map(|n| n as usize);
        let sector = |x: usize, z: usize| {
            // One to the side, for what is outside of the rectangle.
            Sector::new(
                first.x.wrapping_add(x as i32).wrapping_sub(1),
                first.z.wrapping_add(z as i32).wrapping_sub(1),
            )
        };
        let row = |z| -> Result<Vec<Ground>> {
            in_parallel(width + 2, |x| sample(sector(x, z), level, &ground))
        };
        if width == 0 || depth == 0 {
            return Ok(bed);
        }
        let mut rows = [row(0)?, row(1)?, row(2)?];
        for z in 0..depth {
            let pages = in_parallel(width, |x| {
                Ok(page(
                    [0, 1, 2].map(|dz| [0, 1, 2].map(|dx| &rows[dz][x + dx][..])),
                ))
            })?;
            for (x, page) in pages.into_iter().enumerate() {
                if page.points() != [bed.outside] {
                    bed.insert(sector(x + 1, z + 1), page);
                }
            }
            if z + 1 < depth {
                rows.rotate_left(1);
                rows[2] = row(z + 3)?;
            }
        }
        Ok(bed)
    }
}

/// Does all of `0..count` on all cores. The results are in order.
fn in_parallel<T: Send>(count: usize, work: impl Fn(usize) -> Result<T> + Sync) -> Result<Vec<T>> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new((0..count).map(|_| None).collect::<Vec<Option<Result<T>>>>());
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..threads.min(count) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= count {
                        break;
                    }
                    let result = work(i);
                    done.lock().expect("no panic while held")[i] = Some(result);
                }
            });
        }
    });
    let done = done.into_inner().expect("no panic while held");
    done.into_iter().map(|r| r.expect("all are done")).collect()
}

fn sample(sector: Sector, level: f32, ground: &impl Fn(Position) -> f32) -> Result<Ground> {
    let mut heights = Vec::with_capacity(BED_QUADS * BED_QUADS);
    for i in 0..BED_QUADS * BED_QUADS {
        let [x, z] =
            [i % BED_QUADS, i / BED_QUADS].map(|n| n as f32 * BED_SPACING - SECTOR_SIZE / 2.0);
        let local = Vec3::new(x, 0.0, z);
        let height = ground(Position { sector, local });
        if height.is_nan() {
            let text = format!("no height at {local} in {sector:?}");
            return Err(Error::new(ErrorKind::InvalidData, text));
        }
        // Too low and too high ones get the nearest number.
        let number = ((height - level + BED_LOWEST) * BED_STEPS).round() as u16;
        heights.push(number.min(MOST_HEIGHT));
    }
    if heights.iter().all(|height| *height == heights[0]) {
        heights.truncate(1);
    }
    Ok(heights)
}

/// The page of the middle one of nine sectors.
fn page(near: [[&[u16]; 3]; 3]) -> Page {
    let first = near[0][0];
    let level_number = (BED_LOWEST * BED_STEPS) as i32;
    if first.len() == 1 && near.iter().flatten().all(|ground| *ground == first) {
        let depth = level_number - i32::from(first[0]);
        return Page::flat([first[0], calm_number(depth), 0, 0]);
    }
    // Depths below the level, in steps.
    let mut depths = Vec::with_capacity(POINTS);
    for z in 0..WIDE {
        let (sector_z, z) = ((z + 1) / BED_QUADS, (z + 1) % BED_QUADS);
        for (sector_x, ground) in near[sector_z].iter().enumerate() {
            let from = usize::from(sector_x == 0);
            if ground.len() == 1 {
                let depth = level_number - i32::from(ground[0]);
                depths.extend((from..BED_QUADS).map(|_| depth));
            } else {
                let row = &ground[z * BED_QUADS + from..(z + 1) * BED_QUADS];
                depths.extend(row.iter().map(|n| level_number - i32::from(*n)));
            }
        }
    }
    debug_assert_eq!(depths.len(), POINTS);

    let low = -(TIDE * BED_STEPS) as i32;
    let mut calm: Vec<i32> = depths.iter().map(|depth| (*depth).max(low)).collect();
    spread(&mut calm, GROWS);
    let shore = shore(&depths);
    let mut points = Vec::with_capacity(BED_SIDE * BED_SIDE);
    for z in 0..BED_SIDE {
        for x in 0..BED_SIDE {
            let i = (z + MARGIN) * WIDE + x + MARGIN;
            let [time, way] = shore.as_ref().map_or([0; 2], |shore| shore.numbers(i));
            let height = (level_number - depths[i]) as u16;
            points.push([height, calm_number(calm[i]), time, way]);
        }
    }
    Page::new(points)
}

fn calm_number(depth: i32) -> u16 {
    let tide = (TIDE * BED_STEPS) as i32;
    (depth + tide).clamp(0, i32::from(MOST_CALM)) as u16
}

/// Makes every number at most as large as those around it and `steps` more: along x and z,
/// and across.
fn spread(numbers: &mut [i32], [along, across]: [i32; 2]) {
    let mut pass = |back: bool| {
        for k in 0..POINTS {
            // Backwards, everything is mirrored.
            let at = |x: usize, z: usize| {
                let i = z * WIDE + x;
                if back { POINTS - 1 - i } else { i }
            };
            let (x, z) = (k % WIDE, k / WIDE);
            let mut least = numbers[at(x, z)];
            if x > 0 {
                least = least.min(numbers[at(x - 1, z)] + along);
            }
            if z > 0 {
                least = least.min(numbers[at(x, z - 1)] + along);
                if x > 0 {
                    least = least.min(numbers[at(x - 1, z - 1)] + across);
                }
                if x + 1 < WIDE {
                    least = least.min(numbers[at(x + 1, z - 1)] + across);
                }
            }
            numbers[at(x, z)] = least;
        }
    };
    pass(false);
    pass(true);
}

/// How waves reach the shore, for all points.
struct ToShore {
    /// In seconds, and negative on land, where the wave has passed the shore. Not finite where
    /// no wave was followed.
    times: Vec<f32>,
    /// How well the time is known: less at the end of the land that waves can run up.
    known: Vec<f32>,
    /// The distance to the nearest land, in centimetres.
    away: Vec<i32>,
}

/// How fast a wave is over this depth, in metres per second.
fn speed(depth: f32) -> f32 {
    (GRAVITY as f32 * (depth.max(0.0) + PILED)).sqrt()
}

/// The seconds that waves take between the shore and each point of the sea, or of the land.
/// Infinite if none was followed there.
///
/// They are followed from the shore, always the earliest one first (the fast marching method
/// by J. Sethian, 1996).
fn march(depths: &[i32], is_land: &[bool], on_land: bool, followed: u16) -> Vec<f32> {
    let metres = |i: usize| depths[i] as f32 / BED_STEPS;
    let around = |i: usize| {
        let (x, z) = (i % WIDE, i / WIDE);
        [
            [(x > 0).then(|| i - 1), (x + 1 < WIDE).then(|| i + 1)],
            [(z > 0).then(|| i - WIDE), (z + 1 < WIDE).then(|| i + WIDE)],
        ]
    };
    let is_other = |i: usize| is_land[i] != on_land;
    let mut times = vec![f32::INFINITY; POINTS];
    let mut steps = vec![0_u16; POINTS];
    let mut is_done: Vec<bool> = (0..POINTS).map(is_other).collect();
    let mut next = BinaryHeap::new();
    // Between a point in the water and one on land, the bed is a slope.
    for i in (0..POINTS).filter(|i| !is_other(*i)) {
        let depth = metres(i);
        let mut sum = 0.0;
        for pair in around(i) {
            let ways = pair.into_iter().flatten().filter(|n| is_other(*n));
            let way = ways.map(|n| BED_SPACING * (depth / (depth - metres(n))).max(0.01));
            let time = way.fold(f32::INFINITY, f32::min) / speed(depth / 2.0);
            sum += 1.0 / (time * time);
        }
        if sum > 0.0 {
            times[i] = 1.0 / sum.sqrt();
            next.push(Reverse((times[i].to_bits(), i)));
        }
    }
    while let Some(Reverse((time, i))) = next.pop() {
        if is_done[i] || time != times[i].to_bits() {
            continue;
        }
        is_done[i] = true;
        if steps[i] >= followed {
            continue;
        }
        for n in around(i).into_iter().flatten().flatten() {
            if is_done[n] {
                continue;
            }
            let mut most_steps = 0;
            let earliest = around(n).map(|pair| {
                let from = pair.into_iter().flatten();
                let from = from.filter(|m| is_done[*m] && !is_other(*m) && steps[*m] < followed);
                from.fold(f32::INFINITY, |least, m| {
                    most_steps = most_steps.max(steps[m]);
                    least.min(times[m])
                })
            });
            let takes = BED_SPACING / speed(metres(n));
            let [a, b] = earliest;
            let time = if (a - b).abs() < takes {
                (a + b + (2.0 * takes * takes - (a - b) * (a - b)).sqrt()) / 2.0
            } else {
                a.min(b) + takes
            };
            if time < times[n] {
                times[n] = time;
                steps[n] = most_steps + 1;
                next.push(Reverse((time.to_bits(), n)));
            }
        }
    }
    times
}

/// None if there is no shore.
fn shore(depths: &[i32]) -> Option<ToShore> {
    let is_land: Vec<bool> = depths.iter().map(|depth| *depth <= 0).collect();
    if is_land.iter().all(|land| *land == is_land[0]) {
        return None;
    }
    let mut times = march(depths, &is_land, false, FOLLOWED);
    let on_land = march(depths, &is_land, true, CLIMBED);
    let last = BEACH / speed(0.0);
    let mut known = vec![1.0; POINTS];
    for i in (0..POINTS).filter(|i| is_land[*i]) {
        times[i] = -on_land[i];
        known[i] = ((1.0 - on_land[i] / last) * 3.0).clamp(0.0, 1.0);
    }
    let mut away: Vec<i32> = is_land
        .iter()
        .map(|l| if *l { 0 } else { 1 << 20 })
        .collect();
    let step = (BED_SPACING * 100.0) as i32;
    spread(
        &mut away,
        [step, (step as f64 * std::f64::consts::SQRT_2) as i32],
    );
    Some(ToShore { times, known, away })
}

impl ToShore {
    /// The last two numbers of a [`BedPoint`].
    fn numbers(&self, i: usize) -> [u16; 2] {
        let part = (self.away[i] as f32 / 100.0 / SHORE).min(1.0);
        let part = ((1.0 - part) * 2.0).min(1.0);
        let near = part * part * (3.0 - 2.0 * part) * self.known[i];
        let time = |n: usize| self.times[n];
        let rows = [i - WIDE, i, i + WIDE];
        let around = rows.map(|row| [row - 1, row, row + 1].map(time));
        let mut way = Vec2::ZERO;
        for (k, weight) in [1.0, 2.0, 1.0].into_iter().enumerate() {
            way.x += weight * (around[k][0] - around[k][2]);
            way.y += weight * (around[0][k] - around[2][k]);
        }
        // Where a wave was not followed, there is no number.
        let is_known = around.iter().flatten().all(|time| time.is_finite());
        let Some(way) = way.try_normalize().filter(|_| is_known && near > 0.0) else {
            return [0; 2];
        };
        let [x, z] = (way * near * 127.0).to_array().map(|v| v.round() as i8);
        if (x, z) == (0, 0) {
            return [0; 2];
        }
        let time = ((time(i) + BED_BEFORE) * BED_STEPS).round() as u16;
        [time, u16::from_le_bytes([x as u8, z as u8])]
    }
}
