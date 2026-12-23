//! The waves themselves, and the height of the water.

use std::f64::consts::{PI, TAU};
use std::time::Duration;

use astra_engine::prelude::*;
use astra_engine::world::SECTOR_SIZE;

use crate::Sea;
use crate::sea::GRAVITY;
use crate::shallow::{STEEPEST, Shallow, TROUGH, held};
use crate::surf::Surf;

/// How many different waves there are to choose from.
pub const SLOTS: usize = 256;
/// The most waves that a sea is made of.
pub const ACTIVE: usize = 96;

/// Waves up to this many metres long repeat in every sector, so that one picture of a sector
/// can show them all. Among the longer ones nobody sees that.
pub const SHORT: f32 = 64.0;

/// The waves repeat after this many metres.
const REPEAT: f64 = 65_536.0;
/// They repeat after this many nanoseconds.
const LOOP: u128 = 3_276_800_000_000;
const LONGEST: f64 = 1000.0;
/// By how much a slot is shorter than the one before: 125 to the power of -1/256. With the
/// next two, a constant because servers and clients on different systems have to agree, and
/// their exp and cos differ in the last digit.
const SHORTER: f64 = 0.981_316_147_653_344_6;
/// The golden part of a full turn, which spreads directions evenly.
const TURN: [f64; 2] = [-0.737_368_878_078_319_9, -0.675_490_294_261_523_6];
/// Waves are added in groups, which the processor does at once.
const LANES: usize = 8;

/// A moment in the life of the sea.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moment(
    /// The part of 3276.8 seconds that has passed, as a part of 2³².
    pub u32,
);

impl Moment {
    /// The moment when this time has passed, on a clock that everyone shares.
    pub fn after(time: Duration) -> Self {
        Self((((time.as_nanos() % LOOP) << 32) / LOOP) as u32)
    }

    /// The seconds that have passed since it began again.
    pub fn seconds(self) -> f64 {
        f64::from(self.0) / 4_294_967_296.0 * 3_276.8
    }
}

/// One wave.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wave {
    /// How many times it fits into 65,536 m along x and z. It moves towards there.
    pub times: [i32; 2],
    /// How many times it goes up and down in 3276.8 s.
    pub beats: u32,
    /// Where it starts, as a part of 2³².
    pub start: u32,
    /// Its height above the middle, in metres.
    pub height: f32,
}

impl Wave {
    /// 2π divided by the length in metres, along x and z.
    pub fn number(&self) -> [f32; 2] {
        self.times
            .map(|times| (f64::from(times) * TAU / REPEAT) as f32)
    }
}

impl Wave {
    /// How far the wave has come at a place that water has at rest, as a part of 2³². At 0 it
    /// is highest there. The height of `position` does not matter.
    pub fn turn(&self, position: Position, moment: Moment) -> u32 {
        let x = place(position.sector.x, position.local.x, 0.0);
        let z = place(position.sector.z, position.local.z, 0.0);
        (self.times[0] as u32)
            .wrapping_mul(x)
            .wrapping_add((self.times[1] as u32).wrapping_mul(z))
            .wrapping_sub(self.beats.wrapping_mul(moment.0))
            .wrapping_add(self.start)
    }
}

/// The water at a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    /// Metres above 0.
    pub height: f32,
    /// Which way is up from the water.
    pub normal: Vec3,
}

/// The waves of a [`Sea`].
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Waves {
    list: Vec<Wave>,
    level: f32,
    /// How far water moves to the side, as a part of its way up.
    aside: f32,
    groups: Vec<Group>,
    /// 2π divided by the length of the longest and the shortest wave.
    numbers: [f32; 2],
    /// The heights of all waves together.
    highest: f32,
    surf: Surf,
}

/// Waves side by side, as the sum needs them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Group {
    times: [[u32; LANES]; 2],
    beats: [u32; LANES],
    start: [u32; LANES],
    height: [f32; LANES],
    number: [[f32; LANES]; 2],
    size: [f32; LANES],
    /// How fast they go up and down, in radians per second.
    speed: [f32; LANES],
    /// The direction, multiplied by the way to the side.
    aside: [[f32; LANES]; 2],
}

impl Group {
    /// The sine and the cosine of how far a wave has come.
    #[inline(always)]
    fn sin_cos(&self, i: usize, [x, z]: [u32; 2], moment: Moment) -> (f32, f32) {
        let turn = self.times[0][i]
            .wrapping_mul(x)
            .wrapping_add(self.times[1][i].wrapping_mul(z))
            .wrapping_sub(self.beats[i].wrapping_mul(moment.0))
            .wrapping_add(self.start[i]);
        sin_cos(turn)
    }
}

