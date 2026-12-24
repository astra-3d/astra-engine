//! Where the picture is taken from, and the light of the sky.

use ae_ecs::prelude::*;
use ae_world::glam::Vec3;
use ae_world::{Sector, Transform};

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

/// On a camera whose picture is taken from somewhere else for now, as by a film. The entity stays
/// where it is, so that nothing that moves the camera has to know about it. It is shown as it is
/// here, also between ticks: whoever sets it does so in each frame.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Elsewhere {
    /// How it sees.
    pub camera: Camera,
    /// Where it is.
    pub sector: Sector,
    /// Where it is there, and how it is turned.
    pub transform: Transform,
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
