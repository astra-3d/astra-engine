//! Triangles near a character, so that it need not search through a whole land or building each
//! time that it looks around.

use astra_engine::prelude::*;
use rapier3d::parry::query::{self, ShapeCastOptions};
use rapier3d::prelude as r;

/// The most triangles that are looked at one by one. Things with more of them near a character
/// are searched as a whole.
pub(crate) const FACETS: usize = 48;

/// A triangle, seen by one character.
#[derive(Clone, Copy)]
pub(crate) struct Facet {
    triangle: r::Triangle,
    /// Towards the character.
    normal: Vec3,
    /// The point of the character that meets the plane of the triangle first, seen from its
    /// place.
    foot: Vec3,
    pub handle: r::ColliderHandle,
}

/// What a character is, and how it is turned.
#[derive(Clone, Copy)]
pub(crate) struct Form<'a> {
    pub shape: &'a dyn r::Shape,
    pub turn: r::Pose,
}

impl Form<'_> {
    /// The furthest point towards a side, seen from the place of the entity.
    fn furthest(&self, way: Vec3) -> Option<Vec3> {
        let map = self.shape.as_support_map()?;
        let point = map.local_support_point(self.turn.rotation.inverse() * way);
        Some(self.turn.transform_point(point))
    }
}

/// How something ends that was asked of a triangle.
pub(crate) enum Answer {
    /// It does not touch it.
    Free,
    /// It touches the triangle and not only its plane, after this way.
    Meets(f32),
    /// Perhaps an edge or a corner.
    Unsure,
}

impl Facet {
    /// Calls `add` with the triangles of a land or a mesh that are in a box. Gives false if the
    /// thing has none, or if `add` does.
    pub fn each(
        handle: r::ColliderHandle,
        other: &r::Collider,
        around: &r::Aabb,
        middle: Vec3,
        form: &Form<'_>,
        mut add: impl FnMut(Self) -> bool,
    ) -> bool {
        let place = *other.position();
        let local = around.transform_by(&place.inverse());
        let mut is_all = true;
        let mut take = |triangle: &r::Triangle, is_land: bool| {
            let triangle = triangle.transformed(&place);
            let [a, b, c] = [triangle.a, triangle.b, triangle.c];
            // One without a size has edges, which its neighbours have too.
            let Some(normal) = (b - a).cross(c - a).try_normalize() else {
                return;
            };
            // Land is solid below. Both sides of a wall are solid.
            let is_behind = !is_land && normal.dot(middle - a) < 0.0;
            let normal = if is_behind { -normal } else { normal };
            let foot = form.furthest(-normal);
            is_all &= foot.is_some_and(|foot| {
                add(Self {
                    triangle,
                    normal,
                    foot,
                    handle,
                })
            });
        };
        if let Some(land) = other.shape().as_heightfield() {
            land.map_elements_in_local_aabb(&local, &mut |_, triangle| take(triangle, true));
        } else if let Some(mesh) = other.shape().as_trimesh() {
            for id in mesh.bvh().intersect_aabb(&local) {
                take(&mesh.triangle(id), false);
            }
        } else {
            return false;
        }
        is_all
    }

    pub fn normal(&self) -> Vec3 {
        self.normal
    }

    /// How far a character is away from the plane.
    fn over(&self, at: Vec3) -> f32 {
        self.normal.dot(at + self.foot - self.triangle.a)
    }

    /// Whether a point of the plane is in the triangle.
    fn contains(&self, point: Vec3) -> bool {
        let r::Triangle { a, b, c } = self.triangle;
        let side = |from: Vec3, to: Vec3| (to - from).cross(point - from).dot(self.normal);
        let sides = [side(a, b), side(b, c), side(c, a)];
        // The corners can be in either order.
        sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
    }

    /// Where the character touches the plane after going a way.
    pub fn touched(&self, at: Vec3, way: Vec3) -> Vec3 {
        at + self.foot + way
    }

    /// Whether a character that goes at most `most` along a way of length 1 meets it.
    pub fn meets(&self, at: Vec3, way: Vec3, most: f32) -> Answer {
        let towards = -way.dot(self.normal);
        let over = self.over(at);
        if towards <= 1e-4 {
            return Answer::Free;
        }
        let far = over.max(0.0) / towards;
        if far > most {
            return Answer::Free;
        }
        // Deep behind the plane, only the triangle itself counts.
        if over > -0.05 && self.contains(self.touched(at, way * far)) {
            return Answer::Meets(far);
        }
        Answer::Unsure
    }

    /// The same with the triangle as it is, and the way out of it. This is slow.
    pub fn cast(
        &self,
        form: &Form<'_>,
        around: &r::Aabb,
        at: Vec3,
        way: Vec3,
        most: f32,
    ) -> Option<(f32, Vec3, Vec3)> {
        let mut swept = *around;
        swept.mins += at + (way * most).min(Vec3::ZERO);
        swept.maxs += at + (way * most).max(Vec3::ZERO);
        if !r::BoundingVolume::intersects(&self.triangle.local_aabb(), &swept) {
            return None;
        }
        let options = ShapeCastOptions {
            max_time_of_impact: most,
            stop_at_penetration: false,
            compute_impact_geometry_on_penetration: true,
            ..Default::default()
        };
        let pose = r::Pose::from_translation(at) * form.turn;
        let none = r::Pose::IDENTITY;
        let hit = query::cast_shapes(
            &none,
            Vec3::ZERO,
            &self.triangle,
            &pose,
            way,
            form.shape,
            options,
        );
        let hit = hit.ok()??;
        let normal = hit.normal1.try_normalize()?;
        Some((hit.time_of_impact, normal, hit.witness1))
    }

    /// The way out of the triangle, if the character is in it. At its end there is `gap`
    /// between them.
    pub fn leaves(&self, form: &Form<'_>, at: Vec3, gap: f32) -> Option<Vec3> {
        let over = self.over(at);
        if over >= 0.0 {
            return None;
        }
        if self.contains(at + self.foot - self.normal * over) {
            return Some(self.normal * (gap - over));
        }
        let pose = r::Pose::from_translation(at) * form.turn;
        let none = r::Pose::IDENTITY;
        let found = query::contact(&none, &self.triangle, &pose, form.shape, 0.0);
        let contact = found.ok()??;
        Some(contact.normal1 * (gap - contact.dist))
    }
}
