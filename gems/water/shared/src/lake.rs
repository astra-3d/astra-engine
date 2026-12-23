//! Water that stands: lakes, ponds and basins.

use std::sync::Arc;

use astra_engine::prelude::*;

use crate::refused::{Refused, check_place, within};
use crate::shallow::{STEEPEST, Shallow, longest_wave};

/// The most points that the outline and the islands of a lake can have together.
pub const LAKE_POINTS: usize = 16_384;

/// How a lake is meant to be. [`Lake::new`] makes one from it.
#[derive(Clone, Debug, PartialEq)]
pub struct LakeShape {
    /// The bank, as x and z in metres from the middle of the lake's sector, in either
    /// direction. It may reach into other sectors, up to 16 km.
    pub outline: Vec<Vec2>,
    /// The banks of islands.
    pub islands: Vec<Vec<Vec2>>,
    /// The height of the water at rest, in metres above 0.
    pub level: f32,
    /// How deep it is at most, in metres.
    pub depth: f32,
    /// By how many metres it gets deeper with each metre from the bank.
    pub bank: f32,
    /// The length of its longest waves in metres. None works it out from its size; see
    /// [`longest_wave`].
    pub longest: Option<f32>,
}

impl Default for LakeShape {
    fn default() -> Self {
        Self {
            outline: Vec::new(),
            islands: Vec::new(),
            level: 0.0,
            depth: 10.0,
            bank: 0.2,
            longest: None,
        }
    }
}

impl LakeShape {
    /// Sets [`depth`](Self::depth) and [`bank`](Self::bank) from the ground, which this asks
    /// at about a thousand places. The slope is one that nine of ten places keep to, so that
    /// waves do not go below the ground.
    ///
    /// # Errors
    ///
    /// As [`Lake::new`], and if there is no ground below the level.
    pub fn fit(
        &mut self,
        sector: Sector,
        ground: impl Fn(Position) -> Option<f32>,
    ) -> Result<(), Refused> {
        let lake = Lake::new(sector, self.clone())?;
        let [low, high] = lake.bounds();
        let mut found = Vec::new();
        for i in 0..1024 {
            let part = [i % 32, i / 32].map(|n| (n as f32 + 0.5) / 32.0);
            let [x, z] = [0, 1].map(|axis| low[axis] + (high[axis] - low[axis]) * part[axis]);
            let place = Position::new(sector, Vec3::new(x, 0.0, z));
            let away = lake.distance(place);
            if away > 0.0
                && let Some(ground) = ground(place)
                && self.level > ground
            {
                found.push((away, self.level - ground));
            }
        }
        let deepest = found
            .iter()
            .fold(0.0_f32, |most, (_, depth)| most.max(*depth));
        if found.is_empty() {
            return Err(Refused::Value("the depth of the ground"));
        }
        let mut slopes: Vec<f32> = found.iter().map(|(away, depth)| depth / away).collect();
        slopes.sort_by(f32::total_cmp);
        self.depth = deepest.clamp(0.1, 1_000.0);
        self.bank = slopes[slopes.len() / 10].clamp(0.01, 2.0);
        Ok(())
    }
}

/// A lake. Spawn it as an entity, or give it to [`Bodies`](crate::Bodies). It does not change;
/// to change it, make another. Copies share their points.
#[derive(Component, Clone, Debug)]
pub struct Lake(Arc<Inner>);

impl PartialEq for Lake {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || *self.0 == *other.0
    }
}

#[derive(Debug, PartialEq)]
struct Inner {
    sector: Sector,
    level: f32,
    depth: f32,
    bank: f32,
    longest: f32,
    /// The points of all banks. The water is on the side of z when a bank goes along x.
    points: Vec<[f32; 2]>,
    /// Where each bank begins, and the end of the last one.
    rings: Vec<usize>,
    bounds: [[f32; 2]; 2],
    area: f32,
}

/// Where a place is in a lake.
#[derive(Clone, Copy, Debug)]
pub(crate) struct InLake {
    /// Metres to the bank, at most [`Lake::told`], and negative outside.
    pub away: f32,
    /// The way from the bank, 1 long.
    pub inward: [f32; 2],
}

/// `a` to the left of `b`.
fn cross(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}

