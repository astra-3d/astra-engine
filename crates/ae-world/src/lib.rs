//! Places in the world.
//!
//! # Owns
//!
//! [`Transform`] and [`Sector`], which together are the place of an entity, and
//! [`Position`], the same as one value. Streaming, a spatial index and hierarchies follow.
//!
//! # Does not own
//!
//! Drawing. A server uses this crate too.
//!
//! # Axes and units
//!
//! Metres. The y axis points up, x to the right and z towards the viewer, as in glTF, so
//! something that faces forward looks along negative z.

mod sector;

use ae_ecs::prelude::*;
pub use glam;
use glam::{Affine3A, Quat, Vec3};
pub use sector::{Position, SECTOR_SIZE, Sector, Settle, WorldGem};

/// Where an entity is in its [`Sector`], how it is turned and how large it is.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Sector)]
pub struct Transform {
    /// The place, in metres from the middle of the sector.
    pub translation: Vec3,
    /// The rotation.
    pub rotation: Quat,
    /// The scale along the entity's own axes.
    pub scale: Vec3,
}

impl Transform {
    /// At the origin, not turned, at its own size.
    pub const IDENTITY: Self = Self {
        translation: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };

    /// At a place, not turned, at its own size.
    pub const fn at(translation: Vec3) -> Self {
        Self {
            translation,
            ..Self::IDENTITY
        }
    }

    /// The same place, facing `target` with its head up. Looking straight up or down
    /// leaves the direction of the head to chance.
    #[must_use]
    pub fn looking_at(mut self, target: Vec3) -> Self {
        let forward = (target - self.translation).normalize_or(Vec3::NEG_Z);
        let right = forward.cross(Vec3::Y);
        let right = right.try_normalize().unwrap_or(Vec3::X);
        let up = right.cross(forward);
        self.rotation = Quat::from_mat3(&glam::Mat3::from_cols(right, up, -forward));
        self
    }

    /// The transform as a matrix.
    pub fn matrix(&self) -> Affine3A {
        Affine3A::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_at_turns_the_front_to_the_target() {
        let eye = Vec3::new(3.0, 4.0, 5.0);
        for target in [Vec3::ZERO, Vec3::new(3.0, -9.0, 5.0), Vec3::X * 100.0] {
            let transform = Transform::at(eye).looking_at(target);
            let forward = transform.rotation * Vec3::NEG_Z;
            assert!(
                forward.dot((target - eye).normalize()) > 0.999_9,
                "{target}"
            );
            assert!((transform.rotation.length() - 1.0).abs() < 1e-5);
        }
    }
}
