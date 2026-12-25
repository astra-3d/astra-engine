//! Meshes without levels: every corner knows where it goes as it gets smaller in the picture.
//!
//! `docs/geometry.md` explains the idea. Where a corner is depends on nothing but the corner and
//! the camera, so parts of a mesh fit together however fine each one is. Triangles are divided
//! into cells of a tree, and each cell has a list of those that are left at its error.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use ae_core::log;
use ae_world::glam::Vec3;
use bytemuck::{Pod, Zeroable};

use super::Vertex;
use super::detail::{self, Part, Steps};
use super::grains::{self, Grains};

/// How many triangles a cell has at most.
pub(super) const CELL_TRIANGLES: usize = 128;
/// How many parts with materials of their own a mesh can have.
pub(super) const PARTS: usize = 32;
/// The largest part of its distance that can be allowed as an error, for the bounds of cells: a
/// small picture with a wide angle.
const LARGEST: f32 = 0.004;

/// A corner as the shaders read it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(super) struct CornerRecord {
    pub position: [f32; 3],
    pub parent: u32,
    pub normal: [f32; 3],
    /// The error of the step to the parent.
    pub error: f32,
    pub uv: [f32; 2],
    padding: [u32; 2],
}

/// A cell as the shaders read it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(super) struct CellRecord {
    /// A ball around all corners that have to have arrived for the cell to be drawn.
    pub middle: [f32; 3],
    pub radius: f32,
    /// A ball around everything that it can draw, and what is below it in the tree.
    pub seen_middle: [f32; 3],
    pub seen_radius: f32,
    pub error: f32,
    /// Where its list begins: first the corners, with the part in the highest 5 bits, and then
    /// the triangles, with 10 bits for each corner.
    pub words: u32,
    pub corner_count: u32,
    pub triangle_count: u32,
    /// The first of the cells that it is made of.
    pub children: u32,
    pub child_count: u32,
    /// Where the materials of the mesh begin.
    pub materials: u32,
    padding: u32,
}

/// A mesh that is ready to be drawn at any size. Numbers of corners, words and cells count from
/// its own first.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Cells {
    pub corners: Vec<CornerRecord>,
    pub words: Vec<u32>,
    /// Children come before what is made of them, so the whole mesh is the last.
    pub cells: Vec<CellRecord>,
    /// How many cells there are from the whole mesh to the smallest ones.
    pub depth: u32,
    /// What is thin, if there is enough of it. The cells have only the rest then, which may be
    /// nothing.
    pub grains: Grains,
}

/// Goes up when meshes are made ready in another way, so that older files are made again.
const VERSION: u32 = 3;

/// What stands at the beginning of a file with a mesh that is ready.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct Header {
    name: [u8; 4],
    version: u32,
    /// What it was made from.
    source: u64,
    /// Of everything that follows.
    sum: u64,
    corners: u32,
    words: u32,
    cells: u32,
    depth: u32,
    /// Of what is thin: words, addresses and the finest cells.
    grains: [u32; 3],
    padding: u32,
}

/// A number for some bytes that is the same on every computer. It finds damage and changes, and
/// is no protection against somebody who wants two to be alike.
fn sum(mut hash: u64, bytes: &[u8]) -> u64 {
    let mut add = |value: u64| {
        hash = (hash ^ value).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        hash ^= hash >> 32;
    };
    let (chunks, rest) = bytes.as_chunks::<8>();
    chunks.iter().for_each(|c| add(u64::from_le_bytes(*c)));
    rest.iter().for_each(|b| add(u64::from(*b)));
    add(bytes.len() as u64);
    hash
}

/// Spreads 10 bits so that two others fit between each.
fn spread(value: u32) -> u32 {
    (0..10).fold(0, |all, bit| all | (value >> bit & 1) << (3 * bit))
}

fn ball(points: impl Iterator<Item = (Vec3, f32)> + Clone) -> (Vec3, f32) {
    let (low, high) = points.clone().fold(
        (Vec3::INFINITY, Vec3::NEG_INFINITY),
        |(low, high), (p, r)| (low.min(p - r), high.max(p + r)),
    );
    let middle = low.midpoint(high);
    let radius = points.map(|(p, r)| p.distance(middle) + r);
    // A little more, for rounding.
    (middle, radius.fold(0.0, f32::max) * 1.0001)
}

