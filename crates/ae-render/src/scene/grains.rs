//! Thin things without levels: leaves, twigs, grass and everything else that a surface cannot be
//! pulled together from.
//!
//! `docs/geometry.md` explains the idea. A leaf that is smaller than a few pixels is let loose:
//! its triangles become *grains*. When grains get too small, two of them become one with the area
//! of both. While that happens, each of them slides into its half of the new one, so nothing
//! appears, vanishes or gets thinner, and the crown lets as much light through as before.
//!
//! What is allowed to be off is divided into *bands*: each allows 1.41 times as much as the
//! one before. For each band there is a *rung* with the triangles that are left, and where each
//! corner is at the beginning and at the end of it. All that a shader does is to mix the two.
//!
//! Close by, one allowance for a whole tree would be far too much for some parts of it. So the
//! grains are divided into *pieces*, each with rungs of its own, and what is thick is drawn as
//! cells, see `cells.rs`. Further away there is one allowance for all, and then the pieces and what
//! is thick are in rungs of the whole.

use std::collections::HashMap;

use ae_world::glam::{Vec2, Vec3};

use super::detail::{Part, Steps};
use super::{Image, Vertex};

/// Bands for each doubling of what is allowed.
pub(super) const PER_DOUBLING: f32 = 2.0;
/// The band that allows one metre.
const METRE: i32 = 40;

/// How many triangles a cell has at most.
pub(super) const CELL_TRIANGLES: usize = 128;
/// Words of the head of a cell.
pub(super) const CELL_WORDS: usize = 12;
/// Words of a corner.
pub(super) const CORNER_WORDS: usize = 6;
/// Words of the head of a mesh.
pub(super) const HEAD_WORDS: usize = 8;

/// The area of a grain that is just large enough, in squares of what is allowed. With half a
/// pixel allowed, 48 are 12 pixels.
const LEAST: f32 = 48.0;
/// A tube is let loose when it is this many times as wide as what is allowed: 2 pixels.
const TUBE: f32 = 4.0;
/// The same for a leaf. Its triangles may part much earlier, as nobody sees that.
const LEAF: f32 = 12.0;
/// From so many radii away on, a thing has one allowance. The same as `FAR` in `plant.wgsl`.
const FAR: f32 = 4.0;
/// What half a pixel is at a distance of 1, in a picture with 1440 lines. Only decides which rungs
/// are made.
const HALF_PIXEL: f32 = 0.000_288;
/// In the count of a rung: it is for two bands, and this is the second of them.
const LONG: u32 = 1 << 30;
const SECOND: u32 = 1 << 31;
/// In the counts of a cell: nothing in it moves in this band, and its corners have half as many
/// words.
const STILL: u32 = 1 << 15;
const STILL_WORDS: usize = CORNER_WORDS / 2;
/// Close by, a rung stays for two bands if one would leave more than this part of its triangles.
const MANY: f32 = 0.6;
/// The area of so many together is about that of everything loose at last.
const FEWEST: f32 = 32.0;
/// Something is thin if it is loose when this part of the size of the whole is allowed.
const THIN: f32 = 0.05;
/// Things with fewer thin triangles than this part are drawn as cells only.
const FEW: f32 = 0.05;

/// The band in which an error is made: it is done when the band begins that has this number.
fn band(error: f32) -> i32 {
    ((error.max(1e-12).log2() * PER_DOUBLING).ceil() as i32 + METRE).max(0)
}

/// What a band allows as it begins, in metres.
pub(super) fn allows(band: i32) -> f32 {
    ((band - METRE) as f32 / PER_DOUBLING).exp2()
}

/// The rungs of a mesh, as the shaders read them. Addresses are places in these words.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Grains {
    pub words: Vec<u32>,
    /// Which words are addresses, so that several meshes can be put into one list.
    pub addresses: Vec<u32>,
    /// Where the first rungs of all pieces are, for whoever needs all triangles: addresses of the
    /// heads of cells.
    pub finest: Vec<u32>,
}

/// A mesh divided into what is thick and what is loose.
pub(super) struct Divided {
    /// For each triangle in the order of the parts, whether it is drawn as grains close by too.
    pub is_loose: Vec<bool>,
    pub grains: Grains,
}

/// A triangle on its own.
#[derive(Clone, Copy, Debug)]
struct Grain {
    at: [Vec3; 3],
    uv: [Vec2; 3],
    normal: [Vec3; 3],
    part: u32,
    piece: u32,
    area: f32,
    /// It may have holes in it, from its picture.
    has_holes: bool,
    /// It is of something closed that is drawn from both sides, so there is one behind it that is
    /// hidden now. Once they are on their own both would be seen, so each has half of the area.
    is_double: bool,
}

impl Grain {
    fn middle(&self) -> Vec3 {
        self.at.iter().sum::<Vec3>() / 3.0
    }

    fn across(&self) -> Vec3 {
        (self.at[1] - self.at[0]).cross(self.at[2] - self.at[0])
    }

    /// Its half on one side of a line from the longest edge to the corner across, which has this
    /// part of the area, and the other half.
    fn split(&self, part: f32) -> [Self; 2] {
        let long = |i: usize| self.at[i].distance_squared(self.at[(i + 1) % 3]);
        let first = (0..3).max_by(|a, b| long(*a).total_cmp(&long(*b)));
        let i = first.unwrap_or(0);
        let (a, b, c) = (i, (i + 1) % 3, (i + 2) % 3);
        let at = self.at[a].lerp(self.at[b], part);
        let uv = self.uv[a].lerp(self.uv[b], part);
        let normal = self.normal[a].lerp(self.normal[b], part);
        let one = Self {
            at: [self.at[a], at, self.at[c]],
            uv: [self.uv[a], uv, self.uv[c]],
            normal: [self.normal[a], normal, self.normal[c]],
            area: self.area * part,
            ..*self
        };
        let other = Self {
            at: [at, self.at[b], self.at[c]],
            uv: [uv, self.uv[b], self.uv[c]],
            normal: [normal, self.normal[b], self.normal[c]],
            area: self.area * (1.0 - part),
            ..*self
        };
        [one, other]
    }

    /// The same around its middle, with this much more area.
    fn grown(&self, much: f32) -> Self {
        let middle = self.middle();
        Self {
            at: self.at.map(|p| middle + (p - middle) * much.sqrt()),
            ..*self
        }
    }

    /// The same triangle beginning with another corner.
    fn turned(&self, by: usize) -> Self {
        let turn = |i: usize| (i + by) % 3;
        Self {
            at: [0, 1, 2].map(|i| self.at[turn(i)]),
            uv: [0, 1, 2].map(|i| self.uv[turn(i)]),
            normal: [0, 1, 2].map(|i| self.normal[turn(i)]),
            ..*self
        }
    }
}

/// Whether there is no hole at a place of a triangle, given as parts of its corners.
fn is_there(uv: [Vec2; 3], part: [f32; 3], (image, cut): (&Image, f32)) -> bool {
    let uv: Vec2 = (0..3).map(|i| uv[i] * part[i]).sum();
    let [width, height] = image.size;
    let x = (uv.x * width as f32).floor() as i64;
    let y = (uv.y * height as f32).floor() as i64;
    let [x, y] = [x.rem_euclid(width.into()), y.rem_euclid(height.into())];
    f32::from(image.pixels[y as usize * width as usize + x as usize][3]) >= cut * 255.0
}

/// How many places in a triangle are looked at for holes.
const HOLE_SAMPLES: usize = 96;

