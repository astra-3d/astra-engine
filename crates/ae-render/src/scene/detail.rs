//! Shapes with fewer triangles, for things that are small in the picture.
//!
//! Edges are pulled together one after the other, always the one whose loss shows least. How
//! much one shows is measured with the squares of the distances to the planes of all triangles
//! that were there (Garland and Heckbert, 1997). A corner always goes to another one that is
//! there already, so all levels share the corners of the mesh, with their bones and textures.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use ae_world::glam::{DVec3, Vec2, Vec3};

use super::{Image, Skin, Vertex};

/// Smaller meshes stay as they are.
const FEWEST: usize = 400;
/// How many levels there are at most, besides the mesh itself.
pub(super) const LEVELS: usize = 4;
/// Each level has about this part of the triangles of the one before.
const PART: f32 = 0.33;
/// Nothing is left to be seen if a shape is wrong by more than this part of its size.
const WORST: f64 = 0.25;

/// Which versions with fewer triangles (LODs) a [`Model`](super::Model) is drawn with when it is
/// small in the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Detail {
    /// Those in its file, and if there are none, the engine makes them.
    #[default]
    Auto,
    /// Only those in its file.
    Own,
    /// No versions at all: every corner moves by itself to where it is not missed, so that no
    /// change is ever seen. For models with very many triangles, such as scanned rocks. Models
    /// with bones are drawn like [`Made`](Self::Made) for now.
    Regolith,
    /// The engine makes them, whatever is in the file.
    Made,
    /// None. All triangles are drawn at any distance.
    Full,
}

/// A mesh with fewer triangles.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Level {
    /// For each part of the mesh, as in [`Primitive`](super::Primitive).
    pub indices: Vec<Vec<u32>>,
    /// About how far it is from the mesh, in metres.
    pub error: f32,
}

/// A part of a mesh, for [`levels`].
pub(super) struct Part<'a> {
    pub indices: &'a [u32],
    /// Whether the places in textures matter.
    pub has_texture: bool,
    /// Whether it is seen from behind as well.
    pub both_sides: bool,
    /// Its picture, and the opacity below which there are holes in it.
    pub opacity: Option<(&'a Image, f32)>,
}

/// The sum of squares of distances to planes, times their weights.
#[derive(Clone, Copy, Default)]
struct Planes {
    // The upper half of a matrix, a vector and a number.
    squares: [f64; 6],
    way: DVec3,
    rest: f64,
    weight: f64,
}

impl Planes {
    fn add(&mut self, normal: DVec3, point: DVec3, weight: f64) {
        let DVec3 { x, y, z } = normal;
        let distance = -normal.dot(point);
        let squares = [x * x, x * y, x * z, y * y, y * z, z * z];
        for (sum, square) in self.squares.iter_mut().zip(squares) {
            *sum += square * weight;
        }
        self.way += normal * distance * weight;
        self.rest += distance * distance * weight;
    }

    fn join(&mut self, other: &Self) {
        for (sum, square) in self.squares.iter_mut().zip(other.squares) {
            *sum += square;
        }
        self.way += other.way;
        self.rest += other.rest;
        self.weight += other.weight;
    }

    /// The mean square of the distances of a point.
    fn at(&self, p: DVec3) -> f64 {
        let [xx, xy, xz, yy, yz, zz] = self.squares;
        let sum = p.x * (xx * p.x + 2.0 * (xy * p.y + xz * p.z))
            + p.y * (yy * p.y + 2.0 * yz * p.z)
            + zz * p.z * p.z
            + 2.0 * self.way.dot(p)
            + self.rest;
        sum.max(0.0) / self.weight.max(1e-30)
    }
}

/// What becomes of each corner as it gets smaller in the picture.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Steps {
    /// The corner that each one goes to, or itself if it stays.
    pub parents: Vec<u32>,
    /// How much is lost by that, in metres. Never less than for a step before it, and infinite
    /// for one that stays.
    pub errors: Vec<f32>,
    /// The error at which each triangle has no area any more, in the order of the parts.
    pub ends: Vec<f32>,
}

struct Triangle {
    corners: [u32; 3],
    part: u32,
    is_there: bool,
}

/// Pulling the place `from` to the place `to`.
#[derive(Clone, Copy, PartialEq)]
struct Pull {
    cost: f64,
    from: u32,
    to: u32,
}

impl Eq for Pull {}

impl Ord for Pull {
    /// The cheapest is the greatest. Ties are broken, so that each run gives the same.
    fn cmp(&self, other: &Self) -> Ordering {
        let places = |p: &Self| (p.from, p.to);
        let cost = other.cost.total_cmp(&self.cost);
        cost.then_with(|| places(other).cmp(&places(self)))
    }
}