impl Cells {
    /// Gets a mesh ready. This takes about 5 seconds for a million triangles.
    pub fn new(vertices: &[Vertex], parts: &[Part<'_>]) -> Self {
        debug_assert!(parts.len() <= PARTS);
        let mut steps = detail::steps(vertices, parts);
        let places = vertices.iter().map(|v| (Vec3::from(v.position), 0.0));
        let whole = ball(places);
        let divided = grains::divide(vertices, parts, &mut steps, whole);
        let (is_loose, grains) = divided.map_or_else(Default::default, |d| (d.is_loose, d.grains));
        let corners = vertices.iter().enumerate().map(|(i, v)| CornerRecord {
            position: v.position,
            parent: steps.parents[i],
            normal: v.normal,
            error: steps.errors[i],
            uv: v.uv,
            padding: [0; 2],
        });
        let mut all = Self {
            corners: corners.collect(),
            grains,
            ..Self::default()
        };
        let mut triangles = Vec::with_capacity(steps.ends.len());
        let mut ends = (0..).zip(&steps.ends);
        for (part, of) in (0..).zip(parts) {
            for (&corners, (i, &end)) in of.indices.as_chunks::<3>().0.iter().zip(&mut ends) {
                if end > 0.0 && !is_loose.get(i).is_some_and(|l: &bool| *l) {
                    triangles.push((corners, part, end));
                }
            }
        }
        if triangles.is_empty() && !all.grains.words.is_empty() {
            // Nothing asks for the corners then.
            all.corners = Vec::new();
            return all;
        }
        // Neighbours in space are neighbours in the list.
        let at = |i: u32| Vec3::from(vertices[i as usize].position);
        let (low, high) = triangles
            .iter()
            .flat_map(|t| t.0)
            .map(at)
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), p| {
                (low.min(p), high.max(p))
            });
        let scale = 1023.0 / (high - low).max_element().max(1e-30);
        triangles.sort_by_cached_key(|(corners, ..)| {
            let middle = corners.map(at).iter().sum::<Vec3>() / 3.0;
            let [x, y, z] = ((middle - low) * scale)
                .to_array()
                .map(|v| spread(v as u32));
            x | y << 1 | z << 2
        });