fn way(from: [f32; 2], to: [f32; 2]) -> [f32; 2] {
    [to[0] - from[0], to[1] - from[1]]
}

fn area(ring: &[[f32; 2]]) -> f64 {
    let next = ring.iter().cycle().skip(1);
    let twice = ring.iter().zip(next).map(|(a, b)| {
        let [ax, az] = way(ring[0], *a).map(f64::from);
        let [bx, bz] = way(ring[0], *b).map(f64::from);
        ax * bz - az * bx
    });
    twice.sum::<f64>() / 2.0
}

impl Lake {
    /// A lake around the middle of a sector.
    ///
    /// # Errors
    ///
    /// If a number is not one or cannot be, if banks cross each other, or if an island is not
    /// in the water.
    pub fn new(sector: Sector, shape: LakeShape) -> Result<Self, Refused> {
        let level = within("level", shape.level, -20_000.0..=20_000.0)?;
        let depth = within("depth", shape.depth, 0.1..=1_000.0)?;
        let bank = within("bank", shape.bank, 0.01..=2.0)?;
        let count = shape.outline.len() + shape.islands.iter().map(Vec::len).sum::<usize>();
        if count > LAKE_POINTS {
            return Err(Refused::TooMany(LAKE_POINTS));
        }
        let mut points: Vec<[f32; 2]> = Vec::with_capacity(count);
        let mut rings = vec![0];
        let mut areas = Vec::new();
        for ring in std::iter::once(&shape.outline).chain(&shape.islands) {
            if ring.len() < 3 {
                return Err(Refused::TooFew);
            }
            let first = points.len();
            for point in ring {
                points.push(check_place(points.len(), point.to_array())?);
            }
            let ring = &mut points[first..];
            for i in 0..ring.len() {
                if ring[i] == ring[(i + 1) % ring.len()] {
                    return Err(Refused::TooClose(first + i));
                }
            }
            areas.push(area(ring));
            rings.push(points.len());
        }
        let islands: f64 = areas[1..].iter().map(|area| area.abs()).sum();
        let area = (areas[0].abs() - islands) as f32;
        let mut bounds = [[f32::INFINITY; 2], [f32::NEG_INFINITY; 2]];
        for point in &points[..rings[1]] {
            for axis in 0..2 {
                bounds[0][axis] = bounds[0][axis].min(point[axis]);
                bounds[1][axis] = bounds[1][axis].max(point[axis]);
            }
        }
        let longest = match shape.longest {
            Some(longest) => within("longest", longest, 0.0..=1_000_000.0)?,
            None => longest_wave(area.max(0.0).sqrt()),
        };
        let mut lake = Self(Arc::new(Inner {
            sector,
            level,
            depth,
            bank,
            longest,
            points,
            rings,
            bounds,
            area,
        }));
        lake.check()?;
        // The outline goes round to the left, and islands to the right.
        let inner = Arc::get_mut(&mut lake.0).expect("nobody else has it yet");
        for (i, area) in areas.into_iter().enumerate() {
            if (area > 0.0) != (i == 0) {
                inner.points[inner.rings[i]..inner.rings[i + 1]].reverse();
            }
        }
        Ok(lake)
    }

    /// Whether banks cross, and whether islands are in the water and not in each other.
    fn check(&self) -> Result<(), Refused> {
        let points = &self.0.points;
        // Lines sorted by where they begin along x, so that few have to be compared.
        let mut lines: Vec<(f32, f32, usize, usize)> = (0..points.len())
            .map(|i| {
                let next = self.next(i);
                let (a, b) = (points[i][0], points[next][0]);
                (a.min(b), a.max(b), i, next)
            })
            .collect();
        lines.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (k, &(_, end, a, a_next)) in lines.iter().enumerate() {
            for &(start, _, b, b_next) in &lines[k + 1..] {
                if start > end {
                    break;
                }
                let ends = [points[a], points[a_next], points[b], points[b_next]];
                let is_wrong = if a_next == b || b_next == a {
                    // Neighbours share a point. They must not lie on each other.
                    let [before, at, after] = if a_next == b {
                        [ends[0], ends[1], ends[3]]
                    } else {
                        [ends[2], ends[3], ends[1]]
                    };
                    let (come, go) = (way(before, at), way(at, after));
                    cross64(come, go) == 0.0 && come[0] * go[0] + come[1] * go[1] < 0.0
                } else {
                    do_meet(ends)
                };
                if is_wrong {
                    return Err(Refused::Crosses(a.min(b), a.max(b)));
                }
            }
        }
        for (i, ring) in self.0.rings.windows(2).enumerate().skip(1) {
            // No banks cross, so one point tells where the whole island is.
            let point = points[ring[0]];
            let is_in = |ring: &[usize]| is_inside(point, &points[ring[0]..ring[1]]);
            let rings = || self.0.rings.windows(2).enumerate();
            let is_in_island = rings().skip(1).any(|(k, ring)| k != i && is_in(ring));
            if is_in_island || !is_in(&self.0.rings[..2]) {
                return Err(Refused::IslandOutside(i - 1));
            }
        }
        Ok(())
    }