/// How much more is left of a wave for each metre that the water gets deeper, as a part of what
/// is left of it: `held_more` divided by `held`.
#[inline(always)]
fn held_ratio(number: f32, calm: f32) -> f32 {
    let feel = (number * calm * 0.666_666_7).clamp(1e-6, 1.0);
    4.0 * (1.0 - feel) * number / (feel * (3.0 - 2.0 * feel))
}

/// How far each wave lifts the water at a place: up, and to the side before
/// [`Waves::aside`] is put in.
#[derive(Default)]
struct Lifts {
    up: [[f32; LANES]; ACTIVE / LANES],
    side: [[f32; LANES]; ACTIVE / LANES],
}

/// How water at rest has moved to the side.
#[derive(Clone, Copy)]
struct Moved {
    by: [f32; 2],
    /// How the height changes along x and z because the depth does.
    slope: [f32; 2],
    /// How the place of the water changes with its place at rest: of x along x, of z along z,
    /// of x along z, and of z along x.
    change: [f32; 4],
}

impl Waves {
    /// The waves that the wind of this sea has made.
    pub fn of(sea: &Sea) -> Self {
        let mut list = Vec::new();
        if let Some(spectrum) = sea.spectrum() {
            let slots = slots();
            let mut squares: Vec<f64> = slots
                .iter()
                .map(|slot| {
                    let [x, z] = slot.times.map(|times| f64::from(times) * TAU / REPEAT);
                    let number = x.hypot(z);
                    spectrum.energy(number) * spectrum.share(number, z.atan2(x))
                })
                .collect();
            // The highest ones stay. The next one is taken off from all of them, so that a
            // wave that comes in or drops out has no height at that moment.
            let mut sorted = squares.clone();
            sorted.sort_by(|a, b| b.total_cmp(a));
            let off = sorted[ACTIVE];
            for square in &mut squares {
                *square = (*square - off).max(0.0);
            }
            // Together they have the energy of the real sea between these lengths.
            let step = -SHORTER.ln();
            let wanted: f64 = (0..SLOTS)
                .map(|i| TAU / LONGEST * (step * (i as f64 + 0.5)).exp())
                .map(|number| spectrum.energy(number) * step)
                .sum();
            let sum: f64 = squares.iter().sum();
            if sum > 0.0 {
                list.extend(slots.into_iter().zip(squares).filter_map(|(slot, square)| {
                    let height = (2.0 * wanted * square / sum).sqrt() as f32;
                    (height > 0.0).then_some(Wave { height, ..slot })
                }));
            }
        }
        Self::from_list(list, sea)
    }

    fn from_list(list: Vec<Wave>, sea: &Sea) -> Self {
        // Below 1, the water never folds over itself, and a place has one height.
        let steep: f32 = list
            .iter()
            .map(|wave| {
                let [x, z] = wave.number();
                wave.height * x.hypot(z)
            })
            .sum();
        let aside = sea.sharpness.clamp(0.0, 1.0) * (0.8 / steep.max(0.8));
        let mut numbers = [f32::INFINITY, 0.0];
        let groups = list
            .chunks(LANES)
            .map(|waves| {
                let mut group = Group::default();
                for (i, wave) in waves.iter().enumerate() {
                    let number = wave.number();
                    let size = number[0].hypot(number[1]);
                    numbers = [numbers[0].min(size), numbers[1].max(size)];
                    group.size[i] = size;
                    group.speed[i] = (f64::from(wave.beats) * TAU / 3276.8) as f32;
                    group.beats[i] = wave.beats;
                    group.start[i] = wave.start;
                    group.height[i] = wave.height;
                    for (axis, number) in number.into_iter().enumerate() {
                        group.times[axis][i] = wave.times[axis] as u32;
                        group.number[axis][i] = number;
                        group.aside[axis][i] = aside * number / size;
                    }
                }
                group
            })
            .collect();
        let square: f32 = list.iter().map(|w| w.height * w.height / 2.0).sum();
        Self {
            highest: list.iter().map(|wave| wave.height).sum(),
            surf: Surf::new(sea, 4.0 * square.sqrt()),
            list,
            level: sea.level,
            aside,
            groups,
            numbers,
        }
    }

    /// The waves, from the longest to the shortest.
    pub fn list(&self) -> &[Wave] {
        &self.list
    }

    /// What reaches the shores. It is not part of [`surface`](Self::surface), but of
    /// [`Waters::at`](crate::Waters::at).
    pub fn surf(&self) -> Surf {
        self.surf
    }

    /// The height of the water without waves.
    pub fn level(&self) -> f32 {
        self.level
    }

