//! How much of the sea is in waves of which length and direction.
//!
//! From measurements of real seas: JONSWAP for the lengths, and Donelan and Banner for the
//! directions, both as given by C. Horvath, "Empirical directional wave spectra for computer
//! graphics", 2015.

use std::f64::consts::PI;

use astra_engine::prelude::*;

pub(crate) const GRAVITY: f64 = 9.81;

/// How the sea is meant to be.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Sea {
    /// Where the wind blows to, along x and z, in metres per second. 3 is calm, 10 is fresh,
    /// and 22 is a storm.
    pub wind: [f32; 2],
    /// Over how many kilometres of water the wind has blown. More makes longer and higher
    /// waves. A bay has 10, an ocean 500.
    pub fetch: f32,
    /// The height of the water without waves, in metres.
    pub level: f32,
    /// How sharp the crests are, from 0 for round ones to 1.
    pub sharpness: f32,
}

impl Default for Sea {
    fn default() -> Self {
        Self {
            wind: [8.0, 3.0],
            fetch: 200.0,
            level: 0.0,
            sharpness: 1.0,
        }
    }
}

impl Sea {
    /// The waves that this wind makes, or `None` if it is too weak or not a number.
    pub fn spectrum(&self) -> Option<Spectrum> {
        let [x, z] = self.wind.map(f64::from);
        let speed = x.hypot(z).min(60.0);
        let fetch = f64::from(self.fetch) * 1000.0;
        // Slower wind makes no waves of 8 m. This also leaves out NaN.
        if !(speed > 0.5 && fetch > 0.0 && fetch.is_finite()) {
            return None;
        }
        Some(Spectrum {
            towards: z.atan2(x),
            peak: 22.0 * (GRAVITY * GRAVITY / (speed * fetch)).cbrt(),
            strength: 0.076 * (speed * speed / (fetch * GRAVITY)).powf(0.22),
        })
    }
}

/// The energy of waves that a wind has made. Drawing needs it for waves that are not in
/// [`Waves`](crate::Waves).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spectrum {
    /// The direction of the wind, as an angle from x to z.
    pub towards: f64,
    /// The frequency with the most energy, in radians per second.
    pub peak: f64,
    /// How much energy there is in all.
    pub strength: f64,
}

impl Spectrum {
    /// The mean square of the height, per octave of the wave number divided by ln 2, for all
    /// directions together. `number` is 2π divided by the length.
    pub fn energy(&self, number: f64) -> f64 {
        let frequency = (GRAVITY * number).sqrt();
        let ratio = frequency / self.peak;
        let width = if ratio <= 1.0 { 0.07 } else { 0.09 };
        let top = 3.3_f64.powf((-(ratio - 1.0).powi(2) / (2.0 * width * width)).exp());
        let per_frequency = self.strength * GRAVITY * GRAVITY / frequency.powi(5)
            * (-1.25 / ratio.powi(4)).exp()
            * top;
        per_frequency * frequency / 2.0
    }

    /// Which share of the waves with this number goes into `direction`, per radian.
    pub fn share(&self, number: f64, direction: f64) -> f64 {
        let ratio = (GRAVITY * number).sqrt() / self.peak;
        let narrow = if ratio < 0.95 {
            2.61 * ratio.powf(1.3)
        } else if ratio < 1.6 {
            2.28 * ratio.powf(-1.3)
        } else {
            10_f64.powf(-0.4 + 0.8393 * (-0.567 * 2.0 * ratio.ln()).exp())
        };
        let turn = (direction - self.towards + PI).rem_euclid(2.0 * PI) - PI;
        narrow / (2.0 * (narrow * PI).tanh()) / (narrow * turn).cosh().powi(2)
    }
}
