//! Lakes and rivers as triangles, without a GPU.

use std::collections::{BTreeSet, HashMap};

use astra_engine::prelude::*;

use crate::lake::InLake;
use crate::river::InRiver;
use crate::{Lake, River, Waters};

/// A point of the surface at rest, with all that waves and light need there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshPoint {
    /// The place without waves, in metres from the middle of [`WaterMesh::sector`].
    pub place: Vec3,
    /// How deep the water is, in metres.
    pub depth: f32,
    /// The depth that waves feel, and the longest wave divided by 2π. For `held` in
    /// [`SHALLOW_WGSL`](crate::SHALLOW_WGSL).
    pub calm: f32,
    /// See [`Shallow::reach`](crate::Shallow::reach).
    pub reach: f32,
    /// Metres to the bank.
    pub away: f32,
    /// The current along x and z, in metres per second.
    pub flow: Vec2,
    /// How white rapids make it, from 0 to 1.
    pub white: f32,
    /// How much of a river is left where it is in another water, from 0 to 1. Always 1 for a
    /// lake.
    pub share: f32,
    /// Metres along a river from its source. 0 for a lake.
    pub along: f32,
    /// The greatest way to a point next to it, in metres. Waves shorter than twice that cannot
    /// be shown.
    pub spacing: f32,
}

/// Triangles of a lake or a river.
#[derive(Clone, Debug, PartialEq)]
pub struct WaterMesh {
    /// Places are given from the middle of this sector.
    pub sector: Sector,
    /// The points.
    pub points: Vec<MeshPoint>,
    /// Three points each, counter-clockwise from above.
    pub triangles: Vec<[u32; 3]>,
}

/// How close to each other the points of a lake are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detail {
    /// At the bank, in metres. The nearest power of two is taken.
    pub finest: f32,
    /// In the middle, in metres.
    pub coarsest: f32,
    /// If there would be more points than this, both are doubled until there are not.
    pub most: usize,
}

impl Lake {
    /// The detail that shows the waves of this lake.
    pub fn detail(&self) -> Detail {
        // The shortest waves that have a height are 8 m long.
        let has_waves = self.longest() > 8.0;
        let coarsest = if has_waves {
            (self.longest() / 8.0).clamp(4.0, 16.0)
        } else {
            128.0
        };
        Detail {
            finest: if has_waves { 4.0 } else { 8.0 },
            coarsest,
            most: 300_000,
        }
    }

    /// The surface as triangles. It follows the banks exactly, and gets coarser away from them.
    ///
    /// It does not depend on where a camera is, so points never jump.
    pub fn mesh(&self, detail: Detail) -> WaterMesh {
        let power = |metres: f32| metres.clamp(0.25, 4_096.0).log2().round() as i32;
        let mut finest = power(detail.finest);
        let mut coarsest = power(detail.coarsest).max(finest);
        loop {
            let most = if finest >= 12 {
                usize::MAX
            } else {
                detail.most
            };
            if let Some(mesh) = Cutter::new(self, finest, coarsest).cut(most) {
                return mesh;
            }
            finest += 1;
            coarsest += 1;
        }
    }
}

/// Places in 1024ths of a metre, in which all of a lake is exact.
type Grid = [i32; 2];
const UNIT: f32 = 1024.0;

fn metres(at: Grid) -> [f32; 2] {
    at.map(|v| v as f32 / UNIT)
}

/// Twice the area of a triangle. Positive if it goes round to the left.
fn area(a: Grid, b: Grid, c: Grid) -> i64 {
    let way = |to: Grid| [0, 1].map(|k| i64::from(to[k]) - i64::from(a[k]));
    let (b, c) = (way(b), way(c));
    b[0] * c[1] - b[1] * c[0]
}

/// Cuts a lake into squares, and those at its banks into smaller pieces.
struct Cutter<'a> {
    lake: &'a Lake,
    finest: i32,
    coarsest: i32,
    points: Vec<MeshPoint>,
    numbers: HashMap<Grid, u32>,
    /// Convex pieces, each with its corners to the left.
    pieces: Vec<Vec<Grid>>,
}

impl<'a> Cutter<'a> {
    fn new(lake: &'a Lake, finest: i32, coarsest: i32) -> Self {
        Self {
            lake,
            finest,
            coarsest,
            points: Vec::new(),
            numbers: HashMap::new(),
            pieces: Vec::new(),
        }
    }

