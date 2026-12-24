//! Draws the [`Sea`], lakes and rivers, with the light of the sun and the sky on it.
//!
//! ```no_run
//! use ae_gem_atmosphere_client::AtmosphereGem;
//! use ae_gem_water_client::{Sea, WaterGem, WaterViewGem};
//! use astra_engine_client::prelude::*;
//!
//! fn storm(mut sea: ResMut<Sea>) {
//!     sea.wind = [20.0, 9.0];
//! }
//!
//! App::new()
//!     .add_gem(ClientGem::default())
//!     .add_gem(AtmosphereGem)
//!     .add_gem(WaterGem)
//!     .add_gem(WaterViewGem)
//!     .add_systems(Startup, storm)
//!     .run();
//! ```
//!
//! Waves that are too small for a pixel become roughness, and nothing depends on earlier
//! frames. So water that is far away gets calm and does not glitter in single pixels.
//!
//! # Network
//!
//! Nothing here replicates or persists. For the same waves everywhere, a client sets
//! [`SeaTime`] to the time of the server, and [`Sea`] to its sea.

mod bottom;
mod caustics;
mod draw;
mod dry;
mod foam;
mod glass;
mod lakes;
mod sand;
mod select;
mod shafts;
mod slopes;
mod spray;
#[cfg(test)]
mod surf;
mod under;
mod wake;
mod wash;

pub use ae_gem_water::*;
// The engine has something else with this name.
pub use ae_gem_water::Detail;
use astra_engine_client::prelude::*;
use astra_engine_client::render::RenderSet;

use ae_gem_atmosphere_client::{AirStartup, AtmosphereGem};
pub use draw::{UNDER_PASS, WATER_PASS};
pub use wake::{KeepsWaterOut, Trail, Wake};

/// Draws the [`Sea`] of the [`WaterGem`].
#[derive(Clone, Copy, Debug, Default)]
pub struct WaterViewGem;

/// How long the waves have run. The gem lets it go on with every frame.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeaTime(pub std::time::Duration);

/// How a lake or a river looks, if it is not as [`WaterLook`] says. For the entity that has the
/// [`Lake`] or the [`River`].
///
/// `see_through`, `foam_amount` and what is behind it are always those of the resource.
/// `spray` applies only to the sea.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct OwnLook(pub WaterLook);

/// The light that comes out of the water.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct WaterLook {
    /// The part of the light that deep water sends back up. Clear oceans are blue, and coasts
    /// with algae are green.
    pub deep: [f32; 3],
    /// The light that comes through crests when the sun is behind them.
    pub crest: [f32; 3],
    /// The colour of foam.
    pub foam: [f32; 3],
    /// How much foam there is, as a multiple of what is on real seas with this wind.
    pub foam_amount: f32,
    /// Strength of surface froth and drops at beach impacts. From 0 (off) to 2, normally 1.
    pub spray: f32,
    /// Whether the water close to the camera really flows: it breaks, runs up the beach, drains and
    /// slows down the next wave. Without it, the shore shows only the formula that servers know.
    pub flows: bool,
    /// Whether one can see into the water. Without it water costs less, and hides everything
    /// that is in it from an eye above.
    pub see_through: bool,
    /// The part of red, green and blue light that a metre of water takes. Clear water takes
    /// red first, and murky water takes all.
    pub absorb: [f32; 3],
    /// The light that fills the water around an eye that is in it, for a white sky.
    pub glow: [f32; 3],
    /// How strong the pattern of light on the ground is. 1 is what the waves make of it.
    pub caustics: f32,
    /// How strong shafts of light in the water are. 1 is what the waves make of them.
    pub shafts: f32,
    /// The part of red, green and blue light that a metre of water turns aside. It makes things
    /// fade into the colour of the water. In clear water one sees about four divided by this and
    /// [`WaterLook::absorb`] far.
    pub scatter: [f32; 3],
    /// How far an eye in the water gets used to there being less light the deeper it is: 0 not
    /// at all, and with 1 all depths are equally bright.
    pub adapt: f32,
    /// How many small things float in the water, up to 1.
    pub motes: f32,
    /// How strong the ripples and patches in the sand on the bed of the sea are, for an eye under
    /// water. 0 leaves the land as it is, which is right if its own textures have them.
    pub sand: f32,
}

impl Default for WaterLook {
    fn default() -> Self {
        Self {
            deep: [0.004, 0.036, 0.058],
            crest: [0.010, 0.090, 0.080],
            foam: [0.78, 0.80, 0.81],
            foam_amount: 1.0,
            spray: 1.0,
            flows: true,
            see_through: true,
            absorb: [0.34, 0.064, 0.046],
            glow: [0.031, 0.112, 0.166],
            caustics: 1.0,
            shafts: 1.0,
            scatter: [0.045, 0.048, 0.052],
            adapt: 0.85,
            motes: 1.0,
            sand: 1.0,
        }
    }
}

impl Gem for WaterViewGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn requires(&self, needs: &mut Requirements) {
        needs.gem::<WaterGem>();
        needs.gem::<AtmosphereGem>();
    }

    fn build(&self, app: &mut App) {
        app.init_resource::<SeaTime>()
            .init_resource::<WaterLook>()
            .add_systems(RenderStartup, draw::start.after(AirStartup))
            .add_systems(
                Render,
                (go_on, wake::remember).chain().in_set(RenderSet::Prepare),
            );
    }
}

fn go_on(time: Res<FrameTime>, mut sea: ResMut<SeaTime>, mut moment: ResMut<Moment>) {
    if !time.delta.is_zero() {
        sea.0 += time.delta;
    }
    // What floats asks for the water of the same moment.
    let now = Moment::after(sea.0);
    if *moment != now {
        *moment = now;
    }
}