impl PartialOrd for Pull {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

struct Shape<'a> {
    vertices: &'a [Vertex],
    skins: &'a [Skin],
    parts: &'a [Part<'a>],
    /// The place of each corner. Corners at one place differ in their direction or texture.
    place_of: Vec<u32>,
    /// Seen from the first corner.
    places: Vec<DVec3>,
    first: Vec3,
    /// A corner at each place.
    corner_of: Vec<u32>,
    planes: Vec<Planes>,
    triangles: Vec<Triangle>,
    /// The triangles at each place.
    around: Vec<Vec<u32>>,
    /// How large textures are on each part: metres of texture for a metre of surface.
    density: Vec<f32>,
    /// Whether textures may be pulled out of shape.
    is_loose: bool,
    /// How far the shape around each place is off by now. Empty if nobody asked for it.
    off: Vec<f64>,
    /// The triangles that the last pull took away.
    gone: Vec<u32>,
    /// Kept to reuse their memory.
    moves: Vec<(u32, u32)>,
    neighbours: [Vec<u32>; 2],
}

impl<'a> Shape<'a> {
    fn new(vertices: &'a [Vertex], skins: &'a [Skin], parts: &'a [Part<'a>]) -> Self {
        let first = vertices.first().map_or(Vec3::ZERO, |v| v.position.into());
        let (mut places, mut corner_of) = (Vec::new(), Vec::new());
        let mut known = HashMap::with_capacity(vertices.len());
        let place_of = (0..).zip(vertices).map(|(corner, vertex)| {
            // Adding 0 makes one zero of both.
            let key = vertex.position.map(|p| (p + 0.0).to_bits());
            *known.entry(key).or_insert_with(|| {
                places.push((Vec3::from(vertex.position) - first).as_dvec3());
                corner_of.push(corner);
                places.len() as u32 - 1
            })
        });
        let place_of: Vec<u32> = place_of.collect();
        let mut shape = Self {
            vertices,
            skins,
            parts,
            planes: vec![Planes::default(); places.len()],
            around: vec![Vec::new(); places.len()],
            place_of,
            places,
            first,
            corner_of,
            triangles: Vec::new(),
            density: Vec::new(),
            is_loose: false,
            off: Vec::new(),
            gone: Vec::new(),
            moves: Vec::new(),
            neighbours: Default::default(),
        };
        for (part, of) in (0..).zip(parts) {
            let (mut area, mut texture) = (0.0, 0.0);
            for &corners in of.indices.as_chunks::<3>().0 {
                let [a, b, c] = corners.map(|i| &vertices[i as usize]);
                let way = |to: &Vertex| Vec3::from(to.position) - Vec3::from(a.position);
                area += way(b).cross(way(c)).length();
                let way = |to: &Vertex| Vec2::from(to.uv) - Vec2::from(a.uv);
                texture += way(b).perp_dot(way(c)).abs();
                let [a, b, c] = corners.map(|i| shape.place_of[i as usize]);
                if a != b && b != c && c != a {
                    for place in [a, b, c] {
                        shape.around[place as usize].push(shape.triangles.len() as u32);
                    }
                    shape.triangles.push(Triangle {
                        corners,
                        part,
                        is_there: true,
                    });
                }
            }
            shape.density.push((texture / area.max(1e-30)).sqrt());
        }
        shape.measure();
        shape
    }

    fn at(&self, triangle: u32) -> [u32; 3] {
        let corners = self.triangles[triangle as usize].corners;
        corners.map(|corner| self.place_of[corner as usize])
    }

    fn measure(&mut self) {
        // Which parts of the mesh meet at an edge, and how many triangles.
        let mut edges: HashMap<[u32; 2], (u32, u32, bool)> = HashMap::new();
        for i in 0..self.triangles.len() as u32 {
            let part = self.triangles[i as usize].part;
            let at = self.at(i);
            for k in 0..3 {
                let (a, b) = (at[k], at[(k + 1) % 3]);
                let edge = edges
                    .entry([a.min(b), a.max(b)])
                    .or_insert((0, part, false));
                edge.0 += 1;
                edge.2 |= edge.1 != part;
            }
        }
        for i in 0..self.triangles.len() as u32 {
            let at = self.at(i);
            let [a, b, c] = at.map(|p| self.places[p as usize]);
            let across = (b - a).cross(c - a);
            let area = across.length();
            let Some(normal) = across.try_normalize() else {
                continue;
            };
            for place in at {
                let planes = &mut self.planes[place as usize];
                planes.add(normal, a, area);
                planes.weight += area;
            }
            for k in 0..3 {
                let (p, q) = (at[k], at[(k + 1) % 3]);
                let (count, _, is_mixed) = edges[&[p.min(q), p.max(q)]];
                if count == 2 && !is_mixed {
                    continue;
                }
                // A rim, or a line between two colours, has to stay where it is.
                let from = self.places[p as usize];
                let way = self.places[q as usize] - from;
                if let Some(side) = way.cross(normal).try_normalize() {
                    for place in [p, q] {
                        self.planes[place as usize].add(side, from, way.length_squared());
                    }
                }
            }
        }
    }

    /// The square of how much it shows if one place goes to another.
    fn cost(&self, from: u32, to: u32) -> f64 {
        let (a, b) = (self.places[from as usize], self.places[to as usize]);
        let [here, there] = [from, to].map(|p| self.corner_of[p as usize] as usize);
        let mut cost = self.planes[from as usize].at(b);
        let length = a.distance_squared(b);
        if let (Some(here), Some(there)) = (self.skins.get(here), self.skins.get(there)) {
            // Where bones bend a shape, it is not only the shape at rest that counts.
            let other = f64::from(apart(here, there)) * 0.5;
            cost += length * other * other;
        }
        // Of two equal ones, the shorter edge makes better triangles.
        cost + length * 1e-6
    }

    /// How far the shape is off at most if one place goes to another, as far as one can tell
    /// from what is around, and how much light on it changes, as a distance too.
    fn off(&self, from: u32, to: u32) -> [f64; 2] {
        let point = self.places[from as usize];
        let normal = |p: u32| {
            let corner = self.corner_of[p as usize];
            Vec3::from(self.vertices[corner as usize].normal)
        };
        let length = point.distance(self.places[to as usize]);
        let (mut least, mut seen) = (length as f32, normal(to));
        for &t in &self.around[from as usize] {
            let at = self.at(t);
            if !at.contains(&to) {
                let at = at.map(|p| if p == from { to } else { p });
                let places = at.map(|p| (self.places[p as usize] - point).as_vec3());
                let near = closest(Vec3::ZERO, places);
                if near.length() < least {
                    least = near.length();
                    let [a, b, c] = places;
                    let across = (b - a).cross(c - a);
                    let part = |p: Vec3, q: Vec3| (p - near).cross(q - near).dot(across);
                    seen = part(b, c) * normal(at[0])
                        + part(c, a) * normal(at[1])
                        + part(a, b) * normal(at[2]);
                }
            }
        }
        let turned = normal(from).distance(seen.normalize_or_zero());
        [
            self.off[from as usize] + f64::from(least),
            length * f64::from(turned) * LIGHT,
        ]
    }

    /// Finds out which corners go where, or returns false if the shape would break.
    fn can_pull(&mut self, from: u32, to: u32) -> bool {
        self.moves.clear();
        for side in &mut self.neighbours {
            side.clear();
        }
        let mut shared = 0;
        for &t in &self.around[from as usize] {
            let at = self.at(t);
            self.neighbours[0].extend(at.iter().filter(|p| **p != from && **p != to));
            let corners = self.triangles[t as usize].corners;
            let place = |p| at.iter().position(|q| *q == p).map(|k| corners[k]);
            if let (Some(here), Some(there)) = (place(from), place(to)) {
                shared += 1;
                if !self.moves.contains(&(here, there)) {
                    self.moves.push((here, there));
                }
            }
        }
        if shared == 0 {
            return false;
        }
        for &t in &self.around[to as usize] {
            let at = self.at(t);
            self.neighbours[1].extend(at.iter().filter(|p| **p != from && **p != to));
        }
        for side in &mut self.neighbours {
            side.sort_unstable();
            side.dedup();
        }
        let [here, there] = &self.neighbours;
        let common = here.iter().filter(|p| there.binary_search(p).is_ok());
        if common.count() > shared {
            // Two sheets would be glued together.
            return false;
        }
        let goal = self.places[to as usize];
        for i in 0..self.around[from as usize].len() {
            let t = self.around[from as usize][i];
            let at = self.at(t);
            if at.contains(&to) {
                continue;
            }
            // No triangle may turn over.
            let before = at.map(|p| self.places[p as usize]);
            let after = at.map(|p| {
                if p == from {
                    goal
                } else {
                    self.places[p as usize]
                }
            });
            let across = |[a, b, c]: [DVec3; 3]| (b - a).cross(c - a);
            let (before, after) = (across(before), across(after));
            if after.dot(before) <= 0.2 * after.length() * before.length() {
                return false;
            }
            let k = at.iter().position(|p| *p == from).unwrap_or_default();
            let Triangle { corners, part, .. } = self.triangles[t as usize];
            let corner = corners[k];
            let known = self.moves.iter().find(|(here, _)| *here == corner);
            let other = if let Some((_, other)) = known {
                *other
            } else {
                let Some(other) = self.like(corner, to, part) else {
                    return false;
                };
                self.moves.push((corner, other));
                other
            };
            // Nor little by little, over many pulls: it has to face where its corners do, if it
            // did so far.
            let faces = |across: DVec3, corners: [u32; 3]| {
                let normals = corners.map(|i| Vec3::from(self.vertices[i as usize].normal));
                across.dot(normals.iter().sum::<Vec3>().as_dvec3()) > 0.0
            };
            let mut new = corners;
            new[k] = other;
            if !faces(after, new) && faces(before, corners) {
                return false;
            }
        }
        true
    }

    /// The corner at a place that looks most like another one.
    fn like(&self, corner: u32, place: u32, part: u32) -> Option<u32> {
        let is = &self.vertices[corner as usize];
        let has_texture = self.parts[part as usize].has_texture;
        let around = self.around[place as usize].iter();
        // On the same piece of a texture, what is close by is also close in the picture.
        let way = Vec3::from(is.position) - (self.places[place as usize].as_vec3() + self.first);
        let near = (way.length() * self.density[part as usize] * 3.0).max(0.01);
        let near = if self.off.is_empty() { 0.01 } else { near };
        let there = around.filter_map(|&t| {
            let k = self.at(t).iter().position(|p| *p == place)?;
            let there = self.triangles[t as usize].corners[k];
            let other = &self.vertices[there as usize];
            let far = Vec2::from(is.uv).distance(other.uv.into());
            if has_texture && far > near && !self.is_loose {
                return None;
            }
            let same = Vec3::from(is.normal).dot(other.normal.into());
            Some((same, there))
        });
        let best = there.max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))?;
        Some(best.1)
    }

    /// Returns how many triangles went away.
    fn pull(&mut self, from: u32, to: u32) -> usize {
        self.gone.clear();
        for t in std::mem::take(&mut self.around[from as usize]) {
            let at = self.at(t);
            let triangle = &mut self.triangles[t as usize];
            if at.contains(&to) {
                triangle.is_there = false;
                self.gone.push(t);
                for place in at.into_iter().filter(|p| *p != from) {
                    self.around[place as usize].retain(|other| *other != t);
                }
                continue;
            }
            for (corner, _) in triangle.corners.iter_mut().zip(at).filter(|c| c.1 == from) {
                let to = self.moves.iter().find(|(here, _)| here == corner);
                *corner = to.map_or(*corner, |(_, there)| *there);
            }
            self.around[to as usize].push(t);
        }
        let planes = self.planes[from as usize];
        self.planes[to as usize].join(&planes);
        self.gone.len()
    }

    fn level(&self, error: f64) -> Level {
        let mut indices = vec![Vec::new(); self.parts.len()];
        for triangle in self.triangles.iter().filter(|t| t.is_there) {
            indices[triangle.part as usize].extend(triangle.corners);
        }
        let error = error.sqrt() as f32;
        Level { indices, error }
    }
}