    /// None if there are more points than `most`.
    fn cut(mut self, most: usize) -> Option<WaterMesh> {
        let [low, high] = self.lake.bounds();
        // One square around all of it, whose corners are multiples of the coarsest one.
        let step = 2_f32.powi(self.coarsest);
        let corner = low.map(|v| (v / step).floor() * step);
        let size = (high[0] - corner[0]).max(high[1] - corner[1]);
        let level = (size.log2().ceil() as i32).max(self.coarsest);
        let lines: Vec<usize> = (0..self.lake.points().len()).collect();
        if !self.square(corner.map(|v| (v * UNIT) as i32), level, &lines, most) {
            return None;
        }
        let triangles = self.join();
        (self.points.len() <= most).then(|| WaterMesh {
            sector: self.lake.sector(),
            points: self.points,
            triangles,
        })
    }

    /// Goes through a square of 2^`level` metres. `lines` are those of the bank that can be the
    /// nearest from somewhere in it. False if there are too many points.
    fn square(&mut self, corner: Grid, level: i32, lines: &[usize], most: usize) -> bool {
        let size = 2_f32.powi(level);
        let side = (size * UNIT) as i32;
        let middle = metres(corner).map(|v| v + size / 2.0);
        let reach = size * std::f32::consts::FRAC_1_SQRT_2;
        let found = self.nearest(middle, lines);
        let away = found.away.abs();
        let has_bank = away <= reach;
        if !has_bank && found.away < 0.0 {
            return true;
        }
        let is_fine = level <= self.finest;
        let is_whole = !has_bank && level <= self.coarsest && away - reach >= 3.0 * size;
        if !is_fine && !is_whole {
            let near: Vec<usize> = lines
                .iter()
                .copied()
                .filter(|i| self.nearest(middle, &[*i]).away.abs() <= away + 2.0 * reach + 0.01)
                .collect();
            let half = side / 2;
            return (0..4).all(|k| {
                let corner = [corner[0] + (k & 1) * half, corner[1] + (k >> 1) * half];
                self.square(corner, level - 1, &near, most)
            });
        }
        let far = corner.map(|v| v + side);
        if has_bank {
            self.pieces_at_bank(corner, far, lines, size);
        } else {
            let corners = [corner, [far[0], corner[1]], far, [corner[0], far[1]]];
            self.piece(corners.to_vec(), lines, size);
        }
        self.points.len() <= most
    }

    fn nearest(&self, point: [f32; 2], lines: &[usize]) -> InLake {
        let found = self
            .lake
            .nearest(point, lines.iter().copied(), f32::INFINITY);
        found.expect("there is always a nearest line")
    }

    /// Cuts the water in a square into pieces between vertical lines, through every corner of
    /// the bank and every place where it leaves the square.
    fn pieces_at_bank(&mut self, low: Grid, high: Grid, lines: &[usize], size: f32) {
        let points = self.lake.points();
        let grid = |i: usize| points[i].map(|v| (v * UNIT) as i32);
        let ends: Vec<[Grid; 2]> = lines
            .iter()
            .map(|i| [grid(*i), grid(self.lake.next(*i))])
            // Always from left to right, so that both sides of a square get the same numbers.
            .map(|[a, b]| if a <= b { [a, b] } else { [b, a] })
            .collect();
        let mut cuts = vec![low[0], high[0]];
        for [a, b] in &ends {
            for end in [a, b] {
                if (low[1]..=high[1]).contains(&end[1]) {
                    cuts.push(end[0]);
                }
            }
            for z in [low[1], high[1]] {
                if (a[1] < z) != (b[1] < z) && a[1] != b[1] {
                    cuts.push(crossing([a[1], a[0]], [b[1], b[0]], z));
                }
            }
        }
        cuts.retain(|x| (low[0]..=high[0]).contains(x));
        cuts.sort_unstable();
        cuts.dedup();
        for pair in cuts.windows(2) {
            let (left, right) = (pair[0], pair[1]);
            // The bank on both sides of this strip, from low to high.
            let mut limits = vec![[low[1]; 2], [high[1]; 2]];
            for [a, b] in &ends {
                if a[0] <= left && b[0] >= right {
                    let limit = [left, right].map(|x| crossing(*a, *b, x));
                    limits.push(limit.map(|z| z.clamp(low[1], high[1])));
                }
            }
            limits.sort_unstable_by_key(|[a, b]| i64::from(*a) + i64::from(*b));
            for pair in limits.windows(2) {
                let (below, above) = (pair[0], pair[1]);
                let height = |k: usize| i64::from(above[k]) - i64::from(below[k]);
                if height(0) + height(1) <= 0 {
                    continue;
                }
                let sum = [below[0], below[1], above[0], above[1]];
                let middle = [
                    (left as f32 + right as f32) / 2.0 / UNIT,
                    sum.map(|v| v as f32 / 4.0).iter().sum::<f32>() / UNIT,
                ];
                if self.nearest(middle, lines).away <= 0.0 {
                    continue;
                }
                let mut corners = vec![
                    [left, below[0]],
                    [right, below[1]],
                    [right, above[1]],
                    [left, above[0]],
                ];
                corners.dedup();
                if corners.first() == corners.last() {
                    corners.pop();
                }
                if corners.len() >= 3 {
                    self.piece(corners, lines, size);
                }
            }
        }
    }