    /// The sector whose middle its points are given from.
    pub fn sector(&self) -> Sector {
        self.0.sector
    }

    /// The height of the water at rest, in metres above 0.
    pub fn level(&self) -> f32 {
        self.0.level
    }

    /// How deep it is at most, in metres.
    pub fn deepest(&self) -> f32 {
        self.0.depth
    }

    /// The length of its longest waves, in metres.
    pub fn longest(&self) -> f32 {
        self.0.longest
    }

    /// How large its surface is, in square metres.
    pub fn area(&self) -> f32 {
        self.0.area
    }

    /// The lowest and the highest x and z of its outline, from the middle of its sector.
    pub fn bounds(&self) -> [[f32; 2]; 2] {
        self.0.bounds
    }

    /// Its banks: the outline and then the islands. With water on the left, seen from above
    /// with x to the right and z up.
    pub fn banks(&self) -> impl Iterator<Item = &[[f32; 2]]> {
        self.0
            .rings
            .windows(2)
            .map(|ring| &self.0.points[ring[0]..ring[1]])
    }

    /// How many metres it is from a place to the bank. Negative outside. This looks at all
    /// points; [`Waters`](crate::Waters) is faster.
    pub fn distance(&self, position: Position) -> f32 {
        let way = position - Position::new(self.0.sector, Vec3::ZERO);
        let point = [way.x, way.z];
        self.nearest(point, 0..self.0.points.len(), f32::INFINITY)
            .map_or(f32::NEG_INFINITY, |found| found.away)
    }

    pub(crate) fn points(&self) -> &[[f32; 2]] {
        &self.0.points
    }

    /// The point after this one on the same bank.
    pub(crate) fn next(&self, i: usize) -> usize {
        match self.0.rings.binary_search(&(i + 1)) {
            Ok(ring) => self.0.rings[ring - 1],
            Err(_) => i + 1,
        }
    }

    fn before(&self, i: usize) -> usize {
        match self.0.rings.binary_search(&i) {
            Ok(ring) => self.0.rings[ring + 1] - 1,
            Err(_) => i - 1,
        }
    }

    /// Up to how many metres from the bank it matters how far it is.
    pub(crate) fn told(&self) -> f32 {
        (self.0.depth / self.0.bank.min(STEEPEST)).max(32.0)
    }

    /// How the nearest one of these lines says that a point is in the lake. None without lines.
    pub(crate) fn nearest(
        &self,
        point: [f32; 2],
        lines: impl IntoIterator<Item = usize>,
        told: f32,
    ) -> Option<InLake> {
        let points = &self.0.points;
        let lines = lines
            .into_iter()
            .map(|i| (i, points[i], points[self.next(i)]));
        self.nearest_of(point, lines, told)
    }