    /// How far water moves to the side, as a part of its way up.
    pub fn aside(&self) -> f32 {
        self.aside
    }

    /// The mean height of the highest third of the waves, from trough to crest. This is the
    /// number in weather reports.
    pub fn significant_height(&self) -> f32 {
        let square: f32 = self.list.iter().map(|w| w.height * w.height / 2.0).sum();
        4.0 * square.sqrt()
    }

    /// The water above or below a place. The height of `position` does not matter.
    pub fn surface(&self, position: Position, moment: Moment) -> Surface {
        self.find_deep(position, moment).0
    }

    /// The surface of deep water, and where its water is at rest.
    #[inline]
    fn find_deep(&self, position: Position, moment: Moment) -> (Surface, [f32; 2]) {
        // Water moves to the side as well. Newton's method finds what has moved to here.
        let mut back = [0.0_f32; 2];
        let (mut lifts, mut moved) = self.lifts(position, back, moment, |_| 1.0);
        for _ in 0..8 {
            let [x, z, xx, zz, xz] = moved;
            let miss = [back[0] + x, back[1] + z];
            if miss[0].abs().max(miss[1].abs()) < 0.0005 {
                break;
            }
            let [xx, zz] = [1.0 + xx, 1.0 + zz];
            let area = xx * zz - xz * xz;
            back[0] -= (zz * miss[0] - xz * miss[1]) / area;
            back[1] -= (xx * miss[1] - xz * miss[0]) / area;
            (lifts, moved) = self.lifts(position, back, moment, |_| 1.0);
        }
        let [_, _, xx, zz, xz] = moved;
        let [height, slope_x, slope_z] = self.raised(&lifts);
        let along_x = Vec3::new(1.0 + xx, slope_x, xz);
        let along_z = Vec3::new(xz, slope_z, 1.0 + zz);
        let surface = Surface {
            height: self.level + height,
            normal: along_z.cross(along_x).normalize(),
        };
        (surface, back)
    }

    /// How high the water can be over its level at most, in metres. Without surf.
    pub fn highest(&self) -> f32 {
        self.highest
    }

    /// Whether all waves are gone in water with this [`Shallow::reach`].
    pub fn are_too_long(&self, reach: f32) -> bool {
        self.numbers[1] * reach <= 1.0
    }

    /// Whether no wave feels this place or one close by.
    fn is_deep(&self, under: Shallow) -> bool {
        // As far as water moves to the side, the bottom can come up.
        let margin = 2.0 * STEEPEST * self.aside * self.highest;
        self.numbers[0] * (under.calm - margin) >= 1.501 && self.numbers[0] * under.reach >= 2.0
    }

    /// The water above or below a place that is not deep everywhere. The level is that of the
    /// sea; for another water, add the difference.
    ///
    /// `under` says what waves feel at the place that is this many metres from `position`
    /// along x and z. Over deep water this is [`surface`](Self::surface), to the last bit.
    pub fn surface_over(
        &self,
        position: Position,
        moment: Moment,
        under: impl Fn([f32; 2]) -> Shallow,
    ) -> Surface {
        self.find(position, moment, under).0
    }

    /// The same, and how fast the water itself moves there with the waves, in metres per
    /// second.
    pub fn moving_surface(
        &self,
        position: Position,
        moment: Moment,
        under: impl Fn([f32; 2]) -> Shallow,
    ) -> (Surface, Vec3) {
        let (surface, back, under) = self.find(position, moment, under);
        (surface, self.motion(position, back, moment, under))
    }

    /// The surface, where its water is at rest, and what waves feel there.
    pub(crate) fn find(
        &self,
        position: Position,
        moment: Moment,
        under: impl Fn([f32; 2]) -> Shallow,
    ) -> (Surface, [f32; 2], Shallow) {
        let mut back = [0.0_f32; 2];
        let mut here = under(back);
        if self.is_deep(here) {
            let (surface, back) = self.find_deep(position, moment);
            return (surface, back, Shallow::DEEP);
        }
        if here.calm <= 0.0 || self.groups.is_empty() || self.are_too_long(here.reach) {
            let height = self.level;
            let normal = Vec3::Y;
            return (Surface { height, normal }, back, here);
        }
        let (mut lifts, mut moved) = self.lifts_over(position, back, moment, here);
        // Where the search ended, how far the place still is.
        let mut rest = [0.0; 2];
        for _ in 0..8 {
            let miss = [back[0] + moved.by[0], back[1] + moved.by[1]];
            let far = miss[0].abs().max(miss[1].abs());
            if far < 0.0005 {
                break;
            }
            let [xx, zz, xz, zx] = moved.change;
            let area = xx * zz - xz * zx;
            let step = [
                (xz * miss[1] - zz * miss[0]) / area,
                (zx * miss[0] - xx * miss[1]) / area,
            ];
            back = [back[0] + step[0], back[1] + step[1]];
            if far < 0.03 {
                // Over a way this short the water is a plane, and needs no other sum.
                rest = step;
                break;
            }
            here = under(back);
            (lifts, moved) = self.lifts_over(position, back, moment, here);
        }
        let [height, slope_x, slope_z] = self.raised(&lifts);
        let [slope_x, slope_z] = [slope_x + moved.slope[0], slope_z + moved.slope[1]];
        let height = height + slope_x * rest[0] + slope_z * rest[1];
        let [xx, zz, xz, zx] = moved.change;
        let along_x = Vec3::new(xx, slope_x, zx);
        let along_z = Vec3::new(xz, slope_z, zz);
        let surface = Surface {
            height: self.level + height.max(-TROUGH * here.calm.max(0.0)),
            normal: along_z.cross(along_x).normalize(),
        };
        (surface, back, here)
    }