    fn piece(&mut self, corners: Vec<Grid>, lines: &[usize], size: f32) {
        for corner in &corners {
            self.point(*corner, lines, size);
        }
        self.pieces.push(corners);
    }

    /// The number of a point.
    fn point(&mut self, at: Grid, lines: &[usize], size: f32) -> u32 {
        if let Some(number) = self.numbers.get(&at) {
            let spacing = &mut self.points[*number as usize].spacing;
            *spacing = spacing.max(size);
            return *number;
        }
        let [x, z] = metres(at);
        let mut found = self.nearest([x, z], lines);
        found.away = found.away.max(0.0);
        let number = self.points.len() as u32;
        let shallow = self.lake.shallow(found);
        self.points.push(MeshPoint {
            place: Vec3::new(x, self.lake.level(), z),
            depth: self.lake.depth_at(found.away),
            calm: shallow.calm,
            reach: shallow.reach,
            away: found.away,
            flow: Vec2::ZERO,
            white: 0.0,
            share: 1.0,
            along: 0.0,
            spacing: size,
        });
        self.numbers.insert(at, number);
        number
    }

    /// Makes triangles of all pieces. Where a piece has a longer side than its neighbours, it
    /// gets their points too, so that there is no gap.
    fn join(&mut self) -> Vec<[u32; 3]> {
        // All points that have the same x, and the same z.
        let mut lines: [HashMap<i32, BTreeSet<i32>>; 2] = Default::default();
        for at in self.numbers.keys() {
            for axis in 0..2 {
                lines[axis]
                    .entry(at[axis])
                    .or_default()
                    .insert(at[1 - axis]);
            }
        }
        let mut triangles = Vec::with_capacity(self.pieces.len() * 2);
        for piece in std::mem::take(&mut self.pieces) {
            let mut ring: Vec<Grid> = Vec::with_capacity(piece.len());
            for (i, &a) in piece.iter().enumerate() {
                let b = piece[(i + 1) % piece.len()];
                ring.push(a);
                let Some(axis) = (0..2).find(|axis| a[*axis] == b[*axis]) else {
                    continue;
                };
                let (from, to) = (a[1 - axis], b[1 - axis]);
                let between = lines[axis][&a[axis]].range(from.min(to) + 1..from.max(to));
                let first = ring.len();
                ring.extend(between.map(|other| {
                    let mut at = a;
                    at[1 - axis] = *other;
                    at
                }));
                if from > to {
                    ring[first..].reverse();
                }
            }
            self.fill(ring, &mut triangles);
        }
        triangles
    }

    /// Makes triangles of a convex ring whose sides can have points on them, by cutting off the
    /// smallest corner each time.
    fn fill(&self, mut ring: Vec<Grid>, triangles: &mut Vec<[u32; 3]>) {
        while ring.len() >= 3 {
            let count = ring.len();
            let at = |i: usize| {
                [
                    ring[(i + count - 1) % count],
                    ring[i],
                    ring[(i + 1) % count],
                ]
            };
            let corner = (0..count)
                .map(|i| (at(i), i))
                .map(|([a, b, c], i)| (area(a, b, c), i))
                .filter(|(area, _)| *area > 0)
                .min();
            let Some((_, i)) = corner else {
                // Thinner than a 1024th of a metre.
                break;
            };
            // The other way round, because z points towards the viewer.
            let [a, b, c] = at(i).map(|at| self.numbers[&at]);
            triangles.push([a, c, b]);
            ring.remove(i);
        }
    }
}

