//! Water that flows.

use std::sync::Arc;

use astra_engine::prelude::*;

use crate::refused::{Refused, check_place, snap, within};
use crate::shallow::{STEEPEST, Shallow, longest_wave};

/// The most points that a river can be given with. Longer ones are several rivers.
pub const RIVER_POINTS: usize = 2_048;

/// A point in the middle of a river.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverPoint {
    /// The surface of the water, in metres from the middle of the river's sector, and above 0.
    pub place: Vec3,
    /// From bank to bank, in metres.
    pub width: f32,
    /// How deep it is in the middle, in metres.
    pub depth: f32,
    /// How fast the water flows in the middle where it is level, in metres per second. It gets
    /// faster by itself where the river is steep.
    pub speed: f32,
}

/// A river. Spawn it as an entity, or give it to [`Bodies`](crate::Bodies). It does not
/// change; to change it, make another. Copies share their points.
#[derive(Component, Clone, Debug)]
pub struct River(Arc<Inner>);

impl PartialEq for River {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || *self.0 == *other.0
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Inner {
    sector: Sector,
    line: Vec<Sample>,
    /// How long the longest waves are, divided by 2π.
    reach: f32,
    widest: f32,
    /// Where it leaves another water, and where it meets one.
    joints: [Option<Joint>; 2],
}

/// Where a river and another water meet. All in metres along the river.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Joint {
    /// The shore of the other water.
    shore: f32,
    /// From here on, the river has the level of the other water and no waves.
    flat: f32,
    /// How far its current reaches into the other water.
    fades: f32,
}

/// The river at a point of its curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sample {
    pub at: [f32; 2],
    pub level: f32,
    /// Half of the width.
    pub half: f32,
    pub depth: f32,
    pub speed: f32,
    /// Metres along the river.
    pub along: f32,
    /// The direction in which it flows, 1 long.
    pub ahead: [f32; 2],
    /// How many metres it goes down per metre.
    pub steep: f32,
    /// How much of its waves is left near another water.
    waves: f32,
}

/// Where a place is in a river.
#[derive(Clone, Copy, Debug)]
pub(crate) struct InRiver {
    pub level: f32,
    /// Metres to the bank. Negative outside.
    pub away: f32,
    /// The depth there.
    pub depth: f32,
    /// What its waves feel there.
    pub shallow: Shallow,
    pub flow: Vec3,
    /// How white it is, from 0 to 1.
    pub white: f32,
    /// How the level changes along x and z.
    pub slope: [f32; 2],
    /// Whether another water rules here if there is one.
    pub is_joined: bool,
    /// How much of the river is left in another water, from 0 to 1.
    pub share: f32,
    /// Metres along the river.
    pub along: f32,
}

fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let part = ((at - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

fn mix(a: f32, b: f32, part: f32) -> f32 {
    a + (b - a) * part
}

/// How much faster water is that goes down this many metres per metre.
fn faster(steep: f32) -> f32 {
    (1.0 + 50.0 * steep).sqrt().min(3.0)
}

/// How white it is: from slopes of 1.5% on, and all of it at 10%.
fn white(steep: f32) -> f32 {
    smooth(0.015, 0.1, steep)
}

/// The way from one point to the next along x and z.
fn step(a: Vec3, b: Vec3) -> Vec2 {
    Vec2::new(b.x - a.x, b.z - a.z)
}

/// Slopes at points for a curve that never goes back where its points do not (F. Fritsch and
/// R. Carlson, 1980). `ways` are the lengths between the points.
fn slopes(values: &[f32], ways: &[f32]) -> Vec<f32> {
    let steps: Vec<f32> = (0..ways.len())
        .map(|i| (values[i + 1] - values[i]) / ways[i])
        .collect();
    (0..values.len())
        .map(|i| {
            if i == 0 {
                return steps[0];
            }
            let Some(after) = steps.get(i) else {
                return steps[i - 1];
            };
            let before = steps[i - 1];
            if before * after <= 0.0 {
                0.0
            } else {
                2.0 * before * after / (before + after)
            }
        })
        .collect()
}

/// A curve between two points with these slopes.
fn hermite(a: f32, b: f32, slope_a: f32, slope_b: f32, way: f32, part: f32) -> f32 {
    let (square, cube) = (part * part, part * part * part);
    a * (2.0 * cube - 3.0 * square + 1.0)
        + b * (3.0 * square - 2.0 * cube)
        + way * (slope_a * (cube - 2.0 * square + part) + slope_b * (cube - square))
}

impl River {
    /// A river through these points, from its source to its mouth. Between them it is a smooth
    /// curve.
    ///
    /// # Errors
    ///
    /// If a number is not one or cannot be, if the river goes up, or if it turns more tightly
    /// than it is wide.
    pub fn new(sector: Sector, points: &[RiverPoint]) -> Result<Self, Refused> {
        if points.len() < 2 {
            return Err(Refused::TooFew);
        }
        if points.len() > RIVER_POINTS {
            return Err(Refused::TooMany(RIVER_POINTS));
        }
        for (i, point) in points.iter().enumerate() {
            check_place(i, [point.place.x, point.place.z])?;
            within("level", point.place.y, -20_000.0..=20_000.0)?;
            within("width", point.width, 0.5..=4_000.0)?;
            within("depth", point.depth, 0.05..=500.0)?;
            within("speed", point.speed, 0.0..=20.0)?;
        }
        let mut ways = Vec::with_capacity(points.len() - 1);
        for (i, pair) in points.windows(2).enumerate() {
            let way = step(pair[0].place, pair[1].place).length();
            if way < 1.0 {
                return Err(Refused::TooClose(i));
            }
            if pair[1].place.y > pair[0].place.y {
                return Err(Refused::Uphill(i));
            }
            ways.push(way);
        }
        let line = curve(points, &ways);
        let widest = line
            .iter()
            .fold(0.0_f32, |most, (s, _)| most.max(s.half * 2.0));
        let mut inner = Inner {
            sector,
            line: line.iter().map(|(sample, _)| *sample).collect(),
            // Wind that blows along the river has a longer way than across it.
            reach: longest_wave(widest * 4.0) / std::f32::consts::TAU,
            widest,
            joints: [None; 2],
        };
        inner.finish();
        // On the inner side of a turn, the bank must still go forward.
        for (i, pair) in inner.line.windows(2).enumerate() {
            let ahead = Vec2::from(pair[1].at) - Vec2::from(pair[0].at);
            for side in [-1.0, 1.0] {
                let bank = |s: &Sample| Vec2::from(s.at) + Vec2::from(s.across()) * s.half * side;
                if (bank(&pair[1]) - bank(&pair[0])).dot(ahead) <= 0.0 {
                    return Err(Refused::TooTight(line[i].1));
                }
            }
        }
        Ok(Self(Arc::new(inner)))
    }

    /// The same river with waves of up to this many metres, instead of those that its width
    /// has room for.
    ///
    /// # Errors
    ///
    /// If it is not a number or negative.
    pub fn with_longest(&self, longest: f32) -> Result<Self, Refused> {
        let longest = within("longest", longest, 0.0..=1_000_000.0)?;
        let mut inner = (*self.0).clone();
        inner.reach = longest / std::f32::consts::TAU;
        Ok(Self(Arc::new(inner)))
    }

    /// The same river, flowing into another water with this level. `is_in` says whether a
    /// place is in that water; the river must have points there. Before the shore the river
    /// comes down to exactly that level and its waves end, so that there is no step. Beyond
    /// it, the current fades.
    ///
    /// # Errors
    ///
    /// If the river does not reach the water.
    ///
    /// ```
    /// # use ae_gem_water::{Bed, River, RiverPoint, Refused};
    /// # use astra_engine::prelude::*;
    /// # let bed = Bed::default();
    /// # let points = [0.0, 80.0].map(|x| RiverPoint {
    /// #     place: Vec3::new(x, 2.0 - x * 0.03, 0.0), width: 9.0, depth: 1.0, speed: 1.0 });
    /// # let river = River::new(Sector::ORIGIN, &points)?;
    /// // Into the sea:
    /// let river = river.into_water(0.0, |place| bed.depth(place, 0.0) > 0.0)?;
    /// // Into a lake: river.into_water(lake.level(), |place| lake.distance(place) > 0.0)?;
    /// # Ok::<(), Refused>(())
    /// ```
    pub fn into_water(
        &self,
        level: f32,
        is_in: impl Fn(Position) -> bool,
    ) -> Result<Self, Refused> {
        self.joined(1, level, is_in)
    }

    /// The same river, coming out of another water, as the first points must be in it.
    /// Everything else is as for [`into_water`](Self::into_water).
    ///
    /// # Errors
    ///
    /// If the river does not begin in the water, or never leaves it.
    pub fn out_of_water(
        &self,
        level: f32,
        is_in: impl Fn(Position) -> bool,
    ) -> Result<Self, Refused> {
        self.joined(0, level, is_in)
    }

    fn joined(
        &self,
        end: usize,
        level: f32,
        is_in: impl Fn(Position) -> bool,
    ) -> Result<Self, Refused> {
        let level = within("level", level, -20_000.0..=20_000.0)?;
        let mut inner = (*self.0).clone();
        let line = &mut inner.line;
        let is_in = |at: Vec2| is_in(Position::new(inner.sector, Vec3::new(at.x, 0.0, at.y)));
        let is_mouth = end == 1;
        let last = line.len() - 1;
        // The first place that is in the water, or the first one that is not any more.
        let first = (0..=last).find(|i| is_in(line[*i].at.into()) == is_mouth);
        let first = first.ok_or(Refused::NeverMeets)?;
        if first == 0 && !is_mouth {
            return Err(Refused::NeverMeets);
        }
        let mut shore = line[first].along;
        if first > 0 {
            let [a, b] = [line[first - 1], line[first]];
            let [mut low, mut high] = [0.0_f32, 1.0];
            for _ in 0..16 {
                let part = (low + high) / 2.0;
                let at = Vec2::from(a.at).lerp(b.at.into(), part);
                if is_in(at) == is_mouth {
                    high = part
                } else {
                    low = part
                }
            }
            shore = mix(a.along, b.along, high);
        }
        let width = line[first].half * 2.0;
        let length = line[last].along;
        // What the river has of its own is between the two: how far from the shore it is flat,
        // and where it is all its own again.
        let own = if is_mouth { shore } else { length - shore };
        let flat = width.min(own / 2.0);
        let ramp = (2.0 * width).clamp(10.0, 200.0).min(own - flat).max(1e-3);
        let room = if is_mouth { length - shore } else { shore };
        let joint = Joint {
            shore,
            flat: if is_mouth { shore - flat } else { shore + flat },
            fades: (3.0 * width).clamp(20.0, 300.0).min(room).max(1e-3),
        };
        for sample in line.iter_mut() {
            let from_flat = if is_mouth {
                joint.flat - sample.along
            } else {
                sample.along - joint.flat
            };
            let own = smooth(0.0, ramp, from_flat);
            // Above a lake that it flows into, or below one that it comes from.
            let off = sample.level - level;
            let off = if is_mouth { off.max(0.0) } else { off.min(0.0) };
            sample.level = level + off * own;
            sample.waves *= own;
        }
        inner.joints[end] = Some(joint);
        inner.finish();
        Ok(Self(Arc::new(inner)))
    }

    /// The sector whose middle its points are given from.
    pub fn sector(&self) -> Sector {
        self.0.sector
    }

    /// How long it is, in metres.
    pub fn length(&self) -> f32 {
        self.0.line.last().map_or(0.0, |sample| sample.along)
    }

    /// Its greatest width, in metres.
    pub fn widest(&self) -> f32 {
        self.0.widest
    }

    /// The length of its longest waves, in metres.
    pub fn longest(&self) -> f32 {
        self.0.reach * std::f32::consts::TAU
    }

    /// The points of its curve: x and z from the middle of its sector, and the height of the
    /// water between them.
    pub fn line(&self) -> impl Iterator<Item = Vec3> {
        let line = self.0.line.iter();
        line.map(|sample| Vec3::new(sample.at[0], sample.level, sample.at[1]))
    }

    pub(crate) fn samples(&self) -> &[Sample] {
        &self.0.line
    }

    /// From where to where along the river it can be seen, in metres. Beyond, it has faded
    /// into another water.
    pub(crate) fn seen(&self) -> [f32; 2] {
        let [source, mouth] = self.0.joints;
        [
            source.map_or(0.0, |joint| joint.shore - joint.fades),
            mouth.map_or(self.length(), |joint| joint.shore + joint.fades),
        ]
    }

    /// Where a point is, by the nearest one of these parts of the curve. They come with their
    /// ends, from the same middle as the point. None if it is not in the river.
    #[inline]
    pub(crate) fn find(
        &self,
        point: [f32; 2],
        parts: impl IntoIterator<Item = (usize, [f32; 2], [f32; 2])>,
    ) -> Option<InRiver> {
        let mut best = (f32::INFINITY, 0, 0.0, [0.0; 2]);
        for (i, a, b) in parts {
            let along = [b[0] - a[0], b[1] - a[1]];
            let to = [point[0] - a[0], point[1] - a[1]];
            let square = along[0] * along[0] + along[1] * along[1];
            let part = (to[0] * along[0] + to[1] * along[1]) / square;
            let held = part.clamp(0.0, 1.0);
            let off = [to[0] - along[0] * held, to[1] - along[1] * held];
            let distance = off[0] * off[0] + off[1] * off[1];
            if distance < best.0 {
                best = (distance, i, part, off);
            }
        }
        let (square, i, part, off) = best;
        let line = &self.0.line;
        // Before the first point and after the last one there is no river.
        let is_beyond = (i == 0 && part < 0.0) || (i + 2 == line.len() && part > 1.0);
        if square == f32::INFINITY || is_beyond {
            return None;
        }
        let part = part.clamp(0.0, 1.0);
        let (a, b) = (&line[i], &line[i + 1]);
        let half = mix(a.half, b.half, part);
        let distance = square.sqrt();
        if distance >= half {
            return None;
        }
        let ahead = [0, 1].map(|axis| mix(a.ahead[axis], b.ahead[axis], part));
        let across = [-ahead[1], ahead[0]];
        let is_left = off[0] * across[0] + off[1] * across[1] >= 0.0;
        let side = if is_left { distance } else { -distance };
        Some(self.at(i, part, side / half))
    }

    /// The river between two samples, and `side` of the way from the middle to a bank.
    pub(crate) fn at(&self, i: usize, part: f32, side: f32) -> InRiver {
        let line = &self.0.line;
        let (a, b) = (&line[i], &line[(i + 1).min(line.len() - 1)]);
        let half = mix(a.half, b.half, part);
        let along = mix(a.along, b.along, part);
        let steep = mix(a.steep, b.steep, part);
        let ahead = [0, 1].map(|axis| mix(a.ahead[axis], b.ahead[axis], part));
        let long = ahead[0].hypot(ahead[1]).max(1e-6);
        let ahead = ahead.map(|v| v / long);
        // Deepest and fastest in the middle.
        let round = (1.0 - side * side).max(0.0);
        let deep = mix(a.depth, b.depth, part);
        let depth = deep * round;
        let away = half * (1.0 - side.abs());
        let waves = mix(a.waves, b.waves, part);
        let gentle = away * STEEPEST;
        let grows = if gentle < depth {
            -STEEPEST * side.signum()
        } else {
            -2.0 * deep * side / half
        };
        let speed = mix(a.speed, b.speed, part) * faster(steep) * round;
        let [source, mouth] = self.0.joints;
        let left = |joint: Option<Joint>, inside: fn(f32, f32) -> f32| {
            joint.map_or(1.0, |j| 1.0 - smooth(0.0, j.fades, inside(along, j.shore)))
        };
        let left =
            left(source, |along, shore| shore - along) * left(mouth, |along, shore| along - shore);
        InRiver {
            level: mix(a.level, b.level, part),
            away,
            depth,
            shallow: Shallow {
                calm: gentle.min(depth).max(0.0) * waves,
                slope: [-ahead[1] * grows * waves, ahead[0] * grows * waves],
                reach: self.0.reach,
            },
            flow: Vec3::new(ahead[0], -steep, ahead[1]) * speed,
            white: white(steep) * round.sqrt(),
            slope: ahead.map(|v| -v * steep),
            is_joined: source.is_some_and(|j| along <= j.flat)
                || mouth.is_some_and(|j| along >= j.flat),
            share: left * (1.0 - side * side * side * side).max(0.0),
            along,
        }
    }
}

impl Sample {
    /// The way to the bank on the side of z when the river goes along x, 1 long.
    pub fn across(&self) -> [f32; 2] {
        [-self.ahead[1], self.ahead[0]]
    }
}

impl Inner {
    /// Works out how steep the river is everywhere.
    fn finish(&mut self) {
        let last = self.line.len() - 1;
        for i in 0..=last {
            let (a, b) = (self.line[i.saturating_sub(1)], self.line[(i + 1).min(last)]);
            self.line[i].steep = ((a.level - b.level) / (b.along - a.along)).max(0.0);
        }
    }
}

/// The points of the curve, each with the number of the given point before it.
fn curve(points: &[RiverPoint], ways: &[f32]) -> Vec<(Sample, usize)> {
    let of = |get: fn(&RiverPoint) -> f32| {
        let values: Vec<f32> = points.iter().map(get).collect();
        let slopes = slopes(&values, ways);
        (values, slopes)
    };
    let values = [
        of(|p| p.place.y),
        of(|p| p.width / 2.0),
        of(|p| p.depth),
        of(|p| p.speed),
    ];
    // The direction at a point: that of a circle through it and its neighbours.
    let last = points.len() - 1;
    let steps: Vec<Vec2> = (0..last)
        .map(|i| step(points[i].place, points[i + 1].place) / ways[i])
        .collect();
    let middle = |i: usize| {
        let (before, after) = (ways[i - 1], ways[i]);
        (steps[i - 1] * after + steps[i] * before) / (before + after)
    };
    let ahead: Vec<Vec2> = (0..=last)
        .map(|i| match i {
            _ if last == 1 => steps[0],
            0 => (steps[0] * 3.0 - middle(1)) / 2.0,
            _ if i == last => (steps[last - 1] * 3.0 - middle(last - 1)) / 2.0,
            _ => middle(i),
        })
        .collect();
    let mut line: Vec<(Sample, usize)> = Vec::new();
    for i in 0..last {
        let way = ways[i];
        let narrow = points[i].width.min(points[i + 1].width);
        let count = (way / (narrow / 3.0).clamp(2.0, 16.0)).ceil().max(1.0) as usize;
        let from = [points[i].place.x, points[i].place.z];
        let to = [points[i + 1].place.x, points[i + 1].place.z];
        // The last point of all belongs to the last part.
        for k in 0..count + usize::from(i + 1 == last) {
            let part = k as f32 / count as f32;
            let at = [0, 1].map(|axis| {
                let slopes = [ahead[i][axis], ahead[i + 1][axis]];
                hermite(from[axis], to[axis], slopes[0], slopes[1], way, part)
            });
            let [level, half, depth, speed] = [0, 1, 2, 3].map(|n| {
                let (values, slopes): &(Vec<f32>, Vec<f32>) = &values[n];
                hermite(
                    values[i],
                    values[i + 1],
                    slopes[i],
                    slopes[i + 1],
                    way,
                    part,
                )
            });
            line.push((
                Sample {
                    at: snap(at),
                    level,
                    half,
                    depth,
                    speed,
                    along: 0.0,
                    ahead: [0.0; 2],
                    steep: 0.0,
                    waves: 1.0,
                },
                i,
            ));
        }
    }
    let last = line.len() - 1;
    for i in 1..=last {
        let way = Vec2::from(line[i].0.at) - Vec2::from(line[i - 1].0.at);
        line[i].0.along = line[i - 1].0.along + way.length();
        // Rounding must not let it go up.
        line[i].0.level = line[i].0.level.min(line[i - 1].0.level);
    }
    for i in 0..=last {
        let (a, b) = (line[i.saturating_sub(1)].0.at, line[(i + 1).min(last)].0.at);
        line[i].0.ahead = (Vec2::from(b) - Vec2::from(a)).normalize_or(Vec2::X).into();
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points() -> Vec<RiverPoint> {
        [
            [0.0, 9.0, 0.0],
            [80.0, 8.0, 20.0],
            [160.0, 8.0, -20.0],
            [240.0, 1.0, 0.0],
        ]
        .map(|place| RiverPoint {
            place: Vec3::from(place),
            width: 14.0,
            depth: 2.0,
            speed: 1.0,
        })
        .into()
    }

    #[test]
    fn it_goes_through_its_points_and_never_up() {
        let river = River::new(Sector::ORIGIN, &points()).unwrap();
        let line: Vec<Vec3> = river.line().collect();
        assert!(line.is_sorted_by(|a, b| a.y >= b.y));
        for point in points() {
            assert!(line.iter().any(|at| (at - point.place).length() < 0.01));
        }
        // It is smooth: no turn of more than a few degrees at once.
        for three in line.windows(3) {
            let (a, b) = (three[1] - three[0], three[2] - three[1]);
            assert!(
                a.with_y(0.0).angle_between(b.with_y(0.0)) < 0.2,
                "{three:?}"
            );
        }
        // Faster and whiter where it is steep.
        let of = |along: f32| {
            let samples = river.samples();
            let i = samples.iter().position(|s| s.along >= along).unwrap();
            river.at(i, 0.0, 0.0)
        };
        let (level, steep) = (of(130.0), of(210.0));
        assert!(steep.flow.length() > 1.5 * level.flow.length());
        assert!(steep.white > 0.9 && level.white < 0.01, "{steep:?}");
    }

    #[test]
    fn bad_rivers_are_refused() {
        let refused = |change: fn(&mut Vec<RiverPoint>)| {
            let mut points = points();
            change(&mut points);
            River::new(Sector::ORIGIN, &points).unwrap_err()
        };
        assert_eq!(refused(|p| p.truncate(1)), Refused::TooFew);
        assert_eq!(refused(|p| p[2].place.x = f32::NAN), Refused::Place(2));
        assert_eq!(refused(|p| p[2].place.z = -1e9), Refused::Place(2));
        assert_eq!(
            refused(|p| p[2].place.y = f32::NAN),
            Refused::Value("level")
        );
        assert_eq!(refused(|p| p[1].width = 0.0), Refused::Value("width"));
        assert_eq!(
            refused(|p| p[1].depth = f32::INFINITY),
            Refused::Value("depth")
        );
        assert_eq!(refused(|p| p[1].speed = -1.0), Refused::Value("speed"));
        assert_eq!(refused(|p| p[2].place.y = 8.5), Refused::Uphill(1));
        assert_eq!(refused(|p| p[1].place = p[0].place), Refused::TooClose(0));
        let back = |p: &mut Vec<RiverPoint>| p[2].place = Vec3::new(20.0, 8.0, 30.0);
        assert!(matches!(refused(back), Refused::TooTight(_)));
        assert_eq!(
            refused(|p| *p = vec![p[0]; RIVER_POINTS + 1]),
            Refused::TooMany(RIVER_POINTS)
        );
        let river = River::new(Sector::ORIGIN, &points()).unwrap();
        assert_eq!(river.into_water(0.0, |_| false), Err(Refused::NeverMeets));
        assert_eq!(river.out_of_water(9.0, |_| false), Err(Refused::NeverMeets));
        assert_eq!(
            river.into_water(f32::NAN, |_| true),
            Err(Refused::Value("level"))
        );
        assert_eq!(river.with_longest(f32::NAN), Err(Refused::Value("longest")));
    }
}
