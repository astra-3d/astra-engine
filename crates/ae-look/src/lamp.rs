//! Lights with a place.

use ae_ecs::prelude::*;
use ae_world::Transform;

/// A lamp that shines to all sides from the place of its [`Transform`].
///
/// The scale of the transform does not matter. With [`Smooth`](crate::Smooth) it moves
/// smoothly between ticks, like a mesh.
///
/// Values that make no sense do no harm: a lamp whose place or numbers are not finite is dark,
/// and others are brought into the limits that are named here.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Transform)]
pub struct PointLight {
    /// Linear red, green and blue.
    pub color: [f32; 3],
    /// How bright a white surface is that faces the lamp at a distance of 1 m, in the unit of
    /// [`Sun::color`](crate::Sun::color). It falls with the square of the distance: with 9, a
    /// surface 3 m away is as bright as in a sun of brightness 1. From 0 to 10 million.
    ///
    /// The nights of games are much brighter than real ones, so do not convert from lumens.
    /// With the night of the atmosphere gem, a lantern has about 0.3, a street lamp 2 to 5 and
    /// a floodlight of a harbour 50.
    pub strength: f32,
    /// Where the light ends, in metres, up to 100 km. It gets weaker towards that and is
    /// exactly 0 there. Lamps with a short range are cheaper.
    pub range: f32,
    /// The size of what shines, as the radius of a ball in metres, from 1 mm on. Shine on
    /// smooth surfaces gets this wide.
    pub radius: f32,
}

impl Default for PointLight {
    fn default() -> Self {
        Self {
            color: [1.0, 0.78, 0.52],
            strength: 3.0,
            range: 20.0,
            radius: 0.1,
        }
    }
}

/// A lamp that shines in a cone, along the negative z axis of its [`Transform`], as a camera
/// looks. The rest is as for a [`PointLight`].
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Transform)]
pub struct SpotLight {
    /// Linear red, green and blue.
    pub color: [f32; 3],
    /// How bright a white surface is that faces the lamp at a distance of 1 m, in the middle
    /// of the cone. A narrower cone does not make it brighter.
    pub strength: f32,
    /// Where the light ends, in metres.
    pub range: f32,
    /// The radius of what shines, in metres.
    pub radius: f32,
    /// The angle from the middle of the cone up to which it is fully bright, in radians.
    pub inner: f32,
    /// The angle from the middle at which the light has become 0, in radians. Up to a quarter
    /// turn, and always a little more than `inner`.
    pub outer: f32,
}

impl Default for SpotLight {
    fn default() -> Self {
        let PointLight {
            color,
            strength,
            range,
            radius,
        } = PointLight::default();
        Self {
            color,
            strength,
            range,
            radius,
            inner: 20_f32.to_radians(),
            outer: 35_f32.to_radians(),
        }
    }
}