/// The second number of a line where its first one is `at`. `a` comes before `b`.
fn crossing(a: Grid, b: Grid, at: i32) -> i32 {
    // In the same direction whichever axis is asked for.
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    if at == a[0] {
        return a[1];
    }
    if at == b[0] {
        return b[1];
    }
    let part = f64::from(at - a[0]) / f64::from(b[0] - a[0]);
    (f64::from(a[1]) + f64::from(b[1] - a[1]) * part).round() as i32
}

impl River {
    /// The surface as triangles, as if there were no other water.
    pub fn mesh(&self) -> WaterMesh {
        self.ribbon(|_| None)
    }

    /// Rows of points across the river. `other` is what rules at a place in its stead.
    fn ribbon(&self, other: impl Fn(Position) -> Option<crate::Calm>) -> WaterMesh {
        // An even number, so that there are points in the middle.
        let count = (self.widest() / 4.0).ceil().clamp(4.0, 32.0) as usize;
        let count = count.next_multiple_of(2);
        let [from, to] = self.seen();
        let samples = self.samples();
        let is_seen = |i: &usize| {
            let along = |i: usize| samples[i.min(samples.len() - 1)].along;
            along(*i + 1) >= from && along(i.saturating_sub(1)) <= to
        };
        let mut points = Vec::new();
        let mut triangles = Vec::new();
        for i in (0..samples.len()).filter(is_seen) {
            let sample = &samples[i];
            let last = samples.len() - 1;
            let way = samples[(i + 1).min(last)].along - samples[i.saturating_sub(1)].along;
            let across = sample.across();
            for k in 0..=count {
                let side = k as f32 / count as f32 * 2.0 - 1.0;
                let river: InRiver = self.at(i, 0.0, side);
                let off = sample.half * side;
                let place = Vec3::new(
                    sample.at[0] + across[0] * off,
                    river.level,
                    sample.at[1] + across[1] * off,
                );
                let rules = river
                    .is_joined
                    .then(|| other(Position::new(self.sector(), place)))
                    .flatten();
                let flow = Vec2::new(river.flow.x, river.flow.z);
                let mut point = MeshPoint {
                    place,
                    depth: river.depth,
                    calm: river.shallow.calm,
                    reach: river.shallow.reach,
                    away: river.away,
                    flow,
                    white: river.white,
                    share: 1.0,
                    along: river.along,
                    spacing: (2.0 * sample.half / count as f32).max(way),
                };
                if let Some(rules) = rules {
                    point = MeshPoint {
                        place: place.with_y(rules.level),
                        depth: rules.depth,
                        calm: rules.shallow.calm,
                        reach: rules.shallow.reach,
                        flow: flow * river.share,
                        white: river.white * river.share,
                        share: river.share,
                        ..point
                    };
                }
                points.push(point);
            }
        }
        let wide = count as u32 + 1;
        for row in 1..(points.len() / wide as usize) as u32 {
            for k in 0..count as u32 {
                let a = (row - 1) * wide + k;
                let (b, c, d) = (a + 1, a + wide, a + wide + 1);
                triangles.extend([[a, b, c], [b, d, c]]);
            }
        }
        WaterMesh {
            sector: self.sector(),
            points,
            triangles,
        }
    }
}