        let mut wide = CELL_TRIANGLES;
        let mut below = 0..0;
        loop {
            let first = all.cells.len();
            // What has to be in sight follows from the one above, which is not fine enough.
            let above: Vec<f32> = triangles
                .chunks(wide * 2)
                .map(|t| {
                    if t.len() < triangles.len() {
                        error(t)
                    } else {
                        f32::INFINITY
                    }
                })
                .collect();
            for (i, triangles) in triangles.chunks(wide).enumerate() {
                let children = below.start + i * 2..(below.start + i * 2 + 2).min(below.end);
                let children = if below.is_empty() { 0..0 } else { children };
                all.add(&steps, triangles, children, above[i / 2]);
            }
            all.depth += 1;
            below = first..all.cells.len();
            if below.len() <= 1 {
                return all;
            }
            wide *= 2;
        }
    }

    /// The mesh from a file, or a new one that is kept there for the next time. A file that is
    /// damaged, or that was made from something else, is written again.
    pub fn kept(file: &Path, vertices: &[Vertex], parts: &[Part<'_>]) -> Self {
        let mut source = sum(0, bytemuck::cast_slice(vertices));
        for part in parts {
            source = sum(source, bytemuck::cast_slice(part.indices));
            source = sum(
                source,
                &[u8::from(part.has_texture), u8::from(part.both_sides)],
            );
            if let Some((image, cut)) = part.opacity {
                source = sum(source, &cut.to_le_bytes());
                source = sum(source, bytemuck::cast_slice(&image.size));
                source = sum(source, image.pixels.as_flattened());
            }
        }
        if let Some(ready) = std::fs::read(file)
            .ok()
            .and_then(|b| Self::from_bytes(&b, source))
        {
            return ready;
        }
        let ready = Self::new(vertices, parts);
        if let Err(error) = ready.write(file, source) {
            // It works without, only slower.
            log::debug!(file = %file.display(), "a mesh cannot be kept: {error}");
        }
        ready
    }

    fn write(&self, file: &Path, source: u64) -> std::io::Result<()> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        // Whoever reads at the same time finds the old one or the new one, never a part.
        let mut half = file.as_os_str().to_owned();
        half.push(format!(".{}", std::process::id()));
        std::fs::write(&half, self.to_bytes(source))?;
        std::fs::rename(&half, file).inspect_err(|_| _ = std::fs::remove_file(&half))
    }

    fn to_bytes(&self, source: u64) -> Vec<u8> {
        let mut bytes = vec![0; size_of::<Header>()];
        bytes.extend_from_slice(bytemuck::cast_slice(&self.corners));
        bytes.extend_from_slice(bytemuck::cast_slice(&self.words));
        bytes.extend_from_slice(bytemuck::cast_slice(&self.cells));
        let grains = &self.grains;
        for list in [&grains.words, &grains.addresses, &grains.finest] {
            bytes.extend_from_slice(bytemuck::cast_slice(list));
        }
        let (first, rest) = bytes.split_at_mut(size_of::<Header>());
        first.copy_from_slice(bytemuck::bytes_of(&Header {
            name: *b"AEGM",
            version: VERSION,
            source,
            sum: sum(0, rest),
            corners: self.corners.len() as u32,
            words: self.words.len() as u32,
            cells: self.cells.len() as u32,
            depth: self.depth,
            grains: [&grains.words, &grains.addresses, &grains.finest].map(|l| l.len() as u32),
            padding: 0,
        }));
        bytes
    }

    fn from_bytes(bytes: &[u8], source: u64) -> Option<Self> {
        let (header, rest) = bytes.split_at_checked(size_of::<Header>())?;
        let header: Header = bytemuck::pod_read_unaligned(header);
        let is_ours = header.name == *b"AEGM" && header.version == VERSION;
        if !is_ours || header.source != source || header.sum != sum(0, rest) {
            return None;
        }
        let (corners, rest) = take(rest, header.corners)?;
        let (words, rest) = take(rest, header.words)?;
        let (cells, rest) = take(rest, header.cells)?;
        let (own, rest) = take(rest, header.grains[0])?;
        let (addresses, rest) = take(rest, header.grains[1])?;
        let (finest, rest) = take(rest, header.grains[2])?;
        let all = Self {
            corners,
            words,
            cells,
            depth: header.depth,
            grains: Grains {
                words: own,
                addresses,
                finest,
            },
        };
        (rest.is_empty() && all.is_sound()).then_some(all)
    }

    /// Whether everything points at something that is there.
    fn is_sound(&self) -> bool {
        let corners = self.corners.len() as u32;
        let cell_is_sound = |(i, cell): (usize, &CellRecord)| {
            let count = cell.corner_count.checked_add(cell.triangle_count);
            let end = count.and_then(|count| cell.words.checked_add(count));
            let Some(words) = end.and_then(|end| self.words.get(cell.words as usize..end as usize))
            else {
                return false;
            };
            let (used, triangles) = words.split_at(cell.corner_count as usize);
            let is_there = |word: &u32| {
                [0, 10, 20]
                    .iter()
                    .all(|by| word >> by & 1023 < cell.corner_count)
            };
            let children = cell.children.checked_add(cell.child_count);
            used.iter().all(|word| word & 0x07ff_ffff < corners)
                && triangles.iter().all(is_there)
                && cell.triangle_count as usize <= CELL_TRIANGLES
                && cell.child_count <= 2
                && (cell.child_count == 0 || children.is_some_and(|end| end as usize <= i))
        };
        self.depth <= 32
            && self.corners.iter().all(|c| c.parent < corners)
            && self.cells.iter().enumerate().all(cell_is_sound)
            && self.grains.is_sound(PARTS as u32)
    }

    fn add(
        &mut self,
        steps: &Steps,
        triangles: &[([u32; 3], u32, f32)],
        children: std::ops::Range<usize>,
        above: f32,
    ) {
        let error = error(triangles);
        let at = |i: u32| Vec3::from(self.corners[i as usize].position);
        // Where its corners are when it is drawn, and what they have passed until then.
        let mut arrived: HashMap<u32, u32> = HashMap::new();
        let mut passed = Vec::new();
        for corner in triangles.iter().flat_map(|t| t.0) {
            arrived.entry(corner).or_insert_with(|| {
                let mut now = corner;
                while steps.errors[now as usize] <= error {
                    passed.push((at(now), 0.0));
                    now = steps.parents[now as usize];
                }
                now
            });
        }
        let (middle, radius) = if passed.is_empty() {
            (at(triangles[0].0[0]), 0.0)
        } else {
            ball(passed.iter().copied())
        };

        let words = self.words.len() as u32;
        let left = triangles.iter().filter(|t| t.2 > error);
        // One that cannot be made small enough is never drawn.
        let left: Vec<_> = left.filter(|_| error.is_finite()).collect();
        let mut local: HashMap<u32, u32> = HashMap::new();
        let mut list = Vec::with_capacity(left.len());
        for (corners, part, _) in &left {
            let [a, b, c] = corners.map(|corner| {
                let word = arrived[&corner] | part << 27;
                *local.entry(word).or_insert_with(|| {
                    self.words.push(word);
                    self.words.len() as u32 - 1 - words
                })
            });
            list.push(a | b << 10 | c << 20);
        }
        self.words.extend(&list);

        // Everything that its corners can come to while the cell above is not fine enough.
        let largest = {
            let all = ball(triangles.iter().flat_map(|t| t.0).map(|i| (at(i), 0.0)));
            (above + all.1 * 4.0 * LARGEST) * 2.0
        };
        let mut reached: HashSet<u32> = HashSet::new();
        for &corner in arrived.values() {
            let mut now = corner;
            while reached.insert(now) && steps.errors[now as usize] <= largest {
                now = steps.parents[now as usize];
            }
        }
        let inner = self.cells[children.clone()].iter();
        let inner = inner.map(|c| (c.seen_middle.into(), c.seen_radius));
        let (seen_middle, seen_radius) = ball(reached.iter().map(|i| (at(*i), 0.0)).chain(inner));
        self.cells.push(CellRecord {
            middle: middle.into(),
            radius,
            seen_middle: seen_middle.into(),
            seen_radius,
            error,
            words,
            corner_count: local.len() as u32,
            triangle_count: list.len() as u32,
            children: children.start as u32,
            child_count: children.len() as u32,
            materials: 0,
            padding: 0,
        });
    }
}