/// What is left of a grain with holes as a smaller one without: the same area, around the middle of
/// what is there, with the colour that is most like the mean. Far away the picture of a leaf is a
/// mean of leaf and hole, which is either all there or not there at all.
fn without_holes(grain: &Grain, (image, cut): (&Image, f32)) -> Grain {
    let size = Vec2::new(image.size[0] as f32, image.size[1] as f32);
    let pixel = |at: Vec2| {
        let [x, y] = [0, 1].map(|i| (at[i].floor() as i64).rem_euclid(size[i] as i64) as usize);
        image.pixels[y * image.size[0] as usize + x]
    };
    let least = (cut * 255.0).ceil() as u8;
    let mut there = Vec::new();
    // Spread evenly over the triangle.
    for i in 0..HOLE_SAMPLES {
        let a = (i as f32 + 0.5) / HOLE_SAMPLES as f32;
        let b = (i as f32 * 0.618_034).fract();
        let root = a.sqrt();
        let part = Vec3::new(1.0 - root, root * (1.0 - b), root * b);
        let uv: Vec2 = (0..3).map(|i| grain.uv[i] * part[i]).sum();
        let color = pixel(uv * size);
        if color[3] >= least {
            let light = Vec3::from([0, 1, 2].map(|i| f32::from(color[i])));
            there.push((part, uv, light));
        }
    }
    let count = there.len().max(1) as f32;
    let share = there.len() as f32 / HOLE_SAMPLES as f32;
    let part = there.iter().map(|t| t.0).sum::<Vec3>() / count;
    let light = there.iter().map(|t| t.2).sum::<Vec3>() / count;
    let own = grain.middle();
    let middle: Vec3 = if there.is_empty() {
        own
    } else {
        (0..3).map(|i| grain.at[i] * part[i]).sum()
    };
    // How many of the pixels around a place are there.
    let around = |uv: Vec2| {
        let ways = (-2..=2_i8).flat_map(|x| (-2..=2_i8).map(move |y| (x, y)));
        let ways = ways.map(|(x, y)| Vec2::new(f32::from(x), f32::from(y)));
        ways.filter(|way| pixel(uv * size + *way)[3] >= least)
            .count() as f32
    };
    let cost = there.iter().map(|(_, uv, color)| {
        let cost = color.distance(light) + (25.0 - around(*uv)) * 20.0;
        (cost, *uv)
    });
    let best = cost.min_by(|a, b| a.0.total_cmp(&b.0));
    let spot = best.map_or(grain.uv[0], |b| b.1);
    // About a pixel of the picture, so that no hole beside it is seen.
    let uv = [(-0.5, -0.5), (0.5, -0.5), (0.0, 0.5)].map(|(x, y)| spot + Vec2::new(x, y) / size);
    Grain {
        at: grain.at.map(|p| middle + (p - own) * share.sqrt()),
        uv,
        area: grain.area * share,
        has_holes: false,
        ..*grain
    }
}

/// A number from 0 to 1 that looks like chance and is the same on every computer.
fn chance(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B1) ^ 0x5bd1_e995;
    x = (x ^ (x >> 15)).wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35);
    ((x ^ (x >> 16)) >> 8) as f32 / (1 << 24) as f32
}

/// Two grains as one, with the area of both.
///
/// Chance decides which of them it is like, by their areas. So the leaves of a crown face the same
/// ways as before in the mean, and let as much light through from every side. A mean of both
/// would turn them all along the outside of the crown.
fn join(a: &Grain, b: &Grain, both_sides: bool, seed: u32) -> Grain {
    let area = a.area + b.area;
    let (like, other) = if chance(seed) * area < a.area {
        (a, b)
    } else {
        (b, a)
    };
    let (from, beside) = (like.middle(), other.middle());
    let middle = (from * like.area + beside * other.area) / area;
    // It grows along its two directions as much as both reach there together, so that two blades
    // of grass become a wider one and not a longer one.
    let long = {
        let edge = |i: usize| like.at[(i + 1) % 3] - like.at[i];
        let edges = [0, 1, 2].map(edge);
        let longest = edges
            .into_iter()
            .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
        longest.unwrap_or(Vec3::X).normalize_or(Vec3::X)
    };
    let up = like.across().normalize_or(Vec3::Y);
    let wide = up.cross(long);
    let spread = |grain: &Grain, axis: Vec3, from: Vec3| {
        let far = grain.at.map(|p| (p - from).dot(axis));
        let sum: f32 = far.iter().sum();
        // The second moment of a triangle.
        (far.iter().map(|f| f * f).sum::<f32>() + sum * sum) / 12.0
    };
    let grows = |axis: Vec3| {
        let own = spread(like, axis, from).max(1e-20);
        let both =
            spread(like, axis, middle) * like.area + spread(other, axis, middle) * other.area;
        (both / area / own).sqrt().clamp(0.5, 8.0)
    };
    let (mut x, mut y) = (grows(long), grows(wide));
    let whole = area / like.area.max(1e-20);
    let much = (whole / (x * y)).sqrt();
    // Never much longer than both reach, or grass would grow.
    let most = x.max(1.0) * 1.05;
    x = (x * much).min(most);
    y = whole / x;
    // Between two that are above each other it cannot be as spread out as both, and a crown would
    // shrink. So it stays a little on the side of the one that it is like.
    let own = |grain: &Grain, to: Vec3| {
        let ways = grain.at.map(|p| p - to);
        let sum: Vec3 = ways.iter().sum();
        (ways.iter().map(|w| w.length_squared()).sum::<f32>() + sum.length_squared()) / 12.0
    };
    let both = (own(like, middle) * like.area + own(other, middle) * other.area) / area;
    let grown = {
        let size = |axis| spread(like, axis, from);
        size(long) * x * x + size(wide) * y * y
    };
    let way = from - middle;
    let aside = (both - grown).max(0.0).sqrt().min(way.length());
    let middle = middle + way.normalize_or_zero() * aside;
    let place = |p: Vec3| {
        let way = p - from;
        let (along, beside) = (way.dot(long), way.dot(wide));
        middle + way + long * (along * (x - 1.0)) + wide * (beside * (y - 1.0))
    };
    // The light is that of both, or a crown would sparkle more and more.
    let other_normal = other.normal.iter().sum::<Vec3>() * other.area;
    let own_normal = like.normal.iter().sum::<Vec3>() * like.area;
    let turned = both_sides && other_normal.dot(own_normal) < 0.0;
    let other_normal = if turned { -other_normal } else { other_normal } / (3.0 * area);
    let normal = like.normal.map(|n| {
        let mean = n * (like.area / area) + other_normal;
        n.lerp(mean, SMOOTH).normalize_or(n)
    });
    Grain {
        at: like.at.map(place),
        normal,
        area,
        ..*like
    }
}

/// How much grains get the mean direction of those that they are made of, for the light.
const SMOOTH: f32 = 0.5;

/// Grains by the place of their middle.
struct Grid {
    size: f32,
    of: HashMap<[i32; 3], Vec<u32>>,
}

impl Grid {
    fn new(size: f32, all: impl Iterator<Item = (u32, Vec3)>) -> Self {
        let mut of: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (i, at) in all {
            of.entry(Self::key(size, at)).or_default().push(i);
        }
        Self { size, of }
    }

    fn key(size: f32, at: Vec3) -> [i32; 3] {
        (at / size).floor().to_array().map(|v| v as i32)
    }

    fn near(&self, at: Vec3, reach: i32, mut each: impl FnMut(u32)) {
        let [x, y, z] = Self::key(self.size, at);
        for dx in -reach..=reach {
            for dy in -reach..=reach {
                for dz in -reach..=reach {
                    if let Some(all) = self.of.get(&[x + dx, y + dy, z + dz]) {
                        all.iter().copied().for_each(&mut each);
                    }
                }
            }
        }
    }
}

/// What became of grains in a band: the first ones as they are, and others made of two.
struct Joined {
    all: Vec<Grain>,
    /// For each one after the first ones.
    made_of: Vec<[u32; 2]>,
    first: usize,
}

