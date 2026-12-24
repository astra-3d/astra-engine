//! Shapes that blend, such as a smile and a closed eye. glTF calls them morph targets.
//!
//! Most shapes move only a few corners: an eyelid does not care about the chin. So each corner has
//! a list of the shapes that move it, and pays only for those.

use std::collections::HashMap;

use ae_world::glam::{Mat3, Vec3};
use gltf::json::{Value, deserialize::from_str};

use super::Vertex;

/// The most shapes that one model can have. Their numbers have 16 bits.
const MOST: usize = 1 << 16;

/// Words for one corner in one shape, as in `opaque.wgsl`.
const EACH: usize = 3;

/// How a shape moves a corner.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Move {
    corner: u32,
    shape: u16,
    way: Vec3,
    /// What the normal gets in addition.
    bend: Vec3,
}

/// The shapes of a model.
#[derive(Clone, Debug, Default)]
pub(super) struct Shapes {
    pub names: Vec<String>,
    moves: Vec<Move>,
}

/// The names of the shapes of a mesh in a file. Programs write them beside the mesh.
fn names(mesh: &gltf::Mesh<'_>) -> Vec<String> {
    let count = mesh.primitives().map(|p| p.morph_targets().len()).max();
    let extras = mesh.extras().as_ref();
    let extras = extras.and_then(|e| from_str::<Value>(e.get()).ok());
    let all = extras
        .as_ref()
        .and_then(|e| e.get("targetNames")?.as_array());
    let name = |i: usize| all.and_then(|all| all.get(i)?.as_str().map(str::to_owned));
    (0..count.unwrap_or(0))
        .map(|i| name(i).unwrap_or_else(|| format!("Shape {}", i + 1)))
        .collect()
}

/// A part of a mesh that was just added.
pub(super) struct Part<'a> {
    pub mesh: &'a gltf::Mesh<'a>,
    /// The place and the normal of each corner of the file, for each shape.
    pub targets: Vec<[Option<Vec<Vec3>>; 2]>,
    /// All corners so far. Those of the part begin at `first`.
    pub vertices: &'a [Vertex],
    pub first: usize,
    /// Which corner of the file each one is, if they are not the same.
    pub from: Option<&'a [u32]>,
    /// Its triangles, counted from `first`.
    pub indices: &'a [u32],
    pub matrix: Mat3,
}

impl Shapes {
    /// Adds the shapes of a part. Parts with a shape of the same name move together, such as the
    /// teeth with the jaw. None if there are too many.
    pub fn add(&mut self, part: &Part<'_>) -> Option<()> {
        let corners = &part.vertices[part.first..];
        let size = corners.iter().map(|v| Vec3::from(v.position));
        let size = size.map(|p| p.abs().max_element()).fold(1e-3, f32::max);
        let mut soft = None;
        for (name, [ways, bends]) in names(part.mesh).into_iter().zip(&part.targets) {
            let shape = self.names.iter().position(|n| *n == name);
            let shape = shape.unwrap_or_else(|| {
                self.names.push(name);
                self.names.len() - 1
            });
            if shape >= MOST {
                return None;
            }
            let source = |i: usize| part.from.map_or(i, |from| from[i] as usize);
            let read = |all: &Option<Vec<Vec3>>, i: usize| {
                let all = all.as_ref().and_then(|all| all.get(source(i)));
                all.copied().filter(|v| v.is_finite()).unwrap_or_default()
            };
            let ways: Vec<Vec3> = (0..corners.len())
                .map(|i| part.matrix * read(ways, i))
                .collect();
            // Whoever leaves the normals out wants them to follow the shape.
            let bends: Vec<Vec3> = if bends.is_some() && part.from.is_none() {
                let turn = part.matrix.inverse().transpose();
                let bend = |(i, corner): (usize, &Vertex)| {
                    let normal = Vec3::from(corner.normal);
                    let before = turn.inverse() * normal;
                    let after = turn * (before.normalize_or_zero() + read(bends, i));
                    after.normalize_or(normal) - normal
                };
                corners.iter().enumerate().map(bend).collect()
            } else {
                let soft = soft.get_or_insert_with(|| Soft::new(corners, part.indices));
                soft.bends(&ways)
            };
            for (i, (way, bend)) in ways.into_iter().zip(bends).enumerate() {
                if way.length() > size * 2e-6 || bend.length() > 4e-3 {
                    self.moves.push(Move {
                        corner: (part.first + i) as u32,
                        shape: shape as u16,
                        way,
                        bend,
                    });
                }
            }
        }
        Some(())
    }

