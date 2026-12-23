//! Small, checked game inputs. No strings or entity lookups in the solver.

use super::{Handle, Playback};
use astra_engine::prelude::*;

/// A typed value for a named parameter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    /// Linear RGB multipliers.
    Rgb([f32; 3]),
    /// A brightness or width multiplier.
    Number(f32),
    /// A sector-relative destination for a bolt.
    Point(Position),
}

/// Effects use their file values unless overridden.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parameters {
    colour: [f32; 3],
    strength: f32,
    size: f32,
    target: Option<Position>,
}

impl Default for Parameters {
    fn default() -> Self {
        Self {
            colour: [1.; 3],
            strength: 1.,
            size: 1.,
            target: None,
        }
    }
}

impl Parameters {
    /// Validate a whole set before replacing any current values.
    /// Names are exact and each can occur only once.
    #[must_use]
    pub fn new(values: &[(&str, Value)]) -> Option<Self> {
        if values.len() > 4 {
            return None;
        }
        let mut result = Self::default();
        let mut seen = 0;
        for &(name, value) in values {
            let bit = match (name, value) {
                ("colour", Value::Rgb(rgb)) if rgb.iter().all(|v| (0.0..=16.).contains(v)) => {
                    result.colour = rgb;
                    1
                }
                ("strength", Value::Number(v)) if (0.0..=8.).contains(&v) => {
                    result.strength = v;
                    2
                }
                ("size", Value::Number(v)) if (0.01..=16.).contains(&v) => {
                    result.size = v;
                    4
                }
                ("target", Value::Point(at)) if super::valid_position(at) => {
                    result.target = Some(at);
                    8
                }
                _ => return None,
            };
            if seen & bit != 0 {
                return None;
            }
            seen |= bit;
        }
        Some(result)
    }
    #[cfg(feature = "network")]
    pub(super) fn multipliers(self) -> ([f32; 3], f32) {
        (self.colour, self.strength)
    }

    /// Linear RGB after applying strength.
    #[must_use]
    pub fn tint(self) -> [f32; 3] {
        self.colour.map(|v| v * self.strength)
    }
    /// Multiplier for diameter or strip width.
    #[must_use]
    pub fn size(self) -> f32 {
        self.size
    }
    /// Override the lightning destination.
    #[must_use]
    pub fn target(self) -> Option<Position> {
        self.target
    }
}

/// How the emitter follows an entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Space {
    /// Move all particles and history with the entity.
    Local,
    /// Move the source. Particles already in flight stay in world space.
    World,
}

/// A socket in metres from the entity origin, before rotation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Attachment {
    /// Entity in this region.
    pub entity: Entity,
    /// Offset in the entity's axes.
    pub offset: Vec3,
    /// Frame for the particles after birth.
    pub space: Space,
}

/// The settings belong to the handle generation that installed them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Controls {
    /// Current appearance and destination.
    pub parameters: Parameters,
    /// None keeps the position in Start.
    pub attachment: Option<Attachment>,
}

impl Playback {
    /// Change a live effect without restarting its clock. A target may be at
    /// most 4096 metres from the original start. Stale handles have no effect.
    /// Replicated starts keep the original parameters and fixed origin.
    pub fn configure(&mut self, handle: Handle, settings: Controls) -> bool {
        let slot = handle.slot as usize;
        let Some((current, start, _)) = self.slots[slot] else {
            return false;
        };
        if current != handle
            || self.server_sample(handle).is_some()
            || settings
                .parameters
                .target
                .is_some_and(|p| (p - start.at).length_squared() > 4096. * 4096.)
            || settings
                .attachment
                .is_some_and(|a| !a.offset.is_finite() || a.offset.length_squared() > 4096. * 4096.)
        {
            return false;
        }
        self.attached -= usize::from(self.settings[slot].attachment.is_some());
        self.attached += usize::from(settings.attachment.is_some());
        self.settings[slot] = settings;
        true
    }

    /// Read a live handle's controls.
    pub fn controls(&self, handle: Handle) -> Option<Controls> {
        let slot = handle.slot as usize;
        (self.slots[slot]?.0 == handle).then_some(self.settings[slot])
    }

    /// The handle used by play.
    pub fn primary(&self) -> Option<Handle> {
        self.slots[0].map(|entry| entry.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EffectId, Start};

    #[test]
    fn bad_values_and_old_handles_cannot_change_a_live_slot() {
        let mut playback = Playback::default();
        let start = Start {
            id: EffectId(1),
            at: Position::default(),
            tick: 0,
        };
        let h = playback.spawn(start, 0).unwrap();
        for pair in [
            ("unknown", Value::Number(1.)),
            ("colour", Value::Number(1.)),
            ("size", Value::Number(f32::INFINITY)),
            ("size", Value::Number(0.)),
            ("colour", Value::Rgb([1., f32::NAN, 0.])),
            ("strength", Value::Number(8.1)),
            (
                "target",
                Value::Point(Position {
                    sector: Sector::ORIGIN,
                    local: Vec3::NAN,
                }),
            ),
        ] {
            assert!(Parameters::new(&[pair]).is_none());
        }
        assert!(Parameters::new(&[("size", Value::Number(1.)); 2]).is_none());
        let set = |x| Controls {
            parameters: Parameters::new(&[
                ("target", Value::Point(start.at + Vec3::X * x)),
                ("strength", Value::Number(2.)),
            ])
            .unwrap(),
            ..Default::default()
        };
        assert!(playback.configure(h, set(4096.)));
        assert!(!playback.configure(h, set(4097.)));
        assert_eq!(playback.controls(h), Some(set(4096.)));
        assert!(playback.cancel(h));
        let next = playback.spawn(start, 0).unwrap();
        assert!(!playback.configure(h, set(1.)));
        assert_eq!(playback.controls(next), Some(Controls::default()));
    }
}
