//! From our shapes to those of Rapier.

use std::collections::HashMap;
use std::sync::{Arc, Weak};

use astra_engine::prelude::*;
use rapier3d::parry::shape::{HeightFieldCellStatus, HeightFieldFlags};
use rapier3d::parry::utils::Array2;
use rapier3d::prelude::{SharedShape, TriMeshFlags};

use crate::{Heights, Shape, Triangles};

/// The thinnest thing that there is, in metres. Without any thickness, contacts have no side.
const THIN: f32 = 1e-3;

enum Source {
    Hull(Weak<Vec<Vec3>>),
    HullOfMesh(Weak<Triangles>),
    Mesh(Weak<Triangles>),
    Ground(Weak<Heights>),
}
impl Source {
    fn is_gone(&self) -> bool {
        match self {
            Self::Hull(points) => points.strong_count() == 0,
            Self::HullOfMesh(mesh) | Self::Mesh(mesh) => mesh.strong_count() == 0,
            Self::Ground(heights) => heights.strong_count() == 0,
        }
    }
}

/// Where the points are, whether it is a hull, and the scale.
type Key = (usize, bool, [u32; 3]);

/// Shapes that took work, so that a hundred equal rocks are cooked once.
#[derive(Default)]
pub(crate) struct Cooked(HashMap<Key, (Source, Option<SharedShape>)>);

impl Cooked {
    fn get(
        &mut self,
        key: Key,
        source: Source,
        cook: impl FnOnce() -> Option<SharedShape>,
    ) -> Option<SharedShape> {
        // An address is only used again once its owner is gone.
        if self.0.get(&key).is_none_or(|(source, _)| source.is_gone()) {
            self.0.retain(|_, (source, _)| !source.is_gone());
            self.0.insert(key, (source, cook()));
        }
        self.0[&key].1.clone()
    }

    /// The shape at a scale. Nothing if it has no size or is broken.
    pub fn shape(&mut self, shape: &Shape, scale: Vec3, is_free: bool) -> Option<SharedShape> {
        // Only points know their left from their right.
        let signed = scale;
        let scale = scale.abs();
        if !scale.is_finite() {
            return None;
        }
        let bits = signed.to_array().map(f32::to_bits);
        let around = scale.x.max(scale.z);
        let good = |v: f32| v.is_finite().then(|| v.max(THIN));
        // Half the height and the radius.
        let round = |radius: f32, height: f32| {
            Some((good(height * scale.y / 2.0)?, good(radius * around)?))
        };
        Some(match shape {
            Shape::Box(size) => {
                let half = (*size * scale / 2.0).abs();
                SharedShape::cuboid(good(half.x)?, good(half.y)?, good(half.z)?)
            }
            Shape::Ball(radius) => SharedShape::ball(good(radius * scale.max_element())?),
            Shape::Capsule { radius, height } => {
                let (half, radius) = round(*radius, *height)?;
                if half - radius <= THIN {
                    SharedShape::ball(radius)
                } else {
                    SharedShape::capsule_y(half - radius, radius)
                }
            }
            Shape::Cylinder { radius, height } => {
                let (half, radius) = round(*radius, *height)?;
                SharedShape::cylinder(half, radius)
            }
            Shape::Cone { radius, height } => {
                let (half, radius) = round(*radius, *height)?;
                SharedShape::cone(half, radius)
            }
            Shape::Hull(points) => {
                let key = (Arc::as_ptr(points) as usize, true, bits);
                let source = Source::Hull(Arc::downgrade(points));
                self.get(key, source, || hull(points, signed))?
            }
            Shape::Mesh(mesh) if is_free => {
                let key = (Arc::as_ptr(mesh) as usize, true, bits);
                let source = Source::HullOfMesh(Arc::downgrade(mesh));
                self.get(key, source, || hull(&mesh.points, signed))?
            }
            Shape::Mesh(mesh) => {
                let key = (Arc::as_ptr(mesh) as usize, false, bits);
                let source = Source::Mesh(Arc::downgrade(mesh));
                self.get(key, source, || triangles(mesh, signed))?
            }
            Shape::Ground(_) if is_free => return None,
            Shape::Ground(heights) => {
                let key = (Arc::as_ptr(heights) as usize, false, bits);
                let source = Source::Ground(Arc::downgrade(heights));
                self.get(key, source, || ground(heights, scale))?
            }
        })
    }
}