impl Joined {
    fn new(grains: Vec<Grain>, least: f32, parts: &[Part<'_>], seed: u32) -> (Self, Vec<u32>) {
        let mut joined = Self {
            first: grains.len(),
            all: grains,
            made_of: Vec::new(),
        };
        let mut left: Vec<u32> = (0..joined.first as u32).collect();
        // As far away as grains of this size are from each other in a thin crown.
        let reach = least.sqrt() * 2.0;
        for round in 0..6 {
            let small = |i: &u32| joined.all[*i as usize].area < least;
            let mut order: Vec<u32> = left.iter().copied().filter(small).collect();
            if order.is_empty() {
                break;
            }
            order.sort_by(|a, b| {
                let area = |i: &u32| joined.all[*i as usize].area;
                area(a).total_cmp(&area(b)).then(a.cmp(b))
            });
            let grid = Grid::new(
                reach,
                left.iter().map(|&i| (i, joined.all[i as usize].middle())),
            );
            let mut is_gone = vec![false; joined.all.len()];
            let mut new = Vec::new();
            for i in order {
                if is_gone[i as usize] {
                    continue;
                }
                let grain = joined.all[i as usize];
                let (middle, way) = (grain.middle(), grain.across().normalize_or_zero());
                let both_sides = parts[grain.part as usize].both_sides;
                let mut best: Option<(f32, u32)> = None;
                let mut look = |other: u32| {
                    let it = &joined.all[other as usize];
                    if other == i || is_gone[other as usize] || it.part != grain.part {
                        return;
                    }
                    let faces = way.dot(it.across().normalize_or_zero());
                    let faces = if both_sides { faces.abs() } else { faces };
                    // One that faces the other way is only for when nothing else is left.
                    let turned = (1.0 - faces) * if faces < 0.0 { 3.0 } else { 0.5 };
                    let far = middle.distance_squared(it.middle()) / (reach * reach);
                    let larger = (it.area / grain.area).log2().max(0.0) * 0.05;
                    let cost = far + turned + larger;
                    if best.is_none_or(|b| (cost, other) < b) {
                        best = Some((cost, other));
                    }
                };
                // Those that found nobody look further away.
                grid.near(middle, if round < 2 { 1 } else { 3 }, &mut look);
                let Some((_, other)) = best else { continue };
                is_gone[i as usize] = true;
                is_gone[other as usize] = true;
                let seed = seed ^ (i.wrapping_mul(31) + other);
                let one = join(&grain, &joined.all[other as usize], both_sides, seed);
                new.push((one, [i, other]));
            }
            if new.is_empty() && round > 0 {
                break;
            }
            left.retain(|i| !is_gone[*i as usize]);
            for (one, of) in new {
                left.push(joined.all.len() as u32);
                joined.all.push(one);
                joined.made_of.push(of);
            }
        }
        (joined, left)
    }

    /// Where each of the first ones begins and ends, while they get larger from one part of their
    /// area to the other.
    fn ways(&self, roots: &[u32], grown: [f32; 2]) -> impl Iterator<Item = [Grain; 2]> {
        let ends = self.ends(roots, grown[1]);
        let from = self.all.iter().map(move |from| from.grown(grown[0]));
        from.zip(ends).map(|(from, to)| [from, to])
    }

    /// Finds out where each of the first ones ends.
    fn ends(&self, roots: &[u32], grown: f32) -> Vec<Grain> {
        let mut ends = self.all[..self.first].to_vec();
        let mut open: Vec<(u32, Grain)> = (roots.iter())
            .map(|&root| (root, self.all[root as usize].grown(grown)))
            .collect();
        while let Some((i, goal)) = open.pop() {
            if let Some(of) = (i as usize).checked_sub(self.first) {
                let [a, b] = self.made_of[of];
                let (one, other) = (&self.all[a as usize], &self.all[b as usize]);
                let part = one.area / (one.area + other.area).max(1e-30);
                let far = |[p, q]: &[Grain; 2]| {
                    p.middle().distance_squared(one.middle()) * one.area
                        + q.middle().distance_squared(other.middle()) * other.area
                };
                let first = goal.split(part);
                let [q, p] = goal.split(1.0 - part);
                let second = [p, q];
                let [p, q] = if far(&first) <= far(&second) {
                    first
                } else {
                    second
                };
                open.extend([(a, p), (b, q)]);
            } else {
                // The way of turning it with the shortest ways.
                let from = &self.all[i as usize];
                let far = |goal: &Grain| -> f32 {
                    let pairs = goal.at.iter().zip(from.at);
                    pairs.map(|(a, b)| a.distance_squared(b)).sum()
                };
                let ways = [0, 1, 2].map(|by| goal.turned(by));
                let best = ways.into_iter().min_by(|a, b| far(a).total_cmp(&far(b)));
                ends[i as usize] = best.unwrap_or(goal);
            }
        }
        ends
    }
}

/// Pictures of a thing from several sides, that only tell where something is.
struct Map {
    center: Vec3,
    radius: f32,
    is_there: Vec<bool>,
}

/// Pixels along each side of a picture, and how many pictures there are.
const MAP_SIDE: usize = 160;
const MAP_WAYS: usize = 5;

impl Map {
    fn new(center: Vec3, radius: f32) -> Self {
        Self {
            center,
            radius,
            is_there: vec![false; MAP_SIDE * MAP_SIDE * MAP_WAYS],
        }
    }

    /// Adds a triangle, but for the places where there is a hole.
    fn add(&mut self, corners: [Vec3; 3], is_there: impl Fn([f32; 3]) -> bool) {
        for (i, map) in self
            .is_there
            .as_chunks_mut::<{ MAP_SIDE * MAP_SIDE }>()
            .0
            .iter_mut()
            .enumerate()
        {
            // Most are seen from the side, and some from above.
            let turn = i as f32 * 1.3;
            let (sin, cos) = turn.sin_cos();
            let up = if i % 2 == 0 { 0.15_f32 } else { 0.7 };
            let right = Vec3::new(cos, 0.0, sin);
            let ahead = Vec3::new(-sin * up.cos(), up.sin(), cos * up.cos());
            let above = ahead.cross(right);
            let scale = MAP_SIDE as f32 * 0.5 / self.radius;
            let [a, b, c] = corners.map(|p| {
                let way = (p - self.center) * scale;
                Vec2::new(way.dot(right), way.dot(above)) + MAP_SIDE as f32 * 0.5
            });
            let area = (b - a).perp_dot(c - a);
            if area == 0.0 {
                continue;
            }
            // Pixels are there if their middles are inside.
            let last = Vec2::splat(MAP_SIDE as f32);
            let low = (a.min(b).min(c) - 0.5).ceil().clamp(Vec2::ZERO, last);
            let high = (a.max(b).max(c) + 0.5).floor().clamp(Vec2::ZERO, last);
            for y in low.y as usize..high.y as usize {
                for x in low.x as usize..high.x as usize {
                    let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let part = [
                        (c - b).perp_dot(at - b) / area,
                        (a - c).perp_dot(at - c) / area,
                        (b - a).perp_dot(at - a) / area,
                    ];
                    let seen = &mut map[y * MAP_SIDE + x];
                    if !*seen && part.iter().all(|p| *p >= 0.0) && is_there(part) {
                        *seen = true;
                    }
                }
            }
        }
    }

    fn covered(&self) -> f32 {
        let count = self.is_there.iter().filter(|there| **there).count();
        count as f32 / self.is_there.len() as f32
    }
}

/// How wide each triangle's surroundings are, and which component it is in.
struct Widths {
    /// Whether there is another side behind it.
    is_closed: Vec<bool>,
    /// What is allowed when it is let loose.
    looses: Vec<f32>,
    component: Vec<u32>,
    /// The middle and the size of each component.
    components: Vec<(Vec3, f32)>,
}

fn root(of: &mut [u32], mut i: u32) -> u32 {
    while of[i as usize] != i {
        of[i as usize] = of[of[i as usize] as usize];
        i = of[i as usize];
    }
    i
}

impl Widths {
    fn new(at: &[Vec3], place_of: &[u32], triangles: &[([u32; 3], u32)], radius: f32) -> Self {
        let mut of: Vec<u32> = (0..at.len() as u32).collect();
        for (corners, _) in triangles {
            let [a, b, c] = corners.map(|i| place_of[i as usize]);
            for other in [b, c] {
                let (a, other) = (root(&mut of, a), root(&mut of, other));
                of[a.max(other) as usize] = a.min(other);
            }
        }
        let mut names = HashMap::new();
        let mut members: Vec<Vec<u32>> = Vec::new();
        let component: Vec<u32> = (0..)
            .zip(triangles)
            .map(|(i, (corners, _))| {
                let root = root(&mut of, place_of[corners[0] as usize]);
                let name = *names.entry(root).or_insert_with(|| {
                    members.push(Vec::new());
                    members.len() as u32 - 1
                });
                members[name as usize].push(i);
                name
            })
            .collect();
        let mut all = Self {
            is_closed: vec![true; triangles.len()],
            looses: vec![0.0; triangles.len()],
            component,
            components: Vec::with_capacity(members.len()),
        };
        for members in &members {
            let of = |i: u32| triangles[i as usize].0.map(|c| at[c as usize]);
            let (mut area, mut sum, mut whole) = (0.0, Vec3::ZERO, Vec3::ZERO);
            let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
            for &i in members {
                let [a, b, c] = of(i);
                let across = (b - a).cross(c - a) * 0.5;
                whole += across;
                area += across.length();
                sum += (a + b + c) / 3.0 * across.length();
                for p in [a, b, c] {
                    (low, high) = (low.min(p), high.max(p));
                }
            }
            let middle = if area > 0.0 {
                sum / area
            } else {
                low.midpoint(high)
            };
            let size = low.distance(high);
            all.components.push((middle, size));
            // A sheet has many edges with only one triangle. No ray finds another side of it.
            let mut edges: HashMap<[u32; 2], u32> = HashMap::new();
            for &i in members {
                let of = triangles[i as usize].0.map(|c| place_of[c as usize]);
                for (a, b) in [(of[0], of[1]), (of[1], of[2]), (of[2], of[0])] {
                    *edges.entry([a.min(b), a.max(b)]).or_default() += 1;
                }
            }
            let rim = edges.values().filter(|count| **count == 1).count();
            let is_sheet = rim * 8 > members.len();
            if size < radius * 0.12 || members.len() < 64 || is_sheet {
                // Along its longest way, a leaf is this wide. A closed one has two sides.
                let is_closed = whole.length() < area * 0.1;
                let wide = area / size.max(1e-12) / if is_closed { 2.0 } else { 1.0 };
                let looses = wide / if is_closed { TUBE } else { LEAF };
                for &i in members {
                    all.looses[i as usize] = looses;
                    all.is_closed[i as usize] = is_closed;
                }
            } else {
                all.measure(at, place_of, triangles, members, radius);
            }
        }
        all
    }