    /// As [`Self::lifts`], with waves that feel the bottom.
    // Twice in one function, its sums do not fit into the registers.
    #[inline(never)]
    fn lifts_over(
        &self,
        position: Position,
        off: [f32; 2],
        moment: Moment,
        under: Shallow,
    ) -> (Lifts, Moved) {
        let kept = |number| held(number, under.calm, under.reach);
        let (lifts, [x, z, xx, zz, xz]) = self.lifts(position, off, moment, kept);
        // The same waves again, by how much more of them there is where the water is deeper.
        let [deeper, more_x, more_z] = self.total(|k, group, i| {
            let more = held_ratio(group.size[i], under.calm);
            let side = -lifts.side[k][i] * more;
            [
                lifts.up[k][i] * more,
                group.aside[0][i] * side,
                group.aside[1][i] * side,
            ]
        });
        let [along_x, along_z] = under.slope;
        let moved = Moved {
            by: [x, z],
            slope: [deeper * along_x, deeper * along_z],
            change: [
                1.0 + xx + more_x * along_x,
                1.0 + zz + more_z * along_z,
                xz + more_x * along_z,
                xz + more_z * along_x,
            ],
        };
        (lifts, moved)
    }

    /// How far each wave lifts the water that is at rest `off` metres from a place. And how far
    /// all of them move it along x and z, and how that changes: of x along x, of z along z, and
    /// across.
    #[inline(always)]
    fn lifts(
        &self,
        position: Position,
        off: [f32; 2],
        moment: Moment,
        kept: impl Fn(f32) -> f32,
    ) -> (Lifts, [f32; 5]) {
        let at = places(position, off);
        let mut lifts = Lifts::default();
        let mut sums = [[0.0_f32; LANES]; 5];
        let both = lifts.up.iter_mut().zip(&mut lifts.side);
        for ((ups, sides), group) in both.zip(&self.groups) {
            for i in 0..LANES {
                let (sin, cos) = group.sin_cos(i, at, moment);
                let height = group.height[i] * kept(group.size[i]);
                let (up, side) = (height * cos, height * sin);
                let [number_x, number_z] = [group.number[0][i], group.number[1][i]];
                let [aside_x, aside_z] = [group.aside[0][i], group.aside[1][i]];
                ups[i] = up;
                sides[i] = side;
                sums[0][i] -= aside_x * side;
                sums[1][i] -= aside_z * side;
                sums[2][i] -= aside_x * number_x * up;
                sums[3][i] -= aside_z * number_z * up;
                sums[4][i] -= aside_x * number_z * up;
            }
        }
        (lifts, sums.map(|lanes| lanes.iter().sum()))
    }

    /// How high the water is, and how that changes along x and z.
    #[inline(always)]
    fn raised(&self, lifts: &Lifts) -> [f32; 3] {
        self.total(|k, group, i| {
            let side = -lifts.side[k][i];
            [
                lifts.up[k][i],
                group.number[0][i] * side,
                group.number[1][i] * side,
            ]
        })
    }

    /// Adds up what `wave` gives for each wave, by the number of its group and its place there.
    #[expect(clippy::needless_range_loop)]
    #[inline(always)]
    fn total<const N: usize>(&self, wave: impl Fn(usize, &Group, usize) -> [f32; N]) -> [f32; N] {
        let mut sums = [[0.0_f32; LANES]; N];
        for (k, group) in self.groups.iter().enumerate().take(ACTIVE / LANES) {
            for i in 0..LANES {
                let parts = wave(k, group, i);
                for n in 0..N {
                    sums[n][i] += parts[n];
                }
            }
        }
        sums.map(|lanes| lanes.iter().sum())
    }

