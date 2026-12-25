//! What is under the pointer.

use ae_app::FrameTime;
use ae_ecs::prelude::*;
use ae_ecs::system::SystemParam;
use ae_world::glam::{Affine3A, Vec3, Vec4};
use ae_world::{Position, Sector, Transform};

use super::sync::Instances;
use super::{InstanceId, InstanceRecord, MeshId, Scene, Smooth};
use crate::{Camera, View};

impl Scene {
    /// The first instance that a ray meets, and how far away in metres that is. Like in the
    /// picture, triangles are only there from their front.
    ///
    /// Those of [`add_many`](Self::add_many) are not there for it.
    ///
    /// This looks at every instance, which is meant for a few rays per frame.
    pub fn cast(&self, from: Position, direction: Vec3, reach: f32) -> Option<(InstanceId, f32)> {
        let direction = direction.try_normalize()?;
        let ways: Vec<Vec3> = (self.sectors.list.iter())
            .map(|sector| sector.way_from(from.sector) - from.local)
            .collect();
        // Where the ray enters the spheres around them.
        let mut near: Vec<(f32, u32)> = Vec::new();
        for (slot, instance) in (0..).zip(&self.instances) {
            if instance.flags != InstanceRecord::LIVE {
                continue;
            }
            let mesh = &self.meshes[instance.mesh as usize];
            let matrix = matrix(instance);
            let way = ways[instance.sector as usize];
            let middle = matrix.transform_point3(mesh.center.into()) + way;
            let axes = matrix.matrix3;
            let scale = axes.x_axis.length_squared();
            let scale = scale
                .max(axes.y_axis.length_squared())
                .max(axes.z_axis.length_squared());
            let along = middle.dot(direction);
            let beside = middle.length_squared() - along * along;
            // A little more than the sphere, for rounding.
            let inside = mesh.radius * mesh.radius * scale * 1.001 - beside;
            if inside >= 0.0 && along + inside.sqrt() >= 0.0 {
                near.push(((along - inside.sqrt()).max(0.0), slot));
            }
        }
        near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));

        let mut first = None;
        let mut reach = reach;
        for (enters, slot) in near {
            if enters > reach {
                break;
            }
            let instance = &self.instances[slot as usize];
            let mut matrix = matrix(instance);
            matrix.translation += ae_world::glam::Vec3A::from(ways[instance.sector as usize]);
            // Not of length 1 any more, so that distances along it stay those of the world.
            let back = matrix.inverse();
            let start = back.transform_point3(Vec3::ZERO);
            let ray = back.transform_vector3(direction);
            if let Some(distance) = self.meet(instance.mesh, start, ray, reach) {
                reach = distance;
                first = Some((InstanceId(slot), distance));
            }
        }
        first
    }

    /// Whether any part of an instance may be in a picture. One that moves its bones can reach a
    /// little out of its sphere, as in the picture itself.
    pub(super) fn is_in(&self, view: &View, id: InstanceId) -> bool {
        let instance = &self.instances[id.0 as usize];
        let mesh = &self.meshes[instance.mesh as usize];
        let matrix = matrix(instance);
        let axes = matrix.matrix3;
        let scale = axes.x_axis.length_squared();
        let scale = scale
            .max(axes.y_axis.length_squared())
            .max(axes.z_axis.length_squared());
        let middle = matrix.transform_point3(mesh.center.into());
        let sector = self.sectors.list[instance.sector as usize];
        view.sees(sector, middle, mesh.radius * scale.sqrt())
    }

    /// The triangles of a mesh whose boxes reach into a sphere, for a mesh that is scaled by this.
    pub fn triangles_near(
        &self,
        mesh: MeshId,
        scale: Vec3,
        middle: Vec3,
        radius: f32,
    ) -> Vec<[Vec3; 3]> {
        let is_near = |[a, b, c]: &[Vec3; 3]| {
            let (low, high) = (a.min(*b).min(*c), a.max(*b).max(*c));
            middle.clamp(low, high).distance_squared(middle) <= radius * radius
        };
        let least = scale.abs().min_element().max(1e-6);
        let mesh = mesh.0;
        if let Some(all) = self
            .regolith
            .triangles_near(mesh, middle / scale, radius / least)
        {
            let all = all.into_iter().map(|t| t.map(|p| p * scale));
            return all.filter(is_near).collect();
        }
        let mesh = &self.meshes[mesh as usize];
        let buckets = &self.buckets[mesh.first_bucket as usize..][..mesh.bucket_count as usize];
        let all = buckets.iter().flat_map(|bucket| {
            let range = bucket.indices.start as usize..bucket.indices.end as usize;
            self.indices[range].as_chunks::<3>().0
        });
        let all = all.map(|t| t.map(|i| Vec3::from(self.vertices[i as usize].position) * scale));
        all.filter(is_near).collect()
    }

    /// The nearest triangle of a mesh that a ray meets.
    fn meet(&self, mesh: u32, start: Vec3, ray: Vec3, reach: f32) -> Option<f32> {
        if let Some(triangles) = self.regolith.triangles(mesh, start, ray) {
            return triangles
                .into_iter()
                .filter_map(|t| meet(t, start, ray, reach))
                .min_by(f32::total_cmp);
        }
        let mesh = &self.meshes[mesh as usize];
        let buckets = &self.buckets[mesh.first_bucket as usize..][..mesh.bucket_count as usize];
        let triangles = buckets.iter().flat_map(|bucket| {
            let range = bucket.indices.start as usize..bucket.indices.end as usize;
            self.indices[range].as_chunks::<3>().0
        });
        let hits = triangles.filter_map(|triangle| {
            let places = triangle.map(|i| Vec3::from(self.vertices[i as usize].position));
            meet(places, start, ray, reach)
        });
        hits.min_by(f32::total_cmp)
    }
}

