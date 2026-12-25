//! Where the picture is taken from, and the light.

use ae_look::{Camera, Sun};
use ae_world::glam::camera::rh::proj::directx::perspective_infinite_reverse;
use ae_world::glam::{Mat4, Vec3, Vec4};
use ae_world::{Position, SECTOR_SIZE, Sector, Transform};
use bytemuck::{Pod, Zeroable};

use crate::{ShadeUniform, SunShade, Surroundings};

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
    pub(crate) view_projection: Mat4,
    /// Pointing inwards: left, right, bottom, top, near.
    pub(crate) planes: [Vec4; 5],
    /// Relative to the middle of the sector.
    camera: Vec3,
    pub(crate) instance_count: u32,
    pub(crate) sun_direction: Vec3,
    /// How large a pixel is at a distance of one metre, in metres.
    pub(crate) detail: f32,
    pub(crate) sun_color: [f32; 3],
    /// Seconds that the game has shown.
    pub(crate) time: f32,
    ambient: [f32; 3],
    /// How far materials can move corners at most, in metres.
    pub(crate) reach: f32,
    /// The place of the camera in the world, which begins again after [`AROUND`] metres.
    origin: [f32; 3],
    /// 1 if there is a picture of the sky, or 0.
    mirrors: f32,
    /// The light that the ground sends up.
    ground: [f32; 3],
    /// 1 if there is haze, or 0.
    hazes: f32,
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
            sun_color: sun.color,
            time: 0.0,
            ambient: sun.ambient,
            reach: 0.0,
            origin: around(sector, transform.translation),
            mirrors: 0.0,
            ground: [0.0; 3],
            hazes: 0.0,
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

    /// The same view under a sky, and in haze.
    #[must_use]
    pub fn with_surroundings(mut self, around: &Surroundings) -> Self {
        let (ground, [has_sky, has_haze]) = around.of_view();
        self.uniform.ground = ground;
        self.uniform.mirrors = f32::from(has_sky);
        self.uniform.hazes = f32::from(has_haze);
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

    /// About how many pixels something of a length has at a place, so that work can be saved for
    /// what is small in the picture.
    pub fn pixels(&self, sector: Sector, center: Vec3, length: f32) -> f32 {
        let way = center - self.uniform.camera + sector.way_from(self.sector);
        length / (way.length() * self.uniform.detail).max(1e-6)
    }
}

/// After so many metres, the places that materials get begin again. Numbers of 32 bits are good to
/// 4 mm until there.
const AROUND: f64 = 65_536.0;

fn around(sector: Sector, local: Vec3) -> [f32; 3] {
    let size = f64::from(SECTOR_SIZE);
    let along = |index: i32, local: f32| {
        // Exact, as both are whole parts of a power of two.
        let start = (f64::from(index) * size).rem_euclid(AROUND);
        let start = if start >= AROUND / 2.0 {
            start - AROUND
        } else {
            start
        };
        (start + f64::from(local)) as f32
    };
    [along(sector.x, local.x), local.y, along(sector.z, local.z)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twice_as_far_away_is_half_as_large() {
        let camera = Camera::default();
        let place = Transform::at(Vec3::ZERO).looking_at(Vec3::NEG_Z);
        let view = View::new(
            &camera,
            (Sector::ORIGIN, &place),
            &Sun::default(),
            [400, 300],
        );
        let at = |z: f32| view.pixels(Sector::ORIGIN, Vec3::NEG_Z * z, 1.0);
        assert!((at(10.0) / at(20.0) - 2.0).abs() < 1e-4);
        // As large as the picture is high where it is as high as that.
        let ray = camera.ray([400, 300], [200.0, 0.0]);
        let high = 2.0 * ray.y / -ray.z * 10.0;
        assert!((at(10.0) * high - 300.0).abs() < 3.0, "{}", at(10.0) * high);
    }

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