impl CellRecord {
    /// The triangles in its list.
    pub fn triangles<'a>(&self, words: &'a [u32]) -> impl Iterator<Item = [u32; 3]> + use<'a> {
        let corners = &words[self.words as usize..];
        let list = &corners[self.corner_count as usize..][..self.triangle_count as usize];
        list.iter().map(move |word| {
            let corner = |i: u32| corners[(word >> (10 * i) & 1023) as usize] & 0x07ff_ffff;
            [0, 1, 2].map(corner)
        })
    }
}

/// So many values from the beginning of some bytes, and the rest.
fn take<T: Pod>(bytes: &[u8], count: u32) -> Option<(Vec<T>, &[u8])> {
    let size = (count as usize).checked_mul(size_of::<T>())?;
    let (own, rest) = bytes.split_at_checked(size)?;
    Some((bytemuck::pod_collect_to_vec(own), rest))
}

/// The error at which few enough triangles are left for one cell.
fn error(triangles: &[([u32; 3], u32, f32)]) -> f32 {
    if triangles.len() <= CELL_TRIANGLES {
        return 0.0;
    }
    let mut ends: Vec<f32> = triangles.iter().map(|t| t.2).collect();
    let (_, error, _) = ends.select_nth_unstable_by(CELL_TRIANGLES, |a, b| b.total_cmp(a));
    *error
}