    /// How fast the water moves that is at rest `off` metres from a place.
    pub(crate) fn motion(
        &self,
        position: Position,
        off: [f32; 2],
        moment: Moment,
        under: Shallow,
    ) -> Vec3 {
        if under.calm <= 0.0 || self.are_too_long(under.reach) {
            return Vec3::ZERO;
        }
        let at = places(position, off);
        let motion = self.total(|_, group, i| {
            let (sin, cos) = group.sin_cos(i, at, moment);
            let part = held(group.size[i], under.calm, under.reach);
            let fast = group.height[i] * group.speed[i] * part;
            let [aside_x, aside_z] = [group.aside[0][i], group.aside[1][i]];
            [aside_x * fast * cos, fast * sin, aside_z * fast * cos]
        });
        Vec3::from(motion)
    }
}

/// A place along one axis, as a part of 65,536 m in 2³² steps of 0.015 mm. It wraps around.
fn place(sector: i32, local: f32, off: f32) -> u32 {
    let steps = |metres: f32| (f64::from(metres) * 65_536.0).round() as i64 as u32;
    ((sector as u32) << 26)
        .wrapping_add(steps(local))
        .wrapping_add(steps(off))
}

/// The place that is `off` metres along x and z from another.
fn places(position: Position, off: [f32; 2]) -> [u32; 2] {
    [
        place(position.sector.x, position.local.x, off[0]),
        place(position.sector.z, position.local.z, off[1]),
    ]
}

/// Sine and cosine of a part of a full turn, where 2³² is the whole.
///
/// Only sums and products, so that shaders and every kind of processor can do the same.
// Without `always` it can stay a call, and the sums over waves take three times as long.
#[inline(always)]
pub(crate) fn sin_cos(turn: u32) -> (f32, f32) {
    let quarter = turn.wrapping_add(1 << 29) >> 30;
    let rest = turn.wrapping_sub(quarter << 30) as i32;
    let x = rest as f32 * (PI / 2_147_483_648.0) as f32;
    let y = x * x;
    let sin = x * (1.0 + y * (-0.166_666_55 + y * (0.008_332_161 - y * 0.000_195_152_96)));
    let cos =
        1.0 + y * (-0.5 + y * (0.041_666_646 + y * (-0.001_388_731_6 + y * 0.000_024_433_157)));
    // Every second quarter they change places, and half of the time each is negative. Done with
    // bits and not with branches, so that several are worked out at once.
    let (sin, cos) = (sin.to_bits(), cos.to_bits());
    let swap = (sin ^ cos) & (quarter & 1).wrapping_neg();
    let sin = f32::from_bits(sin ^ swap ^ ((quarter & 2) << 30));
    let cos = f32::from_bits(cos ^ swap ^ ((quarter.wrapping_add(1) & 2) << 30));
    (sin, cos)
}

/// The slots, from the longest to the shortest, without heights.
fn slots() -> Vec<Wave> {
    let mut length = LONGEST * SHORTER.sqrt();
    let mut towards = [1.0_f64, 0.0];
    (0..SLOTS as u32)
        .map(|i| {
            let grid = if length > f64::from(SHORT) {
                1.0
            } else {
                REPEAT / f64::from(SECTOR_SIZE)
            };
            let times = towards.map(|part| (part * REPEAT / length / grid).round() * grid);
            let exact = REPEAT / (times[0] * times[0] + times[1] * times[1]).sqrt();
            let beats = (GRAVITY / (TAU * exact)).sqrt() * (LOOP as f64 / 1e9);
            let slot = Wave {
                times: times.map(|times| times as i32),
                beats: beats.round() as u32,
                start: scatter(i),
                height: 0.0,
            };
            length *= SHORTER;
            towards = [
                towards[0] * TURN[0] - towards[1] * TURN[1],
                towards[0] * TURN[1] + towards[1] * TURN[0],
            ];
            slot
        })
        .collect()
}