    /// Looks through a large component from each triangle to the other side.
    fn measure(
        &mut self,
        at: &[Vec3],
        place_of: &[u32],
        triangles: &[([u32; 3], u32)],
        members: &[u32],
        radius: f32,
    ) {
        let of = |i: u32| triangles[i as usize].0.map(|c| at[c as usize]);
        // Wider than this counts as thick.
        let most = radius * 0.1;
        let mean = members
            .iter()
            .map(|&i| of(i)[0].distance(of(i)[1]))
            .sum::<f32>();
        let size = (mean / members.len() as f32 * 2.0).max(most / 32.0);
        let mut grid: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for &i in members {
            let t = of(i);
            let [low, high] =
                [t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2])].map(|p| Grid::key(size, p));
            for x in low[0]..=high[0] {
                for y in low[1]..=high[1] {
                    for z in low[2]..=high[2] {
                        grid.entry([x, y, z]).or_default().push(i);
                    }
                }
            }
        }
        let mut sums: HashMap<u32, (f32, f32)> = HashMap::new();
        for &i in members {
            let [a, b, c] = of(i);
            let across = (b - a).cross(c - a);
            let Some(way) = across.try_normalize() else {
                continue;
            };
            let (from, way) = ((a + b + c) / 3.0, -way);
            let mut wide = most;
            let mut far = 0.0;
            while far < wide {
                let key = Grid::key(size, from + way * far);
                for &other in grid.get(&key).into_iter().flatten().filter(|o| **o != i) {
                    if let Some(far) = through(of(other), from, way) {
                        wide = wide.min(far);
                    }
                }
                far += size * 0.5;
            }
            for place in triangles[i as usize].0.map(|c| place_of[c as usize]) {
                let sum = sums.entry(place).or_default();
                sum.0 += wide;
                sum.1 += 1.0;
            }
        }
        // The mean around it, since a ray can miss by chance.
        for &i in members {
            let around = triangles[i as usize].0.map(|c| {
                let place = place_of[c as usize];
                sums.get(&place).map_or(most, |(sum, count)| sum / count)
            });
            let wide = around.iter().sum::<f32>() / 3.0;
            // Thick things stay together until nothing is left of them.
            self.looses[i as usize] = if wide < most * 0.9 {
                wide / TUBE
            } else {
                radius
            };
        }
    }
}

/// How far away a ray meets a triangle, from whichever side.
fn through([a, b, c]: [Vec3; 3], start: Vec3, ray: Vec3) -> Option<f32> {
    let (ab, ac) = (b - a, c - a);
    let over = ray.cross(ac);
    let facing = ab.dot(over);
    if facing.abs() < 1e-20 {
        return None;
    }
    let way = start - a;
    let u = way.dot(over) / facing;
    let across = way.cross(ab);
    let v = ray.dot(across) / facing;
    let far = ac.dot(across) / facing;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 1e-9).then_some(far)
}

/// A corner at the beginning and at the end of a band.
type Way = [(Vec3, Vec3, Vec2); 2];

/// A triangle of a rung.
struct Moving {
    corners: [Way; 3],
    part: u32,
}

/// Spreads 10 bits so that two others fit between each.
fn spread(value: u32) -> u32 {
    (0..10).fold(0, |all, bit| all | (value >> bit & 1) << (3 * bit))
}

fn pack_normal(n: Vec3) -> u32 {
    let n = n.normalize_or(Vec3::Y);
    let flat = Vec2::new(n.x, n.y) / (n.x.abs() + n.y.abs() + n.z.abs());
    let sign = |v: f32| if v >= 0.0 { 1.0 } else { -1.0 };
    let flat = if n.z >= 0.0 {
        flat
    } else {
        Vec2::new(
            (1.0 - flat.y.abs()) * sign(flat.x),
            (1.0 - flat.x.abs()) * sign(flat.y),
        )
    };
    let byte = |v: f32| u32::from((v * 127.0).round() as i8 as u8);
    byte(flat.x) | byte(flat.y) << 8
}

/// A decimal number of 16 bits, or the closest one that there is.
fn half(value: f32) -> u32 {
    let bits = value.to_bits();
    let sign = bits >> 16 & 0x8000;
    let value = value.abs();
    let own = if value >= 65504.0 || value.is_nan() {
        0x7bff
    } else if value < 6.1e-5 {
        (value * 16_777_216.0).round() as u32
    } else {
        // Rounding may carry into the exponent, which is right.
        ((value.to_bits() + 0x1000) >> 13) - (112 << 10)
    };
    sign | own.min(0x7bff)
}

/// How many triangles a cell with these counts has.
fn count_of(counts: u32) -> usize {
    (counts & (STILL - 1)) as usize
}

/// How many words each of its corners has.
fn size_of_corner(counts: u32) -> usize {
    if counts & STILL == 0 {
        CORNER_WORDS
    } else {
        STILL_WORDS
    }
}