/// Where a corner is while an error is allowed at each place, as in `place.wgsl`.
#[cfg(test)]
fn place(
    corners: &[CornerRecord],
    mut corner: u32,
    allows: impl Fn(Vec3) -> f32,
) -> (Vec3, ae_world::glam::Vec2) {
    use ae_world::glam::Vec2;
    let (mut place, mut uv, mut rest) = (Vec3::ZERO, Vec2::ZERO, 1.0);
    loop {
        let now = &corners[corner as usize];
        let at = Vec3::from(now.position);
        let share = (allows(at) / now.error * 2.0 - 1.0).clamp(0.0, 1.0);
        place += at * rest * (1.0 - share);
        uv += Vec2::from(now.uv) * rest * (1.0 - share);
        rest *= share;
        if rest == 0.0 {
            return (place, uv);
        }
        corner = now.parent;
    }
}

#[cfg(test)]
mod tests {
    use ae_world::glam::Vec2;

    use super::*;

    /// Ground with hills and a texture, in two parts that meet.
    fn land(side: u32) -> (Vec<Vertex>, [Vec<u32>; 2]) {
        let (mut vertices, mut parts) = (Vec::new(), [Vec::new(), Vec::new()]);
        for half in 0..2 {
            for i in 0..=side {
                for k in 0..=side {
                    let [x, z] = [i + half * side, k].map(|n| n as f32 / side as f32 * 10.0);
                    let high = (x * 1.3).sin() * (z * 0.9).cos() + 0.1 * (x * 7.0 + z * 5.0).sin();
                    let first = vertices.len() as u32;
                    vertices.push(Vertex {
                        position: [x, high, z],
                        normal: [0.0, 1.0, 0.0],
                        uv: [x * 0.05, z * 0.05],
                    });
                    if i < side && k < side {
                        let next = first + side + 1;
                        let part = &mut parts[half as usize];
                        part.extend([first, first + 1, next, first + 1, next + 1, next]);
                    }
                }
            }
        }
        (vertices, parts)
    }

    fn ready() -> Cells {
        let (vertices, parts) = land(64);
        let parts = parts.each_ref().map(|indices| Part {
            indices,
            has_texture: true,
            both_sides: false,
            opacity: None,
        });
        Cells::new(&vertices, &parts)
    }

    /// What is drawn for an eye, as in the shaders.
    fn drawn(all: &Cells, eye: Vec3, k: f32) -> (Vec<[Vec3; 3]>, usize) {
        let allows = |at: Vec3| k * at.distance(eye);
        let mut open = vec![all.cells.len() - 1];
        let (mut triangles, mut listed) = (Vec::new(), 0);
        while let Some(i) = open.pop() {
            let cell = &all.cells[i];
            let least = k * (eye.distance(cell.middle.into()) - cell.radius);
            if cell.child_count > 0 && (least < cell.error * 1.0001) {
                let first = cell.children as usize;
                open.extend(first..first + cell.child_count as usize);
                continue;
            }
            let corners = &all.words[cell.words as usize..][..cell.corner_count as usize];
            let list = &all.words[cell.words as usize + corners.len()..];
            listed += cell.triangle_count as usize;
            for word in &list[..cell.triangle_count as usize] {
                let at = [0, 1, 2].map(|i| {
                    let corner = corners[(word >> (10 * i) & 1023) as usize] & 0x07ff_ffff;
                    place(&all.corners, corner, allows).0
                });
                let seen = Vec3::from(cell.seen_middle);
                assert!(
                    at.iter()
                        .all(|p| p.distance(seen) <= cell.seen_radius * 1.001)
                );
                if at[0] != at[1] && at[1] != at[2] && at[2] != at[0] {
                    triangles.push(at);
                }
            }
        }
        (triangles, listed)
    }

    #[test]
    fn it_has_no_gaps_from_anywhere() {
        let all = ready();
        assert!(all.depth >= 7);
        let mut before = usize::MAX;
        for far in [1.0, 3.0, 10.0, 30.0, 100.0, 400.0, 3000.0] {
            let eye = Vec3::new(3.0, far, 4.0);
            let (triangles, listed) = drawn(&all, eye, 0.002);
            assert!(listed <= before, "{far} m: {listed}");
            before = listed;
            // All triangles in their places, one by one: what cells leave out has no area.
            let key = |t: &[Vec3; 3]| t.map(|p| p.to_array().map(|v| (v + 0.0).to_bits()));
            let mut drawn: Vec<_> = triangles.iter().map(key).collect();
            let smallest = all.cells.iter().filter(|c| c.child_count == 0);
            let whole = smallest.flat_map(|c| c.triangles(&all.words)).map(|t| {
                t.map(|corner| place(&all.corners, corner, |at| 0.002 * at.distance(eye)).0)
            });
            let has_area = |t: &[Vec3; 3]| t[0] != t[1] && t[1] != t[2] && t[2] != t[0];
            let mut whole: Vec<_> = whole.filter(has_area).map(|t| key(&t)).collect();
            assert!(!whole.is_empty() || far > 1000.0);
            drawn.sort_unstable();
            whole.sort_unstable();
            assert!(
                drawn == whole,
                "{far} m: {} and {}",
                drawn.len(),
                whole.len()
            );
        }
        assert!(before <= CELL_TRIANGLES);
    }