/// A number that looks random, from one that counts.
fn scatter(i: u32) -> u32 {
    let mut x = i.wrapping_add(1).wrapping_mul(0x9E37_79B9);
    x = (x ^ (x >> 16)).wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35);
    x ^ (x >> 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the waves add up to at a point of the water at rest.
    struct Sum {
        height: f32,
        moved: [f32; 2],
        slope: [f32; 2],
        change: [f32; 4],
    }

    impl Waves {
        fn sum_over(&self, place: Position, off: [f32; 2], now: Moment, under: Shallow) -> Sum {
            let (lifts, moved) = self.lifts_over(place, off, now, under);
            let [height, slope_x, slope_z] = self.raised(&lifts);
            Sum {
                height,
                moved: moved.by,
                slope: [slope_x + moved.slope[0], slope_z + moved.slope[1]],
                change: moved.change,
            }
        }
    }

    fn blowing(speed: f32) -> Sea {
        Sea {
            wind: [speed * 0.8, speed * 0.6],
            ..Sea::default()
        }
    }

    fn at(x: f32, z: f32) -> Position {
        Position::new(Sector::ORIGIN, Vec3::new(x, 0.0, z))
    }

    fn moment(seconds: f64) -> Moment {
        Moment::after(Duration::from_secs_f64(seconds))
    }

    #[test]
    fn sine_and_cosine_are_right() {
        for i in 0..100_000_u32 {
            let turn = i.wrapping_mul(42_949).wrapping_add(i);
            let (sin, cos) = sin_cos(turn);
            let angle = f64::from(turn) / 4_294_967_296.0 * TAU;
            assert!((f64::from(sin) - angle.sin()).abs() < 1e-6, "{angle}");
            assert!((f64::from(cos) - angle.cos()).abs() < 1e-6, "{angle}");
        }
    }

    /// Servers and clients must have the same slots, whatever they run on. If this changes on
    /// purpose, old clients see another sea than new servers.
    #[test]
    fn slots_are_the_same_everywhere() {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for slot in slots() {
            for part in [
                slot.times[0] as u32,
                slot.times[1] as u32,
                slot.beats,
                slot.start,
            ] {
                hash = (hash ^ u64::from(part)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        assert_eq!(hash, 353_312_319_116_068_378);
    }

    #[test]
    fn waves_have_the_height_of_real_ones() {
        // JONSWAP over 200 km, worked out apart from this code: 3.15 m at 10 m/s.
        let height = Waves::of(&blowing(10.0)).significant_height();
        assert!((3.0..3.2).contains(&height), "{height}");
        // The water really gets that high: four times the spread of many samples.
        let waves = Waves::of(&blowing(10.0));
        let heights: Vec<f32> = (0..20_000)
            .map(|i| at((i % 141) as f32 * 97.3, (i / 141) as f32 * 89.7))
            .map(|place| waves.surface(place, moment(100.0)).height)
            .collect();
        let mean = heights.iter().sum::<f32>() / heights.len() as f32;
        let square = heights.iter().map(|h| (h - mean).powi(2)).sum::<f32>();
        let measured = 4.0 * (square / heights.len() as f32).sqrt();
        assert!((measured - height).abs() < 0.25, "{measured} and {height}");
    }

    #[test]
    fn without_wind_the_water_is_flat() {
        for wind in [[0.0, 0.0], [0.3, 0.0], [f32::NAN, 1.0]] {
            let sea = Sea {
                wind,
                level: 12.5,
                ..Sea::default()
            };
            let water = Waves::of(&sea).surface(at(5.0, 7.0), moment(9.0));
            assert_eq!((water.height, water.normal), (12.5, Vec3::Y));
        }
    }

    #[test]
    fn a_storm_grows_without_a_jump() {
        let places: Vec<_> = (0..40)
            .map(|i| at(i as f32 * 37.0, i as f32 * -53.0))
            .collect();
        let heights = |speed: f32| -> Vec<f32> {
            let waves = Waves::of(&blowing(speed));
            assert!(waves.list().len() <= ACTIVE);
            places
                .iter()
                .map(|p| waves.surface(*p, moment(50.0)).height)
                .collect()
        };
        let mut before = heights(1.0);
        let mut worst = 0.0_f32;
        for step in 1..=2_900 {
            let now = heights(1.0 + step as f32 * 0.01);
            for (a, b) in before.iter().zip(&now) {
                worst = worst.max((a - b).abs());
            }
            before = now;
        }
        // 0.01 m/s more wind. The whole way is about 18 m of wave height.
        assert!(worst < 0.05, "{worst} m");
    }

    /// The found point of the water really moves to the place that was asked for.
    #[test]
    fn heights_are_those_of_the_moved_water() {
        for speed in [3.0, 10.0, 22.0, 40.0] {
            let waves = Waves::of(&blowing(speed));
            for i in 0..500 {
                let (x, z) = (i as f32 * 1.7 - 400.0, i as f32 * -0.9 + 200.0);
                let sum = waves.sum_over(at(x, z), [0.0; 2], moment(77.0), Shallow::DEEP);
                let there = at(x + sum.moved[0], z + sum.moved[1]);
                let found = waves.surface(there, moment(77.0)).height;
                assert!((found - sum.height).abs() < 0.001, "{found} {}", sum.height);
            }
        }
    }

    #[test]
    fn the_normal_fits_the_heights() {
        let waves = Waves::of(&blowing(15.0));
        for i in 0..200 {
            let (x, z) = (i as f32 * 2.3, i as f32 * 1.1);
            let height = |x, z| waves.surface(at(x, z), moment(5.0)).height;
            let slope = |a: f32, b: f32| (a - b) / 0.5;
            let along_x = slope(height(x + 0.25, z), height(x - 0.25, z));
            let along_z = slope(height(x, z + 0.25), height(x, z - 0.25));
            let measured = Vec3::new(-along_x, 1.0, -along_z).normalize();
            let normal = waves.surface(at(x, z), moment(5.0)).normal;
            assert!((measured - normal).length() < 0.01, "{measured} {normal}");
        }
    }

    #[test]
    fn the_sea_is_as_exact_far_away_and_after_years() {
        let waves = Waves::of(&blowing(12.0));
        let near = waves.surface(at(100.25, -31.5), moment(10.0));
        // 64 sectors are one repeat, and 3276.8 s are one loop.
        let sector = Sector::new(64 * 15_000_000, -64 * 15_000_000);
        let far = Position::new(sector, Vec3::new(100.25, 0.0, -31.5));
        let later = Duration::from_millis(10_000 + 3_276_800 * 100_000);
        assert_eq!(near, waves.surface(far, Moment::after(later)));
    }

    #[test]
    fn there_is_no_seam_between_sectors() {
        let waves = Waves::of(&blowing(12.0));
        let height = |sector, x| {
            let place = Position {
                sector,
                local: Vec3::new(x, 0.0, 3.0),
            };
            waves.surface(place, moment(1.0)).height
        };
        let left = height(Sector::ORIGIN, 512.0);
        assert_eq!(left, height(Sector::new(1, 0), -512.0));
    }

    #[test]
    fn waves_run_with_the_wind() {
        let waves = Waves::of(&blowing(10.0));
        let with: f32 = waves
            .list()
            .iter()
            .filter(|wave| wave.times[0] as f32 * 0.8 + wave.times[1] as f32 * 0.6 > 0.0)
            .map(|wave| wave.height.powi(2))
            .sum();
        let all: f32 = waves.list().iter().map(|wave| wave.height.powi(2)).sum();
        assert!(with / all > 0.95, "{}", with / all);
        // A single wave moves towards its direction: its crest is further along later.
        let wave = Wave {
            times: [656, 0],
            beats: 410,
            start: 0,
            height: 1.0,
        };
        let one = Waves::from_list(
            vec![wave],
            &Sea {
                sharpness: 0.0,
                ..blowing(5.0)
            },
        );
        let speed = 65_536.0 / 656.0 / (3276.8 / 410.0);
        let water = one.surface(at(speed, 0.0), moment(1.0));
        assert!((water.height - 1.0).abs() < 0.001, "{}", water.height);
    }

    /// A bottom that rises towards x as steeply as it may, and across.
    fn beach([x, _]: [f32; 2]) -> Shallow {
        let calm = (20.0 - x * STEEPEST).max(0.0);
        Shallow {
            calm,
            slope: [if calm > 0.0 { -STEEPEST } else { 0.0 }, 0.0],
            ..Shallow::DEEP
        }
    }

    #[test]
    fn deep_water_is_the_same_to_the_last_bit() {
        for speed in [3.0, 10.0, 22.0] {
            let waves = Waves::of(&blowing(speed));
            for i in 0..300 {
                let place = at(i as f32 * 3.1 - 400.0, i as f32 * 1.3);
                let deep = waves.surface(place, moment(8.0));
                assert_eq!(
                    waves.surface_over(place, moment(8.0), |_| Shallow::DEEP),
                    deep
                );
                // Also without the shortcut for deep water.
                let (lifts, [x, z, ..]) = waves.lifts(place, [0.5, 0.2], moment(8.0), |_| 1.0);
                let [height, slope_x, slope_z] = waves.raised(&lifts);
                let over = waves.sum_over(place, [0.5, 0.2], moment(8.0), Shallow::DEEP);
                assert_eq!((height, [x, z]), (over.height, over.moved));
                assert_eq!([slope_x, slope_z], over.slope);
            }
        }
    }

    /// Water at rest that is further along must stay further along when waves move it.
    #[test]
    fn waves_never_fold_on_their_way_to_the_shore() {
        for speed in [5.0, 10.0, 22.0, 40.0, 60.0] {
            let waves = Waves::of(&blowing(speed));
            // The sum of all that waves can do, whatever their phases are.
            for calm in (0..4_000).map(|i| i as f32 * 0.05) {
                for reach in [Shallow::DEEP.reach, 20.0] {
                    let most: f32 = waves
                        .list()
                        .iter()
                        .map(|wave| {
                            let [x, z] = wave.number();
                            let number = x.hypot(z);
                            // Between its points, a bed can be this much steeper along both axes.
                            let slope = STEEPEST * std::f32::consts::SQRT_2;
                            let part = number * held(number, calm, reach)
                                + slope * crate::held_more(number, calm, reach);
                            waves.aside() * wave.height * part
                        })
                        .sum();
                    assert!(most < 0.99, "{most} at {speed} m/s and {calm} m");
                }
            }
            for i in 0..2_000 {
                let off = [i as f32 * 0.03, i as f32 * 0.7];
                let sum = waves.sum_over(at(0.0, 0.0), off, moment(3.0), beach(off));
                let [xx, zz, xz, zx] = sum.change;
                assert!(xx > 0.0 && zz > 0.0 && xx * zz - xz * zx > 0.0);
            }
        }
    }

    #[test]
    fn waves_end_calmly_at_the_shore() {
        for speed in [5.0, 10.0, 22.0, 40.0] {
            let waves = Waves::of(&blowing(speed));
            let mut spread = Vec::new();
            for x in [0.0, 20.0, 40.0, 50.0, 55.0, 57.0, 57.1, 58.0, 70.0] {
                let mut most = 0.0_f32;
                for i in 0..400 {
                    let place = at(x, i as f32 * 9.0);
                    let under = |off: [f32; 2]| beach([x + off[0], off[1]]);
                    let (water, back, here) = waves.find(place, moment(6.0), under);
                    // Never below the bottom, at the place where this water is at rest.
                    assert!(water.height >= -here.calm, "{} {here:?}", water.height);
                    assert!(here.calm > 0.0 || back == [0.0; 2]);
                    most = most.max(water.height.abs());
                }
                spread.push(most);
            }
            assert!(spread[..6].is_sorted_by(|a, b| a > b), "{spread:?}");
            assert_eq!(spread[7..], [0.0, 0.0]);
        }
    }

    /// As for deep water: the point that is found really moves to the place.
    #[test]
    fn heights_in_shallow_water_are_those_of_the_moved_water() {
        for speed in [5.0, 10.0, 22.0, 40.0] {
            let waves = Waves::of(&blowing(speed));
            for i in 0..800 {
                let off = [i as f32 * 0.07, i as f32 * -0.9];
                let sum = waves.sum_over(at(0.0, 0.0), off, moment(77.0), beach(off));
                let there = [off[0] + sum.moved[0], off[1] + sum.moved[1]];
                let under = |b: [f32; 2]| beach([there[0] + b[0], there[1] + b[1]]);
                let found = waves.surface_over(at(there[0], there[1]), moment(77.0), under);
                assert!(
                    (found.height - sum.height).abs() < 0.002,
                    "{off:?} {found:?}"
                );
            }
        }
    }

    #[test]
    fn the_normal_fits_the_heights_in_shallow_water() {
        let waves = Waves::of(&blowing(15.0));
        for i in 0..200 {
            let (x, z) = (i as f32 * 0.27, i as f32 * 1.1);
            let water = |x: f32, z: f32| {
                let under = |off: [f32; 2]| beach([x + off[0], z + off[1]]);
                waves.surface_over(at(x, z), moment(5.0), under)
            };
            let slope = |a: Surface, b: Surface| (a.height - b.height) / 0.2;
            let along_x = slope(water(x + 0.1, z), water(x - 0.1, z));
            let along_z = slope(water(x, z + 0.1), water(x, z - 0.1));
            let measured = Vec3::new(-along_x, 1.0, -along_z).normalize();
            let normal = water(x, z).normal;
            assert!(
                (measured - normal).length() < 0.03,
                "{x}: {measured} {normal}"
            );
        }
    }

    #[test]
    fn water_moves_as_fast_as_its_places_change() {
        let waves = Waves::of(&blowing(12.0));
        for i in 0..50 {
            let off = [i as f32 * 1.1, i as f32 * 5.0];
            let speed = waves.motion(at(0.0, 0.0), off, moment(4.0), beach(off));
            let place = |seconds| {
                let sum = waves.sum_over(at(0.0, 0.0), off, moment(seconds), beach(off));
                Vec3::new(sum.moved[0], sum.height, sum.moved[1])
            };
            let measured = (place(4.01) - place(3.99)) / 0.02;
            assert!((measured - speed).length() < 0.02, "{measured} {speed}");
        }
    }
}
