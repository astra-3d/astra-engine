//! Good beginnings for some types of games.

use astra_engine::prelude::*;

use crate::ServerSettings;

/// Values that fit a type of game. They are only a beginning: change any of them, or make
/// your own. The engine does not remember which one it was.
///
/// ```
/// use ae_gem_replication::{Preset, Presets};
/// use astra_engine::prelude::*;
///
/// let mut app = App::new();
/// app.preset(Preset {
///     bytes_per_second: 48 * 1024,
///     ..Preset::shooter()
/// });
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset {
    /// Steps of the simulation per second. Server and clients need the same.
    pub tick_rate: TickRate,
    /// See [`ServerSettings::bytes_per_second`].
    pub bytes_per_second: u32,
    /// See [`ServerSettings::focus`].
    pub focus: f32,
}

const fn rate(hz: u32) -> TickRate {
    TickRate::new(hz).expect("a valid rate")
}

impl Preset {
    /// Thousands of units seen from above. What is at the edge of the picture matters nearly
    /// as much as its middle.
    pub const fn strategy() -> Self {
        Self {
            tick_rate: rate(20),
            bytes_per_second: 32 * 1024,
            focus: 3.0,
        }
    }

    /// One character for each player, and crowds. What is close matters most.
    pub const fn mmorpg() -> Self {
        Self {
            tick_rate: rate(20),
            bytes_per_second: 32 * 1024,
            focus: 10.0,
        }
    }

    /// Around a hundred players who aim at each other, some from far away. Everything is as
    /// new as it can be, for more bytes and more work per player.
    pub const fn shooter() -> Self {
        Self {
            tick_rate: rate(60),
            bytes_per_second: 64 * 1024,
            focus: 5.0,
        }
    }
}

/// Adds [`preset`](Self::preset) to an application.
pub trait Presets {
    /// Takes over the values of a preset. Call it on the server and on clients, before
    /// [`protocol`](crate::Replicate::protocol).
    fn preset(&mut self, preset: Preset) -> &mut Self;
}

impl Presets for App {
    fn preset(&mut self, preset: Preset) -> &mut Self {
        let Preset {
            tick_rate,
            bytes_per_second,
            focus,
        } = preset;
        self.set_tick_rate(tick_rate)
            .insert_resource(ServerSettings {
                bytes_per_second,
                focus,
            })
    }
}