/// How differently two corners hang on bones, from 0 to 1.
fn apart(a: &Skin, b: &Skin) -> f32 {
    let on = |skin: &Skin, bone: u8| {
        let all = skin.bones.iter().zip(skin.weights);
        let sum = all.filter(|(b, _)| **b == bone).map(|(_, w)| u32::from(w));
        sum.sum::<u32>()
    };
    let mut same = 0;
    for (i, bone) in a.bones.iter().enumerate() {
        if !a.bones[..i].contains(bone) {
            same += on(a, *bone).min(on(b, *bone));
        }
    }
    1.0 - same as f32 / 255.0
}

/// Pulls places together, the cheapest first, until `after` says no or nothing more goes. It
/// gets the pull, the largest error so far and how many triangles are left. Errors are squares.
fn pull_all(
    shape: &mut Shape<'_>,
    worst: f64,
    mut after: impl FnMut(&Shape<'_>, Pull, f64, usize) -> bool,
) {
    let mut left = shape.triangles.iter().filter(|t| t.is_there).count();
    let mut heap = BinaryHeap::with_capacity(left * 3);
    for t in 0..shape.triangles.len() as u32 {
        if !shape.triangles[t as usize].is_there {
            continue;
        }
        let [a, b, c] = shape.at(t);
        for (from, to) in [(a, b), (b, c), (c, a)] {
            // The other direction comes with the triangle on the other side, if there is one.
            let cost = shape.cost(from, to);
            heap.push(Pull { cost, from, to });
        }
    }
    let mut error = 0.0_f64;
    while let Some(Pull { cost, from, to }) = heap.pop() {
        if cost > worst {
            break;
        }
        if shape.around[from as usize].is_empty() || shape.around[to as usize].is_empty() {
            continue;
        }
        // It may have got worse since it was put there.
        let mut now = shape.cost(from, to);
        let mut off = 0.0;
        if now <= cost * 1.001 && !shape.off.is_empty() {
            // The cost is a mean, in which a thin spike would be lost.
            let light;
            [off, light] = shape.off(from, to);
            now = now.max((off * SPIKES).max(light).powi(2));
        }
        let pull = Pull {
            cost: now,
            from,
            to,
        };
        if now > cost * 1.001 {
            heap.push(pull);
            continue;
        }
        if !shape.can_pull(from, to) {
            continue;
        }
        left -= shape.pull(from, to);
        if let Some(there) = shape.off.get_mut(to as usize) {
            *there = there.max(off);
        }
        error = error.max(now);
        if !after(shape, pull, error, left) {
            break;
        }
        for i in 0..shape.around[to as usize].len() {
            for other in shape.at(shape.around[to as usize][i]) {
                if other != to {
                    for (from, to) in [(to, other), (other, to)] {
                        let cost = shape.cost(from, to);
                        heap.push(Pull { cost, from, to });
                    }
                }
            }
        }
    }
}

/// The largest distance counts by this much, compared with the mean.
const SPIKES: f64 = 0.5;
/// A surface that is turned by a radian over a metre counts as this many metres.
const LIGHT: f64 = 1.0;

/// The same mesh with fewer and fewer triangles, or nothing if it has few. `skins` is empty for
/// a mesh without bones.
pub(super) fn levels(vertices: &[Vertex], skins: &[Skin], parts: &[Part<'_>]) -> Vec<Level> {
    let count: usize = parts.iter().map(|p| p.indices.len() / 3).sum();
    if count < FEWEST {
        return Vec::new();
    }
    let mut shape = Shape::new(vertices, skins, parts);
    let (low, high) = shape
        .places
        .iter()
        .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(low, high), p| {
            (low.min(*p), high.max(*p))
        });
    let worst = (low.distance(high) * 0.5 * WORST).powi(2);
    let mut last = (0.0, shape.triangles.len());
    let mut before = count;
    let mut all = Vec::new();
    pull_all(&mut shape, worst, |shape, _, error, left| {
        last = (error, left);
        if left as f32 <= before as f32 * PART {
            all.push(shape.level(error));
            before = left;
        }
        all.len() < LEVELS
    });
    let (error, left) = last;
    if all.len() < LEVELS && left > 0 && left * 4 < before * 3 {
        all.push(shape.level(error));
    }
    all
}

/// How many triangles are looked at together, if there are pieces that do not touch.
const TOGETHER: usize = 30_000;

/// Finds out what becomes of each corner, down to as little as goes. Pieces of the mesh that do not
/// touch each other, such as leaves, are looked at on all cores.
pub(super) fn steps(vertices: &[Vertex], parts: &[Part<'_>]) -> Steps {
    let pieces = pieces(vertices, parts);
    let mut steps = steps_of_pieces(vertices, parts, &pieces);
    // What is left at last of each piece cannot be pulled anywhere. It goes together to one of its
    // corners when it could be hidden behind what is allowed.
    let all: Vec<&[u32; 3]> = (parts.iter())
        .flat_map(|p| p.indices.as_chunks::<3>().0)
        .collect();
    for piece in &pieces {
        let of = || piece.iter().flat_map(|t| *all[*t as usize]);
        let Some(goal) = of().find(|c| steps.errors[*c as usize].is_infinite()) else {
            continue;
        };
        let (mut low, mut high, mut last) = (Vec3::INFINITY, Vec3::NEG_INFINITY, 0.0_f32);
        for corner in of() {
            let at = Vec3::from(vertices[corner as usize].position);
            (low, high) = (low.min(at), high.max(at));
            let error = steps.errors[corner as usize];
            last = last.max(if error.is_finite() { error } else { 0.0 });
        }
        let error = last.max(low.distance(high) * 0.5);
        for corner in of() {
            let corner = corner as usize;
            if steps.errors[corner].is_infinite() && corner != goal as usize {
                (steps.errors[corner], steps.parents[corner]) = (error, goal);
            }
        }
        for t in piece {
            let end = &mut steps.ends[*t as usize];
            *end = end.min(error);
        }
    }
    steps
}

fn steps_of_pieces(vertices: &[Vertex], parts: &[Part<'_>], pieces: &[Vec<u32>]) -> Steps {
    let count: usize = parts.iter().map(|p| p.indices.len() / 3).sum();
    if count <= TOGETHER || pieces.len() < 2 {
        return steps_together(vertices, parts);
    }
    // The large ones are first, so that nobody waits for one that has begun at the end.
    let mut groups: Vec<Vec<u32>> = Vec::new();
    for piece in pieces {
        match groups.last_mut() {
            Some(last) if last.len() + piece.len() <= TOGETHER => last.extend(piece),
            _ => groups.push(piece.clone()),
        }
    }
    let mut steps = Steps {
        parents: (0..vertices.len() as u32).collect(),
        errors: vec![f32::INFINITY; vertices.len()],
        ends: vec![f32::INFINITY; count],
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let (send, done) = std::sync::mpsc::channel();
    let cores = std::thread::available_parallelism().map_or(4, usize::from);
    std::thread::scope(|threads| {
        for _ in 0..cores.min(groups.len()) {
            let (send, next, groups) = (send.clone(), &next, &groups);
            threads.spawn(move || {
                while let Some(group) =
                    groups.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    // Nobody listens any more if another one has failed.
                    if send.send(steps_of(vertices, parts, group)).is_err() {
                        return;
                    }
                }
            });
        }
        drop(send);
        for (corners, triangles, own) in done {
            for (i, corner) in corners.iter().enumerate() {
                steps.parents[*corner as usize] = corners[own.parents[i] as usize];
                steps.errors[*corner as usize] = own.errors[i];
            }
            for (triangle, end) in triangles.iter().zip(own.ends) {
                steps.ends[*triangle as usize] = end;
            }
        }
    });
    steps
}

/// The triangles of each piece that does not touch the others, counted through all parts. The
/// largest piece is first.
fn pieces(vertices: &[Vertex], parts: &[Part<'_>]) -> Vec<Vec<u32>> {
    let mut known = HashMap::with_capacity(vertices.len());
    let place_of: Vec<u32> = (vertices.iter())
        .map(|v| {
            let next = known.len() as u32;
            *known
                .entry(v.position.map(|p| (p + 0.0).to_bits()))
                .or_insert(next)
        })
        .collect();
    let mut of: Vec<u32> = (0..known.len() as u32).collect();
    drop(known);
    fn root(of: &mut [u32], mut i: u32) -> u32 {
        while of[i as usize] != i {
            of[i as usize] = of[of[i as usize] as usize];
            i = of[i as usize];
        }
        i
    }
    let all = || parts.iter().flat_map(|p| p.indices.as_chunks::<3>().0);
    for corners in all() {
        let [a, b, c] = corners.map(|i| place_of[i as usize]);
        for other in [b, c] {
            let (a, other) = (root(&mut of, a), root(&mut of, other));
            of[a.max(other) as usize] = a.min(other);
        }
    }
    let mut names: HashMap<u32, usize> = HashMap::new();
    let mut pieces: Vec<Vec<u32>> = Vec::new();
    for (i, corners) in (0..).zip(all()) {
        let root = root(&mut of, place_of[corners[0] as usize]);
        let piece = *names.entry(root).or_insert_with(|| {
            pieces.push(Vec::new());
            pieces.len() - 1
        });
        pieces[piece].push(i);
    }
    pieces.sort_by_key(|p| std::cmp::Reverse(p.len()));
    pieces
}

/// What becomes of some triangles. Returns their corners, the triangles and the steps.
fn steps_of(vertices: &[Vertex], parts: &[Part<'_>], group: &[u32]) -> (Vec<u32>, Vec<u32>, Steps) {
    let mut group = group.to_vec();
    group.sort_unstable();
    let mut local: HashMap<u32, u32> = HashMap::new();
    let mut corners = Vec::new();
    let mut lists = vec![Vec::new(); parts.len()];
    let mut first = 0;
    let mut part = 0;
    for &i in &group {
        while i as usize >= first + parts[part].indices.len() / 3 {
            first += parts[part].indices.len() / 3;
            part += 1;
        }
        let at = (i as usize - first) * 3;
        let own = parts[part].indices[at..at + 3].iter().map(|corner| {
            *local.entry(*corner).or_insert_with(|| {
                corners.push(*corner);
                corners.len() as u32 - 1
            })
        });
        lists[part].extend(own);
    }
    let own: Vec<Vertex> = corners.iter().map(|c| vertices[*c as usize]).collect();
    let parts: Vec<Part<'_>> = (lists.iter().zip(parts))
        .map(|(indices, part)| Part { indices, ..*part })
        .collect();
    let steps = steps_together(&own, &parts);
    (corners, group, steps)
}

fn steps_together(vertices: &[Vertex], parts: &[Part<'_>]) -> Steps {
    let mut shape = Shape::new(vertices, &[], parts);
    shape.off = vec![0.0; shape.places.len()];
    let mut corners_at = vec![Vec::new(); shape.places.len()];
    for (corner, place) in (0..).zip(&shape.place_of) {
        corners_at[*place as usize].push(corner);
    }
    let mut steps = Steps {
        parents: (0..vertices.len() as u32).collect(),
        errors: vec![f32::INFINITY; vertices.len()],
        ends: vec![f32::INFINITY; shape.triangles.len()],
    };
    let mut least = 0.0_f32;
    // What is held by the rims of textures goes last.
    for is_loose in [false, true] {
        shape.is_loose = is_loose;
        pull_all(&mut shape, f64::INFINITY, |shape, pull, error, _| {
            least = least.max(error.sqrt() as f32);
            for &corner in &corners_at[pull.from as usize] {
                // Corners without triangles go too, or what has met there would part again.
                let to = shape.moves.iter().find(|(here, _)| *here == corner);
                let parent = to.map_or(shape.corner_of[pull.to as usize], |(_, there)| *there);
                steps.parents[corner as usize] = parent;
                steps.errors[corner as usize] = least;
            }
            for &t in &shape.gone {
                steps.ends[t as usize] = least;
            }
            true
        });
    }
    // Triangles that had no area from the beginning are not in the shape.
    let mut ends = steps.ends.iter();
    let all = parts.iter().flat_map(|p| p.indices.as_chunks::<3>().0);
    steps.ends = all
        .map(|corners| {
            let [a, b, c] = corners.map(|i| shape.place_of[i as usize]);
            let is_one = a != b && b != c && c != a;
            is_one
                .then(|| ends.next().copied())
                .flatten()
                .unwrap_or(-1.0)
        })
        .collect();
    steps
}

/// How many points are compared to find out how far off a level is.
const SAMPLES: usize = 1000;
/// The error, in pixels, up to which a level is used. The same as in `cull.wgsl`.
const TOLERANCE: f32 = 0.4;

/// About how far a level that somebody made is from the mesh, in metres. That decides from where
/// on it is used.
pub(super) fn error(vertices: &[Vertex], full: &[&[u32]], level: &[Vec<u32>]) -> f32 {
    let at = |i: u32| Vec3::from(vertices[i as usize].position);
    let corners = |parts: &[&[u32]]| -> Vec<u32> { parts.concat() };
    let full = corners(full);
    let level = corners(&level.iter().map(Vec::as_slice).collect::<Vec<_>>());
    let mut area = 0.0;
    // The middle and the reach of each triangle, to pass over those that are too far.
    let triangles = level.as_chunks::<3>().0.iter().map(|t| {
        let t = t.map(at);
        area += (t[1] - t[0]).cross(t[2] - t[0]).length() * 0.5;
        let middle = (t[0] + t[1] + t[2]) / 3.0;
        let reach = t.iter().map(|p| p.distance(middle)).fold(0.0, f32::max);
        (t, middle, reach)
    });
    let triangles: Vec<_> = triangles.collect();
    let step = full.len().div_ceil(SAMPLES).max(1);
    let (mut sum, mut count) = (0.0, 0.0);
    let mut last = 0;
    for &corner in full.iter().step_by(step) {
        let point = at(corner);
        // The one before was close by, so its triangle is a good first guess.
        let mut best = triangles
            .get(last)
            .map_or(0.0, |t| point.distance(closest(point, t.0)));
        for (i, (t, middle, reach)) in triangles.iter().enumerate() {
            let limit = best + reach;
            if point.distance_squared(*middle) < limit * limit {
                let far = point.distance(closest(point, *t));
                if far < best {
                    (best, last) = (far, i);
                }
            }
        }
        sum += best * best;
        count += 1.0_f32;
    }
    let (low, high) = full
        .iter()
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), &i| {
            (low.min(at(i)), high.max(at(i)))
        });
    let size = low.distance(high);
    let many = triangles.len().max(1) as f32;
    // Even with the same outline, light and textures differ between larger triangles.
    let least = (area / many).sqrt() * 0.02;
    // Cards with a picture of a tree are far from its leaves and meant to be used all the same,
    // so each level has a size in pixels at which it is used for sure.
    let pixels = (many.sqrt() * 8.0).clamp(50.0, 800.0);
    let most = size * TOLERANCE / pixels;
    (sum / count.max(1.0)).sqrt().max(least).min(most)
}

/// The place in a triangle that is closest to a point (Ericson, Real-Time Collision Detection).
fn closest(p: Vec3, [a, b, c]: [Vec3; 3]) -> Vec3 {
    let (ab, ac) = (b - a, c - a);
    let on = |from: Vec3, way: Vec3| {
        let part = (p - from).dot(way) / way.length_squared().max(1e-30);
        from + way * part.clamp(0.0, 1.0)
    };
    let across = ab.cross(ac);
    let square = across.length_squared();
    if square > 0.0 {
        let v = (p - a).cross(ac).dot(across) / square;
        let w = ab.cross(p - a).dot(across) / square;
        if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
            return a + ab * v + ac * w;
        }
    }
    let rims = [on(a, ab), on(b, c - b), on(a, ac)];
    let far = |q: &Vec3| p.distance_squared(*q);
    let best = rims.into_iter().min_by(|q, r| far(q).total_cmp(&far(r)));
    best.unwrap_or(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_pieces_go_to_one_corner_each() {
        let (ball, list) = ball(24);
        let (mut vertices, mut indices) = (Vec::new(), [Vec::new(), Vec::new()]);
        for i in 0..120_u16 {
            let first = vertices.len() as u32;
            vertices.extend(ball.iter().map(|v| {
                let mut v = *v;
                v.position[0] += f32::from(i) * 4.0;
                v
            }));
            indices[usize::from(i % 2)].extend(list.iter().map(|c| c + first));
        }
        let lists = indices;
        let parts = lists.each_ref().map(|indices| Part {
            indices,
            has_texture: true,
            both_sides: false,
            opacity: None,
        });
        assert!(lists.iter().map(Vec::len).sum::<usize>() / 3 > TOGETHER);
        let all = steps(&vertices, &parts);
        for (i, parent) in all.parents.iter().enumerate() {
            assert_eq!(i / ball.len(), *parent as usize / ball.len());
        }
        // Each ends with one corner, and nothing is there for ever.
        let left = all.errors.iter().filter(|e| e.is_infinite()).count();
        assert_eq!(left, 120);
        assert!(all.ends.iter().all(|e| e.is_finite()));
    }

    /// A ball of squares with corners of its own along one line, as models have them where a
    /// texture ends.
    fn ball(rings: u32) -> (Vec<Vertex>, Vec<u32>) {
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        for i in 0..=rings {
            for k in 0..=rings {
                let [u, v] = [k, i].map(|n| n as f32 / rings as f32);
                let (up, round) = (v * std::f32::consts::PI, u * std::f32::consts::TAU);
                let round = if k == rings { 0.0 } else { round };
                let up = if i == rings { std::f32::consts::PI } else { up };
                let side = if i == 0 || i == rings { 0.0 } else { up.sin() };
                let place = [side * round.cos(), up.cos(), side * round.sin()];
                vertices.push(Vertex {
                    position: place,
                    normal: place,
                    uv: [u, v],
                });
                if i < rings && k < rings {
                    let a = i * (rings + 1) + k;
                    let b = a + rings + 1;
                    indices.extend([a, a + 1, b, a + 1, b + 1, b]);
                }
            }
        }
        (vertices, indices)
    }

    #[test]
    fn a_ball_stays_a_ball() {
        let (vertices, indices) = ball(64);
        for has_texture in [false, true] {
            let part = Part {
                indices: &indices,
                has_texture,
                both_sides: false,
                opacity: None,
            };
            let all = levels(&vertices, &[], &[part]);
            assert!(all.len() >= 3, "{}", all.len());
            let mut before = (indices.len(), 0.0);
            for level in &all {
                let now = &level.indices[0];
                assert!(now.len() * 5 < before.0 * 2, "{} {}", now.len(), before.0);
                assert!(level.error > before.1);
                before = (now.len(), level.error);
                let mut edges = HashMap::new();
                for corners in now.as_chunks::<3>().0 {
                    let at = corners.map(|i| Vec3::from(vertices[i as usize].position));
                    let middle = (at[0] + at[1] + at[2]) / 3.0;
                    // It really is about as far off as it says.
                    assert!(1.0 - middle.length() < level.error * 4.0 + 1e-3);
                    let normal = (at[1] - at[0]).cross(at[2] - at[0]);
                    assert!(normal.dot(middle) > 0.0);
                    for k in 0..3 {
                        let key = |i: usize| at[i].to_array().map(|p| (p + 0.0).to_bits());
                        let (a, b) = (key(k), key((k + 1) % 3));
                        *edges.entry([a.min(b), a.max(b)]).or_insert(0) += 1;
                    }
                }
                // Without holes.
                assert!(edges.values().all(|count| *count == 2));
            }
        }
    }

    #[test]
    fn how_far_off_a_level_is() {
        let (vertices, indices) = ball(64);
        let part = Part {
            indices: &indices,
            has_texture: false,
            both_sides: false,
            opacity: None,
        };
        let same = error(&vertices, &[&indices], std::slice::from_ref(&indices));
        let mut before = same;
        assert!(same > 0.0 && same < 0.002, "{same}");
        for level in levels(&vertices, &[], &[part]) {
            let now = error(&vertices, &[&indices], &level.indices);
            assert!(now > before && now < 0.05, "{before} {now}");
            before = now;
        }
        // Something quite different is still used when it is small.
        let card = error(&vertices, &[&indices], &[indices[3000..3006].to_vec()]);
        let size = 12.0_f32.sqrt();
        assert!((card - size * TOLERANCE / 50.0).abs() < 1e-3, "{card}");
    }

    #[test]
    fn small_meshes_and_flat_ones() {
        let (vertices, indices) = ball(8);
        let part = |indices| Part {
            indices,
            has_texture: false,
            both_sides: false,
            opacity: None,
        };
        assert!(levels(&vertices, &[], &[part(&indices)]).is_empty());
        // A field of squares is a square.
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        for i in 0..=20_u32 {
            for k in 0..=20_u32 {
                vertices.push(Vertex {
                    position: [i as f32, 0.0, k as f32],
                    normal: [0.0, 1.0, 0.0],
                    uv: [0.0; 2],
                });
                if i < 20 && k < 20 {
                    let a = i * 21 + k;
                    indices.extend([a, a + 1, a + 21, a + 1, a + 22, a + 21]);
                }
            }
        }
        let all = levels(&vertices, &[], &[part(&indices)]);
        let last = all.last().unwrap();
        assert!(last.indices[0].len() <= 3 * 12, "{}", last.indices[0].len());
        assert!(last.error < 0.05, "{}", last.error);
        let area = last.indices[0].as_chunks::<3>().0.iter().map(|corners| {
            let [a, b, c] = corners.map(|i| Vec3::from(vertices[i as usize].position));
            (b - a).cross(c - a).y * 0.5
        });
        assert!((area.sum::<f32>() - 400.0).abs() < 1.0);
    }
}
