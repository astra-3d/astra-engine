//! Where the picture is taken from, and the light.

use ae_ecs::prelude::*;
use ae_world::Transform;
use ae_world::glam::camera::rh::proj::directx::perspective_infinite_reverse;
use ae_world::glam::{Mat4, Vec3, Vec4};
use bytemuck::{Pod, Zeroable};

/// Takes the picture, from the place of its [`Transform`] along its negative z axis.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The angle between the bottom and the top of the picture, in radians.
    pub fov_y: f32,
    /// Anything closer is not drawn, in metres. There is no far limit.
    pub near: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            fov_y: 45_f32.to_radians(),
            near: 0.1,
        }
    }
}

/// The light of the sun and the sky.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    /// The direction from the ground to the sun. Its length does not matter.
    pub direction: Vec3,
    /// Linear red, green and blue.
    pub color: [f32; 3],
    /// Light that comes from everywhere.
    pub ambient: [f32; 3],
}

impl Default for Sun {
    fn default() -> Self {
        Self {
            direction: Vec3::new(0.4, 1.0, 0.3),
            color: [1.0, 0.96, 0.88],
            ambient: [0.10, 0.13, 0.18],
        }
    }
}

/// The view as the shaders read it. `scene.wgsl` has the same layout.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct View {
    view_projection: Mat4,
    /// Pointing inwards: left, right, bottom, top, near.
    planes: [Vec4; 5],
    camera: Vec3,
    pub(crate) instance_count: u32,
    sun_direction: Vec3,
    padding: f32,
    sun_color: [f32; 4],
    ambient: [f32; 4],
}

impl View {
    /// The view of a camera on a screen of this size.
    pub fn new(camera: &Camera, transform: &Transform, sun: &Sun, size: [u32; 2]) -> Self {
        let aspect = size[0] as f32 / size[1].max(1) as f32;
        // Depth is 1 close by and 0 at infinity, which spreads its precision evenly.
        let projection = perspective_infinite_reverse(camera.fov_y, aspect, camera.near);
        let view_projection = projection * Mat4::from_quat(transform.rotation.inverse());
        let [x, y, z, w] = [0, 1, 2, 3].map(|i| view_projection.row(i));
        Self {
            view_projection,
            planes: [w + x, w - x, w + y, w - y, w - z].map(|p| p / p.truncate().length()),
            camera: transform.translation,
            instance_count: 0,
            sun_direction: sun.direction.normalize_or(Vec3::Y),
            padding: 0.0,
            sun_color: with_padding(sun.color),
            ambient: with_padding(sun.ambient),
        }
    }

    /// Whether any part of a sphere may be in the picture. The culling shader does the same.
    pub fn sees(&self, center: Vec3, radius: f32) -> bool {
        let center = (center - self.camera).extend(1.0);
        self.planes.iter().all(|p| p.dot(center) >= -radius)
    }
}

fn with_padding([r, g, b]: [f32; 3]) -> [f32; 4] {
    [r, g, b, 0.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_sees_what_is_in_front_of_it() {
        let place = Transform::at(Vec3::new(100.0, 0.0, 0.0)).looking_at(Vec3::ZERO);
        let view = View::new(&Camera::default(), &place, &Sun::default(), [200, 100]);
        assert!(view.sees(Vec3::ZERO, 0.0));
        assert!(view.sees(Vec3::NEG_X * 1e6, 0.0));
        assert!(!view.sees(Vec3::X * 101.0, 0.5));
        assert!(view.sees(Vec3::X * 101.0, 2.0));
        // 45 degrees from top to bottom, and twice the tangent to the sides.
        assert!(view.sees(Vec3::Y * 41.0, 0.0) && !view.sees(Vec3::Y * 42.0, 0.0));
        assert!(view.sees(Vec3::Z * 82.0, 0.0) && !view.sees(Vec3::Z * 84.0, 0.0));
    }
}