/// How far along a ray a triangle is.
fn meet([a, b, c]: [Vec3; 3], start: Vec3, ray: Vec3, reach: f32) -> Option<f32> {
    let (ab, ac) = (b - a, c - a);
    let across = ray.cross(ac);
    let facing = ab.dot(across);
    if facing <= 0.0 {
        return None;
    }
    let way = start - a;
    let u = way.dot(across);
    let over = way.cross(ab);
    let v = ray.dot(over);
    let distance = ac.dot(over) / facing;
    let is_inside = u >= 0.0 && v >= 0.0 && u + v <= facing;
    (is_inside && (0.0..=reach).contains(&distance)).then_some(distance)
}

fn matrix(instance: &InstanceRecord) -> Affine3A {
    let [x, y, z] = instance.rows.map(Vec4::from);
    let axis = |i: usize| Vec3::new(x[i], y[i], z[i]);
    Affine3A::from_mat3_translation(
        ae_world::glam::Mat3::from_cols(axis(0), axis(1), axis(2)),
        axis(3),
    )
}

/// Finds what is under the pointer, in the places where the last frame showed it.
///
/// ```ignore
/// fn point(picker: Picker, window: Res<MainWindow>, input: Res<Input>) {
///     let Some(pointer) = input.pointer() else { return };
///     let Some((from, direction)) = picker.ray(window.size(), pointer) else { return };
///     if let Some(hit) = picker.cast(from, direction, 1e5) {
///         println!("{:?} at {} m", hit.entity, hit.distance);
///     }
/// }
/// ```
///
/// Terrain is not part of it. Cast the same ray there too, and take what is nearer.
#[derive(SystemParam)]
pub struct Picker<'w, 's> {
    scene: Res<'w, Scene>,
    instances: Res<'w, Instances>,
    time: Res<'w, FrameTime>,
    cameras: Query<
        'w,
        's,
        (
            &'static Camera,
            &'static Sector,
            &'static Transform,
            Option<&'static Smooth>,
        ),
    >,
}

/// An entity that a ray meets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// What it meets.
    pub entity: Entity,
    /// How far away, in metres.
    pub distance: f32,
}

impl Picker<'_, '_> {
    /// The ray through a pixel of a picture of this size: where the camera is, and the
    /// direction. None without a camera.
    pub fn ray(&self, size: [u32; 2], pixel: [f32; 2]) -> Option<(Position, Vec3)> {
        let (camera, &sector, &transform, smooth) = self.cameras.iter().next()?;
        let now = (sector, transform);
        let seen = |smooth: &Smooth| smooth.seen(now, self.time.fraction);
        let (sector, transform) = smooth.map_or(now, seen);
        let from = Position {
            sector,
            local: transform.translation,
        };
        Some((from, transform.rotation * camera.ray(size, pixel)))
    }

    /// The first entity with a [`MeshInstance`](super::MeshInstance) that a ray meets.
    pub fn cast(&self, from: Position, direction: Vec3, reach: f32) -> Option<Hit> {
        let (id, distance) = self.scene.cast(from, direction, reach)?;
        let entity = self.instances.entity(id)?;
        Some(Hit { entity, distance })
    }
}
