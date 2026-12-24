//! Where the picture is taken from, and the light.

use ae_ecs::prelude::*;
use ae_world::glam::camera::rh::proj::directx::perspective_infinite_reverse;
use ae_world::glam::{Mat4, Vec3, Vec4};
use ae_world::{Position, Sector, Transform};
use bytemuck::{Pod, Zeroable};

use crate::{ShadeUniform, SunShade};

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

impl Camera {
    /// The direction in which a pixel of the picture is seen, relative to the camera. Turn
    /// it by the camera's rotation to get one in the world. `pixel` counts from the top
    /// left corner.
    pub fn ray(&self, size: [u32; 2], pixel: [f32; 2]) -> Vec3 {
        let [width, height] = size.map(|side| side.max(1) as f32);
        let up = (self.fov_y / 2.0).tan();
        let x = (2.0 * pixel[0] / width - 1.0) * up * width / height;
        let y = (1.0 - 2.0 * pixel[1] / height) * up;
        Vec3::new(x, y, -1.0).normalize()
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

/// What a camera sees.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// Everything is drawn relative to the middle of this sector.
    pub(crate) sector: Sector,
    pub(crate) uniform: ViewUniform,
    rays: Rays,
}

/// The directions in which the pixels of a picture look, for passes that cover the screen.
///
/// `corner + across * x + down * y` is the way through a place of the picture that counts
/// from 0 to 1 from the top left. Something with depth `d` is `near / d` times this way from
/// the camera.
#[derive(Clone, Copy, Debug)]
pub struct Rays {
    /// The way through the top left corner.
    pub corner: Vec3,
    /// From there to the top right corner.
    pub across: Vec3,
    /// From there to the bottom left corner.
    pub down: Vec3,
    /// The distance in metres at which depth is 1.
    pub near: f32,
}

/// The view as the shaders read it. `scene.wgsl` has the same layout.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct ViewUniform {
    view_projection: Mat4,
    /// Pointing inwards: left, right, bottom, top, near.
    planes: [Vec4; 5],
    /// Relative to the middle of the sector.
    camera: Vec3,
    pub(crate) instance_count: u32,
    sun_direction: Vec3,
    /// How large a pixel is at a distance of one metre, in metres.
    pub(crate) detail: f32,
    sun_color: [f32; 4],
    ambient: [f32; 4],
    pub(crate) shade: ShadeUniform,
}

impl View {
    /// The view of a camera on a screen of this size.
    pub fn new(
        camera: &Camera,
        (sector, transform): (Sector, &Transform),
        sun: &Sun,
        size: [u32; 2],
    ) -> Self {
        let aspect = size[0] as f32 / size[1].max(1) as f32;
        // Depth is 1 close by and 0 at infinity, which spreads its precision evenly.
        let projection = perspective_infinite_reverse(camera.fov_y, aspect, camera.near);
        let view_projection = projection * Mat4::from_quat(transform.rotation.inverse());
        let [x, y, z, w] = [0, 1, 2, 3].map(|i| view_projection.row(i));
        let uniform = ViewUniform {
            view_projection,
            planes: [w + x, w - x, w + y, w - y, w - z].map(|p| p / p.truncate().length()),
            camera: transform.translation,
            instance_count: 0,
            sun_direction: sun.direction.normalize_or(Vec3::Y),
            detail: 2.0 * (camera.fov_y / 2.0).tan() / size[1].max(1) as f32,
            sun_color: with_padding(sun.color),
            ambient: with_padding(sun.ambient),
            shade: ShadeUniform::default(),
        };
        let turn = |x, y, z| transform.rotation * Vec3::new(x, y, z);
        let up = (camera.fov_y / 2.0).tan();
        let rays = Rays {
            corner: turn(-up * aspect, up, -1.0),
            across: turn(2.0 * up * aspect, 0.0, 0.0),
            down: turn(0.0, -2.0 * up, 0.0),
            near: camera.near,
        };
        Self {
            sector,
            uniform,
            rays,
        }
    }