impl Grains {
    /// Adds the triangles of a band as cells, by the piece. Returns where the heads of the cells of
    /// each piece are and how many. All of them stand together, so the whole band is a range too.
    fn add<T: Copy>(
        &mut self,
        pieces: &[Vec<T>],
        error: f32,
        moving: impl Fn(T) -> Moving,
    ) -> Vec<[u32; 2]> {
        let first = self.words.len();
        let mut groups: Vec<Vec<T>> = Vec::new();
        let ranges = pieces.iter().map(|triangles| {
            let before = groups.len();
            // Neighbours in space are neighbours in the list, and each cell has one material.
            let middles = triangles.iter().map(|t| {
                let Moving { corners, part } = moving(*t);
                let middle = corners.iter().map(|c| c[0].0).sum::<Vec3>() / 3.0;
                // Those that stay as they are take less room by themselves.
                let moves = corners.iter().any(|[now, then]| now != then);
                (*t, middle, (part, moves))
            });
            let mut middles: Vec<_> = middles.collect();
            let (low, high) = middles
                .iter()
                .map(|m| m.1)
                .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), p| {
                    (low.min(p), high.max(p))
                });
            let scale = 1023.0 / (high - low).max_element().max(1e-30);
            middles.sort_by_cached_key(|(_, middle, part)| {
                let [x, y, z] = ((middle - low) * scale)
                    .to_array()
                    .map(|v| spread(v as u32));
                (*part, x | y << 1 | z << 2)
            });
            for part in middles.chunk_by(|a, b| a.2 == b.2) {
                let cells = part.chunks(CELL_TRIANGLES);
                groups.extend(cells.map(|cell| cell.iter().map(|t| t.0).collect::<Vec<T>>()));
            }
            let head = first + before * CELL_WORDS;
            [head as u32, (groups.len() - before) as u32]
        });
        let ranges = ranges.collect();
        self.words.resize(first + groups.len() * CELL_WORDS, 0);
        for (i, group) in groups.iter().enumerate() {
            let triangles: Vec<Moving> = group.iter().map(|t| moving(*t)).collect();
            self.cell(first + i * CELL_WORDS, error, &triangles);
        }
        ranges
    }

    fn cell(&mut self, head: usize, error: f32, triangles: &[Moving]) {
        let is_still = (triangles.iter().flat_map(|t| &t.corners)).all(|[now, then]| now == then);
        let size = if is_still { STILL_WORDS } else { CORNER_WORDS };
        let places = || {
            let corners = triangles.iter().flat_map(|t| t.corners);
            corners.flat_map(|c| [c[0].0, c[1].0])
        };
        let low = places().fold(Vec3::INFINITY, Vec3::min);
        let high = places().fold(Vec3::NEG_INFINITY, Vec3::max);
        let middle = low.midpoint(high);
        let radius = places().map(|p| p.distance(middle)).fold(0.0, f32::max);
        // Places are whole numbers of steps of a power of two, counted from the middle of the mesh,
        // so neighbours round alike.
        let step = ((high - low).max_element().max(1e-9) / 65000.0)
            .log2()
            .ceil()
            .exp2();
        let origin = (low / step).floor() * step;
        let mut known: HashMap<[u32; CORNER_WORDS], u32> = HashMap::new();
        let data = self.words.len();
        let mut list = Vec::with_capacity(triangles.len());
        for triangle in triangles {
            let corners = triangle.corners.map(|[now, then]| {
                let place = |p: Vec3| {
                    let p = ((p - origin) / step)
                        .round()
                        .clamp(Vec3::ZERO, Vec3::splat(65535.0));
                    p.to_array().map(|v| v as u32)
                };
                let ([a, b, c], [d, e, f]) = (place(now.0), place(then.0));
                let uv = |uv: Vec2| half(uv.x) | half(uv.y) << 16;
                let key = if is_still {
                    let rest = c | pack_normal(now.1) << 16;
                    [a | b << 16, rest, uv(now.2), 0, 0, 0]
                } else {
                    [
                        a | b << 16,
                        c | d << 16,
                        e | f << 16,
                        pack_normal(now.1) | pack_normal(then.1) << 16,
                        uv(now.2),
                        uv(then.2),
                    ]
                };
                *known.entry(key).or_insert_with(|| {
                    self.words.extend(&key[..size]);
                    ((self.words.len() - data) / size) as u32 - 1
                })
            });
            // A texture that is far away in the picture cannot be mixed: it is changed on the way.
            let far = |[now, then]: &Way| now.2.distance_squared(then.2);
            let jumps = triangle.corners.iter().map(far).fold(0.0, f32::max) > 0.15 * 0.15;
            let [a, b, c] = corners;
            list.push(a | b << 10 | c << 20 | u32::from(jumps) << 30);
        }
        let indices = self.words.len();
        self.words.extend(&list);
        let still = if is_still { STILL } else { 0 };
        let counts = triangles.len() as u32 | still | triangles[0].part << 16;
        let words = [
            middle.x.to_bits(),
            middle.y.to_bits(),
            middle.z.to_bits(),
            (radius * 1.0001).to_bits(),
            origin.x.to_bits(),
            origin.y.to_bits(),
            origin.z.to_bits(),
            step.to_bits(),
            data as u32,
            indices as u32,
            counts,
            error.to_bits(),
        ];
        self.words[head..head + CELL_WORDS].copy_from_slice(&words);
        self.addresses.extend([head as u32 + 8, head as u32 + 9]);
    }

    /// The corners and the part of all triangles of a cell, as they are when its band begins.
    fn triangles_of(&self, head: usize) -> impl Iterator<Item = ([Vec3; 3], u32)> {
        let number = |i: usize| f32::from_bits(self.words[head + i]);
        let origin = Vec3::new(number(4), number(5), number(6));
        let step = number(7);
        let [data, indices, counts] = [8, 9, 10].map(|i| self.words[head + i]);
        let list = &self.words[indices as usize..][..count_of(counts)];
        let size = size_of_corner(counts);
        list.iter().map(move |word| {
            let corners = [0, 10, 20].map(|by| {
                let at = data as usize + (word >> by & 1023) as usize * size;
                let [a, b] = [self.words[at], self.words[at + 1]];
                let place = [a & 0xffff, a >> 16, b & 0xffff].map(|v| v as f32);
                origin + Vec3::from(place) * step
            });
            (corners, counts >> 16)
        })
    }

    /// The triangles of some of the finest cells, if this is true for their balls.
    pub fn near(
        &self,
        of: std::ops::Range<usize>,
        is_near: impl Fn(Vec3, f32) -> bool,
    ) -> impl Iterator<Item = [Vec3; 3]> {
        let near = self.finest[of].iter().filter(move |head| {
            let number = |i: usize| f32::from_bits(self.words[**head as usize + i]);
            is_near(Vec3::new(number(0), number(1), number(2)), number(3))
        });
        near.flat_map(|head| self.triangles_of(*head as usize).map(|t| t.0))
    }

    /// Puts another mesh behind this one. Returns the address of its head.
    pub fn append(&mut self, other: Self) -> u32 {
        if self.words.is_empty() {
            // Large ones do not have to be there twice.
            *self = other;
            return 0;
        }
        let first = self.words.len() as u32;
        self.words.reserve_exact(other.words.len());
        self.words.extend(other.words);
        for address in &other.addresses {
            self.words[(address + first) as usize] += first;
        }
        self.finest.extend(other.finest.iter().map(|a| a + first));
        first
    }

    /// Whether everything leads to something that is there. `parts` is how many the mesh has.
    pub fn is_sound(&self, parts: u32) -> bool {
        if self.words.is_empty() {
            return self.addresses.is_empty() && self.finest.is_empty();
        }
        let words = &self.words;
        let range = |first: u32, count: u32, size: usize| {
            let end = (count as usize).checked_mul(size)?;
            words.get(first as usize..(first as usize).checked_add(end)?)
        };
        let cell_is_sound = |head: usize| {
            let [data, indices, counts] = [8, 9, 10].map(|i| words[head + i]);
            let corners = indices.wrapping_sub(data) / size_of_corner(counts) as u32;
            let list = range(indices, count_of(counts) as u32, 1);
            data <= indices
                && counts >> 16 < parts
                && count_of(counts) <= CELL_TRIANGLES
                && list.is_some_and(|list| {
                    let corner =
                        |word: &u32| [0, 10, 20].iter().all(|by| word >> by & 1023 < corners);
                    list.iter().all(corner)
                })
        };
        let Some(&[pieces, bands, piece_bands, _, _, tables, _, _]) =
            words.first_chunk::<HEAD_WORDS>()
        else {
            return false;
        };
        let rungs = u64::from(bands) + u64::from(pieces) * u64::from(piece_bands);
        let is_small = bands > 0 && piece_bands > 0 && rungs < words.len() as u64;
        let Some(tables) = is_small.then(|| range(tables, rungs as u32, 2)).flatten() else {
            return false;
        };
        let all = tables.as_chunks::<2>().0.iter();
        let rung_is_sound = |[first, count]: &[u32; 2]| {
            let count = count & (LONG - 1);
            let heads = range(*first, count, CELL_WORDS);
            heads.is_some()
                && (0..count as usize).all(|i| cell_is_sound(*first as usize + i * CELL_WORDS))
        };
        let is_head =
            |head: &u32| range(*head, 1, CELL_WORDS).is_some() && cell_is_sound(*head as usize);
        all.clone().all(rung_is_sound)
            && self.finest.iter().all(is_head)
            && self.addresses.iter().all(|a| (*a as usize) < words.len())
    }

    /// The bands from which on a mesh is drawn as a whole, and at which its pieces end.
    pub fn bands(&self) -> [f32; 2] {
        let word = |i: usize| self.words.get(i).map_or(0.0, |w| *w as f32);
        [word(4), word(3) + word(2)]
    }
}