    /// The same for lines with their ends, all of them and `point` from the same middle.
    #[inline]
    pub(crate) fn nearest_of(
        &self,
        point: [f32; 2],
        lines: impl IntoIterator<Item = (usize, [f32; 2], [f32; 2])>,
        told: f32,
    ) -> Option<InLake> {
        // The square of the distance, the line, the part of it, and the way from there.
        let mut best = (f32::INFINITY, 0, 0.0, [0.0; 2], [0.0; 2]);
        for (i, a, b) in lines {
            let (along, to) = (way(a, b), way(a, point));
            let square = along[0] * along[0] + along[1] * along[1];
            let part = ((to[0] * along[0] + to[1] * along[1]) / square).clamp(0.0, 1.0);
            let off = [to[0] - along[0] * part, to[1] - along[1] * part];
            let distance = off[0] * off[0] + off[1] * off[1];
            if distance < best.0 {
                best = (distance, i, part, off, along);
            }
        }
        let (square, i, part, off, along) = best;
        if square == f32::INFINITY {
            return None;
        }
        let points = &self.0.points;
        // At a corner, the line on the other side has a say too.
        let turn = if part == 0.0 {
            cross(way(points[self.before(i)], points[i]), along)
        } else if part == 1.0 {
            let next = self.next(i);
            cross(along, way(points[next], points[self.next(next)]))
        } else {
            0.0
        };
        let is_in = if turn == 0.0 {
            cross(along, off) >= 0.0
        } else {
            turn < 0.0
        };
        let distance = square.sqrt();
        let side = if is_in { 1.0 } else { -1.0 };
        let inward = if distance > 1e-3 {
            off.map(|v| v / distance * side)
        } else {
            let long = along[0].hypot(along[1]);
            [-along[1] / long, along[0] / long]
        };
        Some(InLake {
            away: distance.min(told) * side,
            inward,
        })
    }

    /// The depth at this distance from the bank.
    pub(crate) fn depth_at(&self, away: f32) -> f32 {
        (away * self.0.bank).min(self.0.depth).max(0.0)
    }

    /// What its waves feel.
    pub(crate) fn shallow(&self, found: InLake) -> Shallow {
        let bank = self.0.bank.min(STEEPEST);
        let calm = (found.away * bank).clamp(0.0, self.0.depth);
        let is_slope = calm > 0.0 && calm < self.0.depth;
        Shallow {
            calm,
            slope: found.inward.map(|v| if is_slope { v * bank } else { 0.0 }),
            reach: self.reach(),
        }
    }

    pub(crate) fn reach(&self) -> f32 {
        self.0.longest / std::f32::consts::TAU
    }
}

fn cross64(a: [f32; 2], b: [f32; 2]) -> f64 {
    f64::from(a[0]) * f64::from(b[1]) - f64::from(a[1]) * f64::from(b[0])
}

/// Whether two lines have a point in common. Exact, because places are whole 1024ths.
fn do_meet([a, b, c, d]: [[f32; 2]; 4]) -> bool {
    let side = |a, b, point| cross64(way(a, b), way(a, point));
    let [c_side, d_side] = [side(a, b, c), side(a, b, d)];
    let [a_side, b_side] = [side(c, d, a), side(c, d, b)];
    let is_between = |a: [f32; 2], b: [f32; 2], point: [f32; 2]| {
        (0..2).all(|k| (a[k].min(b[k])..=a[k].max(b[k])).contains(&point[k]))
    };
    (c_side * d_side < 0.0 && a_side * b_side < 0.0)
        || (c_side == 0.0 && is_between(a, b, c))
        || (d_side == 0.0 && is_between(a, b, d))
        || (a_side == 0.0 && is_between(c, d, a))
        || (b_side == 0.0 && is_between(c, d, b))
}