    /// The same view under something that takes sunlight away.
    #[must_use]
    pub fn with_shade(mut self, shade: &SunShade) -> Self {
        self.uniform.shade = shade.uniform(self.position());
        self
    }

    /// The directions in which its pixels look.
    pub fn rays(&self) -> Rays {
        self.rays
    }

    /// Where the picture is taken from.
    pub fn position(&self) -> Position {
        Position {
            sector: self.sector,
            local: self.uniform.camera,
        }
    }

    /// The bytes of `View` in [`SCENE_WGSL`](crate::SCENE_WGSL), which needs
    /// [`SHADE_WGSL`](crate::SHADE_WGSL), for the uniform buffer of a
    /// pass of your own. Its places are relative to the middle of the camera's sector.
    pub fn uniform(&self) -> &[u8] {
        bytemuck::bytes_of(&self.uniform)
    }

    /// Pointing inwards, relative to the camera: left, right, bottom, top, near.
    pub(crate) fn planes(&self) -> &[Vec4; 5] {
        &self.uniform.planes
    }

    /// Whether any part of a sphere may be in the picture. The culling shader does the same.
    pub fn sees(&self, sector: Sector, center: Vec3, radius: f32) -> bool {
        let center = center - self.uniform.camera + sector.way_from(self.sector);
        let center = center.extend(1.0);
        self.uniform.planes.iter().all(|p| p.dot(center) >= -radius)
    }
}

fn with_padding([r, g, b]: [f32; 3]) -> [f32; 4] {
    [r, g, b, 0.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rays_go_through_the_pixels_they_name() {
        let camera = Camera::default();
        let place = Transform::at(Vec3::new(3.0, 4.0, 5.0)).looking_at(Vec3::X);
        let size = [400, 300];
        let view = View::new(&camera, (Sector::ORIGIN, &place), &Sun::default(), size);
        for pixel in [[200.0, 150.0], [0.0, 0.0], [390.0, 20.0]] {
            let way = place.rotation * camera.ray(size, pixel) * 50.0;
            let on_screen = view.uniform.view_projection.project_point3(way);
            let x = (on_screen.x + 1.0) * 200.0;
            let y = (1.0 - on_screen.y) * 150.0;
            assert!(
                (x - pixel[0]).abs() < 0.01 && (y - pixel[1]).abs() < 0.01,
                "{x} {y}"
            );
            let Rays {
                corner,
                across,
                down,
                near,
            } = view.rays();
            let ray = corner + across * (pixel[0] / 400.0) + down * (pixel[1] / 300.0);
            assert!((ray * (near / on_screen.z) - way).length() < 0.01);
        }
    }

    #[test]
    fn a_camera_sees_what_is_in_front_of_it() {
        let place = Transform::at(Vec3::new(100.0, 0.0, 0.0)).looking_at(Vec3::ZERO);
        let view = View::new(
            &Camera::default(),
            (Sector::new(5, 5), &place),
            &Sun::default(),
            [200, 100],
        );
        assert_eq!(view.position().local, place.translation);
        let sees = |center, radius| view.sees(Sector::new(5, 5), center, radius);
        assert!(sees(Vec3::ZERO, 0.0));
        assert!(sees(Vec3::NEG_X * 1e6, 0.0));
        assert!(!sees(Vec3::X * 101.0, 0.5));
        assert!(sees(Vec3::X * 101.0, 2.0));
        // 45 degrees from top to bottom, and twice the tangent to the sides.
        assert!(sees(Vec3::Y * 41.0, 0.0) && !sees(Vec3::Y * 42.0, 0.0));
        assert!(sees(Vec3::Z * 82.0, 0.0) && !sees(Vec3::Z * 84.0, 0.0));
        // The middle of the next sector is 924 metres behind the camera.
        let next = Sector::new(6, 5);
        assert!(!view.sees(next, Vec3::ZERO, 900.0) && view.sees(next, Vec3::ZERO, 950.0));
    }
}
