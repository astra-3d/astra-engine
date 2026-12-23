//! A bounded list of lights chosen by the game for the current view.

use astra_engine_client::prelude::*;
use bytemuck::{Pod, Zeroable};

const LIMIT: usize = 4;

/// Local fill lights for effects that use [scene light](super::VfxAsset::lit).
/// Lights stay in the list until the game clears it.
#[derive(Resource, Default)]
pub struct VfxLights {
    lights: [Option<Lamp>; LIMIT],
}

struct Lamp {
    at: Position,
    radius: f32,
    color: Vec3,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Light {
    place: [f32; 4],
    color: [f32; 4],
}

impl VfxLights {
    /// Remove all lights.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Add a light within 0.01 to 4096 metres of its centre, with linear RGB in 0..=64.
    /// Reject invalid inputs and more than four lights.
    pub fn add(&mut self, at: Position, radius: f32, rgb: [f32; 3]) -> bool {
        if !at.local.is_finite()
            || !(0.01..=4096.).contains(&radius)
            || !rgb.iter().all(|v| (0.0..=64.).contains(v))
        {
            return false;
        }
        let Some(slot) = self.lights.iter_mut().find(|v| v.is_none()) else {
            return false;
        };
        *slot = Some(Lamp {
            at,
            radius,
            color: Vec3::from_array(rgb),
        });
        true
    }

    pub(super) fn relative(&self, camera: Position) -> [Light; LIMIT] {
        self.lights.each_ref().map(|entry| {
            let Some(lamp) = entry else {
                return Light::zeroed();
            };
            Light {
                place: (lamp.at - camera)
                    .extend(1. / lamp.radius.powi(2))
                    .to_array(),
                color: lamp.color.extend(0.).to_array(),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lights_are_bounded_and_relative_to_the_eye() {
        let mut lights = VfxLights::default();
        let eye = Position::new(Sector::new(1_000_000, 0), Vec3::ZERO);
        for value in [-1., f32::NAN, f32::INFINITY, 8192.] {
            assert!(!lights.add(eye, value, [1.; 3]));
            assert!(!lights.add(eye, 1., [value; 3]));
        }
        for _ in 0..LIMIT {
            assert!(lights.add(eye + Vec3::X, 2., [1.; 3]));
        }
        assert!(!lights.add(eye, 1., [1.; 3]));
        assert_eq!(lights.relative(eye)[0].place, [1., 0., 0., 0.25]);
        lights.clear();
        assert_eq!(lights.relative(eye)[0].color, [0.; 4]);
    }
}