impl Waters<'_> {
    /// The surface of a river that meets the lakes and the sea that are here. Points that are
    /// in another water have what rules there: the same level, and the same waves.
    pub fn river_mesh(&self, river: &River) -> WaterMesh {
        river.ribbon(|place| self.without_rivers(place))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lake::tests::round;
    use crate::{LakeShape, RiverPoint};

    /// The area of all triangles seen from above, which must all face up.
    fn area_of(mesh: &WaterMesh) -> f64 {
        let area = |triangle: &[u32; 3]| {
            let [a, b, c] = triangle.map(|i| mesh.points[i as usize].place.as_dvec3());
            let up = (b - a).cross(c - a).y / 2.0;
            assert!(up > 0.0, "{a} {b} {c}");
            up
        };
        mesh.triangles.iter().map(area).sum()
    }

    /// The sides that only one triangle has.
    fn edges(mesh: &WaterMesh) -> Vec<[Vec3; 2]> {
        let mut sides = HashMap::new();
        for [a, b, c] in &mesh.triangles {
            for (a, b) in [(a, b), (b, c), (c, a)] {
                *sides.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        assert!(sides.values().all(|count| *count <= 2));
        let single = sides.into_iter().filter(|(_, count)| *count == 1);
        single
            .map(|((a, b), _)| [a, b].map(|i| mesh.points[*i as usize].place))
            .collect()
    }

    fn check(shape: LakeShape, detail: Option<Detail>) -> WaterMesh {
        let lake = Lake::new(Sector::new(3, 4), shape).unwrap();
        let mesh = lake.mesh(detail.unwrap_or(lake.detail()));
        let wanted = f64::from(lake.area());
        let found = area_of(&mesh);
        assert!(
            (found - wanted).abs() < wanted * 1e-4 + 0.05,
            "{found} {wanted}"
        );
        // Without a gap or a crack, sides without a neighbour are on the bank.
        for [a, b] in edges(&mesh) {
            let middle = Position::new(lake.sector(), (a + b) / 2.0);
            let away = lake.distance(middle);
            assert!(away.abs() < 0.003, "{away} at {middle:?}");
        }
        mesh
    }

    #[test]
    fn lakes_are_covered_without_gaps() {
        // A round one with islands, over a corner of its sector.
        let mut outline = round([500.3, 511.7], 333.3, 300);
        for (i, point) in outline.iter_mut().enumerate() {
            *point += Vec2::new((i % 7) as f32 * 0.31, (i % 5) as f32 * 0.23);
        }
        let islands = vec![
            round([500.0, 500.0], 40.0, 50),
            round([600.0, 500.0], 0.7, 7),
            round([400.0, 640.0], 20.0, 3),
        ];
        let shape = LakeShape {
            outline,
            islands,
            ..LakeShape::default()
        };
        check(shape.clone(), None);
        let fine = Detail {
            finest: 2.0,
            coarsest: 32.0,
            most: 1_000_000,
        };
        let many = check(shape.clone(), Some(fine)).points.len();
        // Fewer points when there may not be as many.
        let most = many / 4;
        let mesh = check(shape, Some(Detail { most, ..fine }));
        assert!(mesh.points.len() <= most, "{}", mesh.points.len());
        // A basin whose sides lie on the grid, and a small pond.
        let corners = [[0.0, 0.0], [64.0, 0.0], [64.0, 32.0], [0.0, 32.0]];
        for scale in [1.0, 0.013] {
            let shape = LakeShape {
                outline: corners.map(|c| Vec2::from(c) * scale).to_vec(),
                ..LakeShape::default()
            };
            check(shape, None);
        }
    }

    #[test]
    fn points_know_their_water() {
        let shape = LakeShape {
            outline: round([0.0, 0.0], 5_000.0, 400),
            level: 812.5,
            depth: 30.0,
            bank: 0.1,
            ..LakeShape::default()
        };
        let mesh = check(shape, None);
        for point in &mesh.points {
            let away = 5_000.0 - Vec2::new(point.place.x, point.place.z).length();
            assert!((point.away - away).abs() < 0.2, "{} {away}", point.away);
            assert!((point.depth - (away * 0.1).clamp(0.0, 30.0)).abs() < 0.05);
            assert_eq!(point.place.y, 812.5);
        }
    }

    #[test]
    fn rivers_are_ribbons() {
        let points: Vec<RiverPoint> = (0..20_u8)
            .map(f32::from)
            .map(|i| RiverPoint {
                place: Vec3::new(i * 60.0, 50.0 - i, (i * 0.9).sin() * 70.0),
                width: 12.0 + i,
                depth: 2.0,
                speed: 1.5,
            })
            .collect();
        let river = River::new(Sector::new(-2, 0), &points).unwrap();
        let mesh = river.mesh();
        let wide = area_of(&mesh) / f64::from(river.length());
        assert!((18.0..25.0).contains(&wide), "{wide}");
        // The banks and both ends have no neighbour.
        for [a, b] in edges(&mesh) {
            let is_bank = |p: Vec3| {
                let same = mesh.points.iter().find(|point| point.place == p).unwrap();
                same.away == 0.0 || same.along == 0.0 || same.along == river.length()
            };
            assert!(is_bank(a) && is_bank(b));
        }
        for point in &mesh.points {
            assert_eq!(point.away == 0.0, point.flow.length() == 0.0);
        }
    }
}