/// Whether a point is inside a ring.
fn is_inside(point: [f32; 2], ring: &[[f32; 2]]) -> bool {
    let next = ring.iter().cycle().skip(1);
    let crossed = ring.iter().zip(next).filter(|(a, b)| {
        (a[1] > point[1]) != (b[1] > point[1])
            && (cross64(way(**a, **b), way(**a, point)) > 0.0) == (b[1] > a[1])
    });
    crossed.count() % 2 == 1
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn round(middle: [f32; 2], radius: f32, count: usize) -> Vec<Vec2> {
        (0..count)
            .map(|i| std::f32::consts::TAU * i as f32 / count as f32)
            .map(|angle| Vec2::from(middle) + Vec2::from_angle(angle) * radius)
            .collect()
    }

    fn at(x: f32, z: f32) -> Position {
        Position::new(Sector::ORIGIN, Vec3::new(x, 0.0, z))
    }

    /// A square of 100 m with a bay, and an island in it.
    fn with_island() -> LakeShape {
        let points = [
            [0.0, 0.0],
            [100.0, 0.0],
            [100.0, 100.0],
            [50.0, 60.0],
            [0.0, 100.0],
        ];
        LakeShape {
            outline: points.map(Vec2::from).to_vec(),
            islands: vec![round([50.0, 30.0], 10.0, 24)],
            ..LakeShape::default()
        }
    }

    #[test]
    fn distances_have_the_right_sign() {
        let mut shapes = [with_island(), with_island()];
        // The direction of the points does not matter.
        shapes[1].outline.reverse();
        shapes[1].islands[0].reverse();
        for shape in shapes {
            let lake = Lake::new(Sector::ORIGIN, shape).unwrap();
            assert!(
                (lake.area() - (8_000.0 - 310.6)).abs() < 1.0,
                "{}",
                lake.area()
            );
            for (x, z, away) in [
                (5.0, 50.0, 5.0),
                (-3.0, 50.0, -3.0),
                (-3.0, -4.0, -5.0),
                (103.0, 104.0, -5.0),
                // Under the point of the bay, and in the bay.
                (50.0, 55.0, 5.0),
                (50.0, 90.0, -23.426),
                (50.0, 30.0, -9.914),
                (50.0, 15.0, 5.0),
            ] {
                let found = lake.distance(at(x, z));
                assert!((found - away).abs() < 0.01, "{x} {z}: {found}");
            }
        }
    }

    #[test]
    fn bad_lakes_are_refused() {
        let refused = |change: fn(&mut LakeShape)| {
            let mut shape = with_island();
            change(&mut shape);
            Lake::new(Sector::ORIGIN, shape).unwrap_err()
        };
        assert_eq!(refused(|s| s.level = f32::NAN), Refused::Value("level"));
        assert_eq!(refused(|s| s.depth = 0.0), Refused::Value("depth"));
        assert_eq!(refused(|s| s.bank = f32::INFINITY), Refused::Value("bank"));
        assert_eq!(
            refused(|s| s.longest = Some(-1.0)),
            Refused::Value("longest")
        );
        assert_eq!(refused(|s| s.outline.truncate(2)), Refused::TooFew);
        assert_eq!(refused(|s| s.outline[1].x = f32::NAN), Refused::Place(1));
        assert_eq!(refused(|s| s.outline[2].y = 1e6), Refused::Place(2));
        assert_eq!(
            refused(|s| s.outline[2] = s.outline[1]),
            Refused::TooClose(1)
        );
        assert_eq!(refused(|s| s.outline.swap(1, 2)), Refused::Crosses(0, 2));
        // A spike without width, and an island that touches the bank.
        let spike = |s: &mut LakeShape| s.outline.insert(1, Vec2::new(200.0, 0.0));
        assert_eq!(refused(spike), Refused::Crosses(0, 1));
        assert!(matches!(
            refused(|s| s.islands[0] = round([5.0, 30.0], 5.0, 24)),
            Refused::Crosses(..)
        ));
        let away = |s: &mut LakeShape| s.islands[0] = round([500.0, 30.0], 5.0, 24);
        assert_eq!(refused(away), Refused::IslandOutside(0));
        let nested = |s: &mut LakeShape| s.islands.push(round([50.0, 30.0], 5.0, 24));
        assert_eq!(refused(nested), Refused::IslandOutside(1));
        let many = |s: &mut LakeShape| s.outline = round([0.0, 0.0], 9e3, LAKE_POINTS);
        assert_eq!(refused(many), Refused::TooMany(LAKE_POINTS));
    }

    #[test]
    fn the_depth_can_come_from_the_ground() {
        let mut shape = LakeShape {
            outline: round([100.0, 0.0], 200.0, 90),
            level: 300.0,
            ..LakeShape::default()
        };
        let bowl = |place: Position| {
            let away = Vec2::new(place.local.x - 100.0, place.local.z).length();
            Some(300.0 - (200.0 - away) * 0.1)
        };
        shape.fit(Sector::new(5, 5), bowl).unwrap();
        assert!((shape.depth - 20.0).abs() < 1.0, "{}", shape.depth);
        assert!((shape.bank - 0.1).abs() < 0.01, "{}", shape.bank);
        assert!(shape.fit(Sector::new(5, 5), |_| Some(400.0)).is_err());
    }
}