    /// The furthest that a corner goes in each direction, for all that are moved.
    pub fn reach(&self) -> impl Iterator<Item = (usize, Vec3)> + '_ {
        self.moves.iter().map(|m| (m.corner as usize, m.way))
    }

    /// Everything as the shader reads it: where the list of each corner begins, seen from `base`,
    /// and then the lists. Also the length of a way that is written as 1.
    pub fn words(&self, corners: usize, base: u32) -> (Vec<u32>, f32) {
        let mut moves: Vec<&Move> = self.moves.iter().collect();
        // Those of versions with fewer triangles may have been left out.
        moves.retain(|m| (m.corner as usize) < corners);
        moves.sort_by_key(|m| (m.corner, m.shape));
        let most = moves.iter().map(|m| m.way.abs().max_element());
        let most = most.fold(1e-9, f32::max);
        let mut words = Vec::with_capacity(corners + 1 + moves.len() * EACH);
        let mut next = 0;
        for corner in 0..=corners {
            words.push(base + (corners + 1 + next * EACH) as u32);
            while moves.get(next).is_some_and(|m| m.corner as usize == corner) {
                next += 1;
            }
        }
        for Move {
            shape, way, bend, ..
        } in moves
        {
            let part = |v: f32| u32::from((v / most * f32::from(i16::MAX)).round() as i16 as u16);
            // A normal can turn round at most, which is a way of 2.
            let turn = |v: f32| ((v / 2.0).clamp(-1.0, 1.0) * 511.0).round() as i32 as u32 & 0x3ff;
            words.extend([
                part(way.x) | part(way.y) << 16,
                part(way.z) | u32::from(*shape) << 16,
                turn(bend.x) | turn(bend.y) << 10 | turn(bend.z) << 20,
            ]);
        }
        (words, most)
    }
}

/// Finds out how normals follow corners that move.
struct Soft<'a> {
    corners: &'a [Vertex],
    indices: &'a [u32],
    /// Corners at the same place with the same normal have the same number. Those at a hard edge
    /// have not, so that it stays one.
    groups: Vec<u32>,
    count: usize,
}

impl<'a> Soft<'a> {
    fn new(corners: &'a [Vertex], indices: &'a [u32]) -> Self {
        let mut known = HashMap::new();
        let groups = corners.iter().map(|corner| {
            let normal = corner.normal.map(|v| (v * 256.0).round() as i32);
            let next = known.len() as u32;
            *known
                .entry((corner.position.map(f32::to_bits), normal))
                .or_insert(next)
        });
        Self {
            groups: groups.collect(),
            corners,
            indices,
            count: known.len(),
        }
    }

    fn bends(&self, ways: &[Vec3]) -> Vec<Vec3> {
        let mut sums = vec![[Vec3::ZERO; 2]; self.count];
        let mut is_near = vec![false; self.count];
        let moves = |corner: u32| ways[corner as usize] != Vec3::ZERO;
        for triangle in self.indices.as_chunks::<3>().0 {
            let is_moved = triangle.iter().any(|&c| moves(c));
            let place = |c: u32| Vec3::from(self.corners[c as usize].position);
            let [a, b, c] = triangle.map(place);
            let before = (b - a).cross(c - a);
            let after = if is_moved {
                let [a, b, c] = triangle.map(|c| place(c) + ways[c as usize]);
                (b - a).cross(c - a)
            } else {
                before
            };
            for &corner in triangle {
                let group = self.groups[corner as usize] as usize;
                sums[group][0] += before;
                sums[group][1] += after;
                is_near[group] |= is_moved;
            }
        }
        let bend = |(corner, &group): (&Vertex, &u32)| {
            let [before, after] = sums[group as usize];
            if !is_near[group as usize] || before == after {
                return Vec3::ZERO;
            }
            let normal = Vec3::from(corner.normal);
            // The normal of the file may be another one than that of the triangles.
            let own = normal + after.normalize_or_zero() - before.normalize_or_zero();
            own.normalize_or(normal) - normal
        };
        self.corners.iter().zip(&self.groups).map(bend).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_knows_only_the_shapes_that_move_it() {
        let own = |corner, shape, way| Move {
            corner,
            shape,
            way,
            bend: Vec3::ZERO,
        };
        let shapes = Shapes {
            names: vec!["a".into(), "b".into()],
            moves: vec![
                own(2, 0, Vec3::X * 0.5),
                own(0, 1, Vec3::NEG_Y),
                own(2, 1, Vec3::Z),
                own(9, 1, Vec3::Z * 7.0),
            ],
        };
        let (words, most) = shapes.words(3, 100);
        assert_eq!(most, 1.0, "corner 9 is not there");
        assert_eq!(words[..4], [104, 107, 107, 113]);
        assert_eq!(words[4], 0x8001 << 16, "down by the whole length");
        assert_eq!(words[5], 1 << 16, "shape b");
        assert_eq!(words[7], 16384, "half of the length");
        assert_eq!(words.len(), 13);
    }

    #[test]
    fn normals_follow_the_shape() {
        let corner = |x: f32, y: f32| Vertex {
            position: [x, y, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0; 2],
        };
        let corners = [corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0)];
        let soft = Soft::new(&corners, &[0, 1, 2]);
        let bends = soft.bends(&[Vec3::ZERO, Vec3::Z, Vec3::ZERO]);
        let normal = (Vec3::Z + bends[0]).normalize();
        let goal = Vec3::new(-1.0, 0.0, 1.0).normalize();
        assert!(normal.distance(goal) < 1e-5, "{normal}");
    }
}