fn ground(from: &Heights, scale: Vec3) -> Option<SharedShape> {
    let [x, z] = from.count;
    let is_sound = x >= 2 && z >= 2 && x.checked_mul(z) == Some(from.heights.len());
    if !is_sound || !from.heights.iter().all(|h| h.is_finite()) {
        return None;
    }
    let size = Vec3::new(
        (x - 1) as f32 * from.spacing * scale.x,
        scale.y,
        (z - 1) as f32 * from.spacing * scale.z,
    );
    if !size.is_finite() || size.min_element() <= 0.0 {
        return None;
    }
    let heights = Array2::from_fn(z, x, |i, j| from.heights[i * x + j]);
    // Without it, things that slide jump at the edges between triangles.
    let flags = HeightFieldFlags::FIX_INTERNAL_EDGES;
    let mut shape = SharedShape::heightfield_with_flags(heights, size, flags);
    let field = shape.make_mut().as_heightfield_mut()?;
    // From the first corner to the last, as our land is drawn.
    for status in field.cells_statuses_mut().data_mut() {
        status.insert(HeightFieldCellStatus::ZIGZAG_SUBDIVISION);
    }
    if !from.holes.is_empty() {
        let mut is_hole = vec![false; x * z];
        for hole in &from.holes {
            *is_hole.get_mut(*hole)? = true;
        }
        for i in 0..z - 1 {
            for j in 0..x - 1 {
                let sides = [
                    (0, 1, HeightFieldCellStatus::LEFT_TRIANGLE_REMOVED),
                    (1, 0, HeightFieldCellStatus::RIGHT_TRIANGLE_REMOVED),
                ];
                for (right, down, gone) in sides {
                    let corners = [(0, 0), (1, 1), (right, down)];
                    let count = corners.iter().filter(|(a, b)| is_hole[(i + b) * x + j + a]);
                    if count.count() >= 2 {
                        let mut status = field.cell_status(i, j);
                        status.insert(gone);
                        field.set_cell_status(i, j, status);
                    }
                }
            }
        }
    }
    Some(shape)
}

fn hull(points: &[Vec3], scale: Vec3) -> Option<SharedShape> {
    let points: Vec<Vec3> = points.iter().map(|p| *p * scale).collect();
    if !points.iter().all(|p| p.is_finite()) || points.is_empty() {
        return None;
    }
    let low = points.iter().copied().fold(Vec3::INFINITY, Vec3::min);
    let high = points.iter().copied().fold(Vec3::NEG_INFINITY, Vec3::max);
    let size = high - low;
    // Points in a plane or on a line have no hull. A thin box is close to it.
    if size.min_element() > THIN
        && let Some(hull) = SharedShape::convex_hull(&points)
    {
        return Some(hull);
    }
    let half = (size / 2.0).max(Vec3::splat(THIN));
    let middle = rapier3d::math::Pose::from_translation((low + high) / 2.0);
    let flat = SharedShape::cuboid(half.x, half.y, half.z);
    Some(SharedShape::compound(vec![(middle, flat)]))
}

fn triangles(mesh: &Triangles, scale: Vec3) -> Option<SharedShape> {
    let points: Vec<Vec3> = mesh.points.iter().map(|p| *p * scale).collect();
    let is_sound = |c: &[u32; 3]| c.iter().all(|i| (*i as usize) < points.len());
    if !points.iter().all(|p| p.is_finite()) || !mesh.corners.iter().all(is_sound) {
        return None;
    }
    // Things slide over the edge between two triangles without a bump, and both sides are
    // solid, as people build walls of single faces.
    let flags = TriMeshFlags::FIX_INTERNAL_EDGES_TWO_SIDED
        | TriMeshFlags::DELETE_DEGENERATE_TRIANGLES
        | TriMeshFlags::DELETE_DUPLICATE_TRIANGLES;
    SharedShape::trimesh_with_flags(points, mesh.corners.clone(), flags).ok()
}