    #[test]
    fn nothing_jumps_while_one_goes_away() {
        let all = ready();
        for corner in (0..all.corners.len() as u32).step_by(97) {
            let mut before: Option<(Vec3, Vec2)> = None;
            for i in 0..4000 {
                let far = 1.002_f32.powi(i);
                let eye = Vec3::new(3.0, far, 4.0);
                let k = 0.001;
                let (at, uv) = place(&all.corners, corner, |at| k * at.distance(eye));
                if let Some((last, last_uv)) = before {
                    // In parts of a pixel. A step has at most the size of the shape around it.
                    let moved = at.distance(last) / (k * eye.distance(at));
                    assert!(moved < 60.0, "corner {corner} at {far} m: {moved}");
                    assert!(uv.distance(last_uv) < 0.2);
                }
                before = Some((at, uv));
            }
        }
    }

    #[test]
    fn all_triangles_are_there_close_by() {
        let all = ready();
        let smallest = all.cells.iter().filter(|c| c.child_count == 0);
        let count = smallest
            .clone()
            .flat_map(|c| c.triangles(&all.words))
            .count();
        assert_eq!(count, 64 * 64 * 4);
        assert!(smallest.clone().all(|c| c.error == 0.0));
        assert!(
            all.cells
                .iter()
                .all(|c| c.triangle_count as usize <= CELL_TRIANGLES)
        );
        // Twice as many as there are, at most.
        let words: u32 = all.cells.iter().map(|c| c.triangle_count).sum();
        assert!(words <= 2 * 64 * 64 * 4 + 128 * all.depth);
    }

    #[test]
    fn what_is_kept_is_only_used_if_it_fits() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("meshes/land.mesh");
        let (vertices, parts) = land(32);
        let parts = parts.each_ref().map(|indices| Part {
            indices,
            has_texture: true,
            both_sides: false,
            opacity: None,
        });
        let new = Cells::new(&vertices, &parts);
        let kept = || Cells::kept(&file, &vertices, &parts);
        assert_eq!(kept(), new);
        let whole = std::fs::read(&file).unwrap();
        // This time it comes from the file.
        assert_eq!(kept(), new);
        assert_eq!(
            std::fs::read_dir(folder.path().join("meshes"))
                .unwrap()
                .count(),
            1
        );

        // Damaged, cut off, or of another mesh: it is made again.
        let mut damaged = whole.clone();
        damaged[whole.len() / 2] ^= 4;
        for bytes in [&damaged[..], &whole[..whole.len() - 9], b"AEGM", b""] {
            std::fs::write(&file, bytes).unwrap();
            assert_eq!(kept(), new);
            assert_eq!(std::fs::read(&file).unwrap(), whole);
        }
        let mut other = vertices.clone();
        other[5].position[1] += 1.0;
        assert_eq!(
            Cells::kept(&file, &other, &parts),
            Cells::new(&other, &parts)
        );
        assert_ne!(std::fs::read(&file).unwrap(), whole);

        // Somebody has made one that points outside.
        let mut wrong = new.clone();
        wrong.corners[3].parent = u32::MAX;
        assert_eq!(Cells::from_bytes(&wrong.to_bytes(7), 7), None);
        let mut wrong = new.clone();
        wrong.cells[0].words = u32::MAX;
        assert_eq!(Cells::from_bytes(&wrong.to_bytes(7), 7), None);
        assert_eq!(Cells::from_bytes(&new.to_bytes(7), 7), Some(new));
    }
}