/// Divides a mesh and makes its rungs, or returns nothing if too little of it is thin. The steps are
/// changed so that each ends with a band. `center` and `radius` are those of the mesh.
pub(super) fn divide(
    vertices: &[Vertex],
    parts: &[Part<'_>],
    steps: &mut Steps,
    (center, radius): (Vec3, f32),
) -> Option<Divided> {
    let at: Vec<Vec3> = vertices.iter().map(|v| v.position.into()).collect();
    let mut known = HashMap::with_capacity(at.len());
    let place_of: Vec<u32> = at
        .iter()
        .map(|p| {
            let next = known.len() as u32;
            let key = p.to_array().map(|v| (v + 0.0).to_bits());
            *known.entry(key).or_insert(next)
        })
        .collect();
    drop(known);
    let triangles: Vec<([u32; 3], u32)> = (0..)
        .zip(parts)
        .flat_map(|(part, of)| {
            let all = of.indices.as_chunks::<3>().0.iter();
            all.map(move |corners| (*corners, part))
        })
        .collect();
    let widths = Widths::new(&at, &place_of, &triangles, radius);

    // Far away begins at the band that is allowed there, and a picture with half as many lines
    // needs no other rungs.
    let far = band(HALF_PIXEL * radius * FAR);
    let last_piece = far + PER_DOUBLING as i32;
    let first_band = band(radius * 2e-4);
    let last_band = band(radius);
    let looses: Vec<i32> = (widths.looses.iter())
        .map(|looses| band(*looses).max(first_band + 1))
        .collect();
    let size = radius * 0.3;
    let is_loose: Vec<bool> = (0..triangles.len())
        .map(|i| {
            let (_, extent) = widths.components[widths.component[i] as usize];
            extent < size || looses[i] <= last_piece
        })
        .collect();
    // Also what is loose only from far away on needs rungs for there.
    let thin = widths.looses.iter().filter(|w| **w <= radius * THIN);
    let count = thin.count();
    if (count as f32) < triangles.len() as f32 * FEW || radius <= 0.0 {
        return None;
    }

    // Each step ends with a band, and the first band has everything before it.
    for error in steps.errors.iter_mut().chain(&mut steps.ends) {
        if error.is_finite() && *error >= 0.0 {
            *error = allows(band(*error).max(first_band + 1));
        }
    }
    let mut now: Vec<u32> = (0..vertices.len() as u32).collect();
    // Within a band there is only one step.
    for corner in 0..vertices.len() {
        let error = steps.errors[corner];
        let mut to = steps.parents[corner];
        while error.is_finite() && steps.errors[to as usize] <= error {
            to = steps.parents[to as usize];
        }
        steps.parents[corner] = to;
    }

    // Parts of components of the size of a piece go where their middle is.
    let grid = ((count as f32 / 1500.0).cbrt().ceil()).clamp(1.0, 7.0);
    let side = radius * 2.0 / grid;
    let mut pieces: HashMap<[i32; 3], u32> = HashMap::new();
    let piece_of: Vec<u32> = (0..triangles.len())
        .map(|i| {
            if !is_loose[i] {
                return u32::MAX;
            }
            let (middle, extent) = widths.components[widths.component[i] as usize];
            let middle = if extent < side {
                middle
            } else {
                triangles[i].0.iter().map(|c| at[*c as usize]).sum::<Vec3>() / 3.0
            };
            let key = Grid::key(side, middle - center + Vec3::splat(radius * 1.0001));
            let next = pieces.len() as u32;
            *pieces.entry(key).or_insert(next)
        })
        .collect();
    let piece_count = pieces.len();

    let bands = (last_band - first_band + 1) as usize;
    let piece_bands = (last_piece - first_band + 1) as usize;
    let mut all = Grains::default();
    let tables = HEAD_WORDS + piece_count * 4;
    all.words
        .resize(tables + (bands + piece_count * piece_bands) * 2, 0);
    let head = [
        piece_count as u32,
        bands as u32,
        piece_bands as u32,
        first_band as u32,
        far as u32,
        tables as u32,
        METRE as u32,
        parts.len() as u32,
    ];
    all.words[..HEAD_WORDS].copy_from_slice(&head);
    all.addresses.push(5);
    let mut balls = vec![(Vec3::INFINITY, Vec3::NEG_INFINITY); piece_count];

    // Triangles that still hold together, and those that do not.
    let mut held: Vec<u32> = (0..triangles.len() as u32)
        .filter(|i| steps.ends[*i as usize] > 0.0)
        .collect();
    let mut grains: Vec<Grain> = Vec::new();
    let mut next = now.clone();
    // How much of the picture the whole covers, and how much larger grains are for that.
    let mut wanted: Option<f32> = None;
    let mut grown = 1.0_f32;
    let mut k = first_band;
    while k <= last_band {
        let is_last = k == last_band;
        held.retain(|&i| {
            let i = i as usize;
            if k > first_band && steps.ends[i] <= allows(k) {
                return false;
            }
            if looses[i] > k {
                return true;
            }
            // It is let loose now.
            let (corners, part) = triangles[i];
            let corners = corners.map(|c| &vertices[now[c as usize] as usize]);
            let mut grain = Grain {
                at: corners.map(|v| v.position.into()),
                uv: corners.map(|v| v.uv.into()),
                normal: corners.map(|v| v.normal.into()),
                part,
                piece: piece_of[i],
                area: 0.0,
                has_holes: parts[part as usize].opacity.is_some(),
                is_double: parts[part as usize].both_sides && widths.is_closed[i],
            };
            grain.area = grain.across().length() * 0.5;
            if grain.area > 0.0 {
                grains.push(grain);
            }
            false
        });
        let in_pieces = k <= last_piece;
        // Thick things are in cells close by, and there each band is a step of its own.
        let stays = (held.iter()).filter(|i| steps.ends[**i as usize] > allows(k + 1));
        let is_long =
            k + 2 <= far && stays.count() as f32 > (held.len() + grains.len()) as f32 * MANY;
        let long = if is_long { 2 } else { 1 };
        let then = allows(k + long);
        for corner in &mut next {
            while steps.errors[*corner as usize] <= then {
                *corner = steps.parents[*corner as usize];
            }
        }
        // What is very small in the picture still needs a few, or its shape would be chance.
        let sum: f32 = grains.iter().map(|g| g.area).sum();
        let least = (then * then * LEAST).min(sum / FEWEST);
        let seed = k as u32;
        // Each piece on its own, as long as there are pieces: that needs less memory at a time.
        let mut loose: Vec<[Grain; 2]> = Vec::with_capacity(grains.len());
        let mut after = Vec::new();
        let mut waiting = Vec::new();
        let is_far = k + long > far;
        grains.sort_by_key(|g| if in_pieces { g.piece } else { 0 });
        for own in grains.chunk_by(|a, b| !in_pieces || a.piece == b.piece) {
            // Those with holes or another side lose them first, and are joined from the next band on.
            let mut whole = Vec::with_capacity(own.len());
            for grain in own {
                if grain.area >= least || !(grain.has_holes || grain.is_double) {
                    whole.push(*grain);
                    continue;
                }
                let opacity = parts[grain.part as usize].opacity;
                let mut left = match opacity.filter(|_| grain.has_holes) {
                    Some(opacity) => without_holes(grain, opacity),
                    None => *grain,
                };
                if grain.is_double {
                    left = left.grown(0.5);
                    left.area *= 0.5;
                    left.is_double = false;
                }
                loose.push([*grain, left]);
                after.extend((left.area > 0.0).then_some(left));
            }
            let (joined, roots) = Joined::new(whole, least, parts, seed);
            after.extend(roots.iter().map(|i| joined.all[*i as usize]));
            if is_far {
                waiting.push((joined, roots));
            } else {
                loose.extend(joined.ways(&roots, [1.0; 2]));
            }
        }
        grains = after;
        if is_far {
            // The same part of the picture has to be covered as by the plant with all its leaves. A
            // few large ones hide each other less than many small ones do.
            let stays = held.iter().filter(|i| steps.ends[**i as usize] > then);
            let held: Vec<_> = stays
                .map(|i| {
                    let (corners, part) = triangles[*i as usize];
                    (corners.map(|c| next[c as usize] as usize), part)
                })
                .collect();
            let covered = |grown: f32| {
                let mut map = Map::new(center, radius);
                for (corners, part) in &held {
                    let uv = corners.map(|c| Vec2::from(vertices[c].uv));
                    let opacity = parts[*part as usize].opacity;
                    map.add(corners.map(|c| at[c]), |part| {
                        opacity.is_none_or(|opacity| is_there(uv, part, opacity))
                    });
                }
                for grain in &grains {
                    let opacity = parts[grain.part as usize].opacity;
                    let opacity = opacity.filter(|_| grain.has_holes);
                    map.add(grain.grown(grown).at, |part| {
                        opacity.is_none_or(|opacity| is_there(grain.uv, part, opacity))
                    });
                }
                map.covered()
            };
            let mut then = grown;
            match wanted {
                None => wanted = Some(covered(1.0)),
                Some(wanted) => {
                    for _ in 0..3 {
                        let much = wanted / covered(then).max(1e-9);
                        // What is hidden behind others does not count, so it takes a few steps.
                        then = (then * much.powf(1.3)).clamp(0.5, 1.5);
                    }
                }
            }
            for [from, to] in &mut loose {
                (*from, *to) = (from.grown(grown), to.grown(then));
            }
            for (joined, roots) in waiting {
                loose.extend(joined.ways(&roots, [grown, then]));
            }
            grown = then;
        }

        // All that there is in this band, by the piece, and at last what is thick.
        #[derive(Clone, Copy)]
        enum Item {
            Held(u32),
            Loose(u32),
        }
        let mut items = vec![Vec::new(); piece_count + 1];
        let place = |piece: u32| {
            if in_pieces {
                (piece as usize).min(piece_count)
            } else {
                piece_count
            }
        };
        for &i in &held {
            if is_loose[i as usize] || k >= far {
                items[place(piece_of[i as usize])].push(Item::Held(i));
            }
        }
        for (i, [grain, _]) in (0..).zip(&loose) {
            items[place(grain.piece)].push(Item::Loose(i));
        }
        let moving = |item: Item| {
            let mut moving = match item {
                Item::Held(i) => {
                    let (corners, part) = triangles[i as usize];
                    let corners = corners.map(|corner| {
                        [&now, &next].map(|list| {
                            let vertex = &vertices[list[corner as usize] as usize];
                            (
                                vertex.position.into(),
                                vertex.normal.into(),
                                vertex.uv.into(),
                            )
                        })
                    });
                    Moving { corners, part }
                }
                Item::Loose(i) => {
                    let ways = loose[i as usize];
                    let corners = [0, 1, 2].map(|i| ways.map(|g| (g.at[i], g.normal[i], g.uv[i])));
                    let part = ways[0].part;
                    Moving { corners, part }
                }
            };
            if is_last {
                // It is a point in the picture now, and goes together to nothing.
                for corner in &mut moving.corners {
                    corner[1].0 = center;
                }
            }
            moving
        };
        let first = all.words.len() as u32;
        let ranges = all.add(&items, allows(k) / radius, moving);
        let mut set = |table: usize, [head, count]: [u32; 2]| {
            // Both bands of a long rung lead to the same cells, and tell which half they are.
            for half in 0..long as u32 {
                let table = table + half as usize * 2;
                all.words[table] = head;
                all.words[table + 1] = if long == 1 {
                    count
                } else {
                    count | LONG | (half * SECOND)
                };
                all.addresses.push(table as u32);
            }
        };
        let row = (k - first_band) as usize;
        set(tables + row * 2, [first, ranges.iter().map(|r| r[1]).sum()]);
        if in_pieces {
            for (piece, range) in ranges[..piece_count].iter().enumerate() {
                set(tables + (bands + piece * piece_bands + row) * 2, *range);
            }
        }
        if k == first_band {
            let heads = ranges
                .iter()
                .flat_map(|[first, count]| (0..*count).map(move |i| first + i * CELL_WORDS as u32));
            all.finest.extend(heads);
        }
        if in_pieces {
            for (piece, range) in ranges[..piece_count].iter().enumerate() {
                for i in 0..range[1] as usize {
                    let head = range[0] as usize + i * CELL_WORDS;
                    let ball = [0, 1, 2, 3].map(|i| f32::from_bits(all.words[head + i]));
                    let middle = Vec3::new(ball[0], ball[1], ball[2]);
                    let (low, high) = &mut balls[piece];
                    *low = low.min(middle - ball[3]);
                    *high = high.max(middle + ball[3]);
                }
            }
        }
        now.clone_from(&next);
        k += long;
    }
    for (i, (low, high)) in balls.into_iter().enumerate() {
        let middle = low.midpoint(high);
        // A ball around the box would be larger than what is there, so the box only finds the
        // middle and half of its longest side the size.
        let radius = (high - low).max_element() * 0.6;
        let ball = [middle.x, middle.y, middle.z, radius].map(f32::to_bits);
        all.words[HEAD_WORDS + i * 4..][..4].copy_from_slice(&ball);
    }
    Some(Divided {
        is_loose,
        grains: all,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unhalf(bits: u32) -> f32 {
        let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
        let (exponent, rest) = (bits >> 10 & 31, (bits & 1023) as f32);
        sign * if exponent == 0 {
            rest / 16_777_216.0
        } else {
            (1.0 + rest / 1024.0) * (exponent as f32 - 15.0).exp2()
        }
    }

    /// A plant: many small leaves of two triangles around the origin, all facing other ways, on
    /// thin twigs.
    fn plant(count: u32) -> (Vec<Vertex>, [Vec<u32>; 2]) {
        let (mut vertices, mut parts) = (Vec::new(), [Vec::new(), Vec::new()]);
        for i in 0..count {
            let roll = |n: u32| chance(i * 7 + n) * 2.0 - 1.0;
            let middle = Vec3::new(roll(0), roll(1), roll(2)) * 2.0;
            let long = Vec3::new(roll(3), roll(4), roll(5)).normalize_or(Vec3::X);
            let wide = long.any_orthonormal_vector();
            let is_twig = i % 5 == 0;
            let (long, wide) = if is_twig {
                (long * 0.2, wide * 0.004)
            } else {
                (long * 0.08, wide * 0.05)
            };
            let first = vertices.len() as u32;
            for (a, b) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                vertices.push(Vertex {
                    position: (middle + long * a + wide * b).into(),
                    normal: long.cross(wide).normalize().into(),
                    uv: [a + 0.5, b + 0.5],
                });
            }
            let corners = [0, 1, 2, 0, 2, 3].map(|c| first + c);
            parts[usize::from(is_twig)].extend(corners);
        }
        (vertices, parts)
    }

    fn ready(count: u32) -> Grains {
        let (vertices, parts) = plant(count);
        let parts = parts.each_ref().map(|indices| Part {
            indices,
            has_texture: false,
            both_sides: true,
            opacity: None,
        });
        let mut steps = super::super::detail::steps(&vertices, &parts);
        let ball = (Vec3::ZERO, 12.0_f32.sqrt() * 1.05);
        let divided = divide(&vertices, &parts, &mut steps, ball).unwrap();
        assert!(divided.is_loose.iter().all(|l| *l));
        divided.grains
    }

    type Triangle = [Vec3; 3];

    /// The triangles of a rung at its beginning and at its end.
    fn rung(all: &Grains, table: usize) -> [Vec<Triangle>; 2] {
        let mut both = [Vec::new(), Vec::new()];
        let [first, count] = [
            all.words[table] as usize,
            (all.words[table + 1] & (LONG - 1)) as usize,
        ];
        for head in (0..count).map(|i| first + i * CELL_WORDS) {
            let number = |i: usize| f32::from_bits(all.words[head + i]);
            let origin = Vec3::new(number(4), number(5), number(6));
            let [data, indices, counts] = [8, 9, 10].map(|i| all.words[head + i] as usize);
            let size = size_of_corner(counts as u32);
            for word in &all.words[indices..][..count_of(counts as u32)] {
                let corners = [0, 10, 20].map(|by| {
                    let at = data + (word >> by & 1023) as usize * size;
                    let [mut a, mut b, mut c] = [0, 1, 2].map(|i| all.words[at + i]);
                    if size == STILL_WORDS {
                        [a, b, c] = [a, b & 0xffff | a << 16, a >> 16 | b << 16];
                    }
                    let place = |v: [u32; 3]| origin + Vec3::from(v.map(|v| v as f32)) * number(7);
                    [
                        place([a & 0xffff, a >> 16, b & 0xffff]),
                        place([b >> 16, c & 0xffff, c >> 16]),
                    ]
                });
                both[0].push(corners.map(|c| c[0]));
                both[1].push(corners.map(|c| c[1]));
            }
        }
        both
    }

    /// The area, and the sums of the places and of their squares, all weighted with it.
    fn sums(triangles: &[Triangle]) -> [f32; 3] {
        let mut sums = [0.0; 3];
        for t in triangles {
            let area = (t[1] - t[0]).cross(t[2] - t[0]).length() * 0.5;
            let middle = t.iter().sum::<Vec3>() / 3.0;
            sums[0] += area;
            sums[1] += area * (middle.x + 3.0);
            // As much as it is spread out, with its own size.
            let corners: f32 = t.iter().map(|p| p.length_squared()).sum();
            sums[2] += area * (corners + 9.0 * middle.length_squared()) / 12.0;
        }
        sums
    }

    fn is_close(a: [f32; 3], b: [f32; 3], part: f32) -> bool {
        a.iter()
            .zip(b)
            .all(|(a, b)| (a - b).abs() <= part * a.abs())
    }

    #[test]
    fn a_crown_stays_as_dense_until_it_is_a_point() {
        let all = ready(6000);
        assert!(all.is_sound(2));
        let [bands, tables] = [1, 5].map(|i| all.words[i] as usize);
        let whole = sums(&rung(&all, tables)[0]);
        let mut before: Option<[f32; 3]> = None;
        let mut counts = Vec::new();
        for band in 0..bands {
            if all.words[tables + band * 2 + 1] & SECOND != 0 {
                continue;
            }
            let [now, then] = rung(&all, tables + band * 2);
            counts.push(now.len());
            let sum = sums(&now);
            let few = 0.8 / (now.len() as f32).sqrt();
            // No area is lost, and it stays where it was, but for a few large ones at last.
            assert!(
                is_close(whole, sum, 0.02 + few),
                "{band}: {whole:?} {sum:?}"
            );
            if let Some(before) = before {
                // Each rung goes on where the one before has ended.
                assert!(
                    is_close(before, sum, 0.02),
                    "{band}: {before:?} and {sum:?}"
                );
            }
            before = Some(sums(&then));
        }
        assert!(counts.is_sorted_by(|a, b| a >= b), "{counts:?}");
        assert!(
            counts[0] == 12_000 && counts.last() < Some(&100),
            "{counts:?}"
        );
        // At last there is nothing.
        assert!(before.is_some_and(|sums| sums[0] < 1e-3), "{before:?}");
    }

    #[test]
    fn pieces_are_the_same_as_the_whole() {
        let all = ready(6000);
        let [pieces, bands, piece_bands, _, _, tables] =
            [0, 1, 2, 3, 4, 5].map(|i| all.words[i] as usize);
        assert!(pieces > 3, "{pieces}");
        for band in 0..piece_bands {
            let whole = rung(&all, tables + band * 2);
            let mut sum = [Vec::new(), Vec::new()];
            for piece in 0..pieces {
                let part = rung(&all, tables + (bands + piece * piece_bands + band) * 2);
                for (sum, part) in sum.iter_mut().zip(part) {
                    sum.extend(part);
                }
            }
            assert!(whole == sum, "band {band}");
        }
    }

    #[test]
    fn grass_gets_wider_and_not_longer() {
        let blade = |x: f32| {
            let at = [
                Vec3::new(x, 0.0, 0.0),
                Vec3::new(x + 0.01, 0.0, 0.0),
                Vec3::new(x, 0.4, 0.0),
            ];
            let mut grain = Grain {
                at,
                uv: [Vec2::ZERO; 3],
                normal: [Vec3::Z; 3],
                part: 0,
                piece: 0,
                area: 0.0,
                has_holes: false,
                is_double: false,
            };
            grain.area = grain.across().length() * 0.5;
            grain
        };
        let mut one = blade(0.0);
        for i in 1..16_u8 {
            one = join(&one, &blade(f32::from(i) * 0.02), true, u32::from(i));
        }
        let high = |g: &Grain| {
            let y = g.at.map(|p| p.y);
            y.into_iter().fold(0.0, f32::max) - y.into_iter().fold(f32::MAX, f32::min)
        };
        assert!(high(&one) < 0.65, "{one:?}");
        assert!((one.area / blade(0.0).area - 16.0).abs() < 0.01);
        assert!((one.across().length() * 0.5 / one.area - 1.0).abs() < 0.01);
    }

    #[test]
    fn halves_are_the_whole() {
        let at = [Vec3::ZERO, Vec3::X * 3.0, Vec3::new(1.0, 2.0, 0.5)];
        let mut grain = Grain {
            at,
            uv: [Vec2::ZERO, Vec2::X, Vec2::Y],
            normal: [Vec3::Z; 3],
            part: 0,
            piece: 0,
            area: 0.0,
            has_holes: false,
            is_double: false,
        };
        grain.area = grain.across().length() * 0.5;
        let [a, b] = grain.split(0.3);
        for (part, share) in [(a, 0.3), (b, 0.7)] {
            let area = part.across().length() * 0.5;
            assert!((area - grain.area * share).abs() < 1e-5);
            assert!((part.area - area).abs() < 1e-5);
            assert!(part.across().dot(grain.across()) > 0.0);
        }
    }

    #[test]
    fn what_has_holes_becomes_as_large_as_what_is_there() {
        // Only the right half of the picture is there, green above and red below.
        let pixels = (0..64 * 64).map(|i| {
            let green = if i / 64 < 32 { 200 } else { 0 };
            [200 - green, green, 0, if i % 64 >= 32 { 255 } else { 0 }]
        });
        let image = Image {
            size: [64, 64],
            pixels: pixels.collect(),
            kind: crate::ImageKind::Color,
        };
        let corners = [Vec2::ZERO, Vec2::X, Vec2::Y];
        let card = Grain {
            at: corners.map(|c| c.extend(0.0)),
            uv: corners,
            normal: [Vec3::Z; 3],
            part: 0,
            piece: 0,
            area: 0.5,
            has_holes: true,
            is_double: false,
        };
        let left = without_holes(&card, (&image, 0.5));
        assert!((left.area - 0.125).abs() < 0.01, "{left:?}");
        assert!((left.across().length() * 0.5 - left.area).abs() < 1e-3);
        let middle = left.middle().distance(Vec3::new(2.0 / 3.0, 1.0 / 6.0, 0.0));
        assert!(middle < 0.03, "{left:?}");
        // Its colour is from the green part, which is all of it.
        for uv in left.uv {
            assert!(uv.x > 0.52 && uv.y < 0.5, "{left:?}");
        }
        let nothing = Image {
            pixels: vec![[255, 255, 255, 0]; 64 * 64],
            ..image
        };
        assert_eq!(without_holes(&card, (&nothing, 0.5)).area, 0.0);
    }

    #[test]
    fn small_numbers_come_back() {
        for value in [0.0, 1.0, -0.5, 0.333, -17.25, 597.4, 1e-4, 3e-6, 70_000.0] {
            let back = unhalf(half(value));
            let right = value.min(65_504.0);
            assert!(
                (back - right).abs() <= right.abs() * 1e-3 + 1e-7,
                "{value}: {back}"
            );
        }
    }

    #[test]
    fn damage_is_found_and_solid_things_have_no_grains() {
        let all = ready(500);
        for i in [0, 1, 2, 5, 8] {
            let mut other = all.clone();
            other.words[i] = u32::MAX / 2;
            // The ball of a piece may be anything.
            assert!(i == 8 || !other.is_sound(2), "{i}");
        }
        let mut other = all.clone();
        let first = other.words[other.words[5] as usize] as usize;
        other.words[first + 9] += 9;
        assert!(!other.is_sound(2));
        assert!(!all.is_sound(1));

        // Two meshes in one list do not disturb each other.
        let mut both = all.clone();
        let at = both.append(all.clone()) as usize;
        let table = both.words[at + 5] as usize;
        assert!(rung(&both, table) == rung(&all, all.words[5] as usize));

        let cube = crate::Mesh::cuboid(Vec3::ONE, crate::MaterialId::default());
        let part = Part {
            indices: &cube.primitives[0].indices,
            has_texture: false,
            both_sides: false,
            opacity: None,
        };
        let mut steps = super::super::detail::steps(&cube.vertices, &[part]);
        let part = Part {
            indices: &cube.primitives[0].indices,
            has_texture: false,
            both_sides: false,
            opacity: None,
        };
        let ball = (Vec3::ZERO, 0.87);
        assert!(divide(&cube.vertices, &[part], &mut steps, ball).is_none());
    }
}
