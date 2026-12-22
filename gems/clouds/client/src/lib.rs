//! Clouds with a volume: seen from the ground, from above and from within, with their
//! shade on the land and shafts of light in the haze.
//!
//! ```no_run
//! use ae_gem_atmosphere_client::AtmosphereGem;
//! use ae_gem_clouds_client::{CloudGem, Clouds};
//! use astra_engine_client::prelude::*;
//!
//! fn weather(mut clouds: ResMut<Clouds>) {
//!     *clouds = Clouds::STORM;
//! }
//!
//! App::new()
//!     .add_gem(ClientGem::default())
//!     .add_gem(AtmosphereGem)
//!     .add_gem(CloudGem::default())
//!     .add_systems(Startup, weather)
//!     .run();
//! ```
//!
//! [`Clouds`] is the weather. Change it at any time and as often as you like. To go from one
//! weather to another, set it to [`Clouds::blend`] of both in every frame for a minute or so.
//! [`CloudMap`] paints clouds where a level needs them.
//!
//! # Network
//!
//! Nothing here replicates or persists. For the same sky everywhere, a game sends
//! [`Clouds`] when the weather changes, and [`CloudDrift`] now and then.

mod draw;

use ae_gem_atmosphere_client::{AirLight, AirStartup, Atmosphere, AtmosphereGem};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Image, RenderSet, ShadeArea, SunShade, View};

/// Adds clouds. Needs the sky from [`AtmosphereGem`].
#[derive(Clone, Copy, Debug, Default)]
pub struct CloudGem {
    /// How much work goes into them. Change the resource [`CloudQuality`] later.
    pub quality: CloudQuality,
}

/// How much work goes into clouds. They have the same places and shapes in all.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CloudQuality {
    /// For weak devices.
    Low,
    /// For playing.
    #[default]
    High,
    /// For pictures and films.
    Film,
}

/// The weather. All numbers without a unit go from 0 to 1.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Clouds {
    /// How much of the sky has clouds. At 0 there are none, and they cost nothing.
    pub coverage: f32,
    /// Their form: 0 is a flat layer, 0.5 heaps, 1 towers with an anvil. Places differ from
    /// each other around this.
    pub kind: f32,
    /// How dark and heavy they are.
    pub rain: f32,
    /// How quickly light is lost in them, per metre. Real clouds have 0.02 to 0.1.
    pub density: f32,
    /// How high the bottom is, in metres.
    pub bottom: f32,
    /// How far they reach up from there at most, in metres.
    pub thick: f32,
    /// How much thin ice there is high over them.
    pub ice: f32,
    /// How high that is, in metres.
    pub ice_altitude: f32,
    /// Metres per second along x and z.
    pub wind: [f32; 2],
}

impl Clouds {
    /// Only a little ice high up.
    pub const CLEAR: Self = Self {
        coverage: 0.0,
        kind: 0.45,
        rain: 0.0,
        density: 0.05,
        bottom: 1_600.0,
        thick: 1_600.0,
        ice: 0.35,
        ice_altitude: 8_500.0,
        wind: [8.0, 3.0],
    };

    /// Single white heaps on a summer's day.
    pub const FAIR: Self = Self {
        coverage: 0.5,
        ice: 0.45,
        ..Self::CLEAR
    };

    /// Large heaps with some blue between them.
    pub const BROKEN: Self = Self {
        coverage: 0.64,
        kind: 0.5,
        thick: 2_200.0,
        ice: 0.5,
        ..Self::CLEAR
    };

    /// A closed gray layer.
    pub const OVERCAST: Self = Self {
        coverage: 0.88,
        kind: 0.12,
        rain: 0.5,
        density: 0.08,
        thick: 2_600.0,
        ice: 0.0,
        ..Self::CLEAR
    };

    /// Dark towers.
    pub const STORM: Self = Self {
        coverage: 0.68,
        kind: 0.9,
        rain: 0.8,
        density: 0.07,
        bottom: 1_100.0,
        thick: 6_500.0,
        ice: 0.3,
        ice_altitude: 10_000.0,
        wind: [16.0, 6.0],
    };

    /// The weather between this and another one, which is reached at `part` 1.
    #[must_use]
    pub fn blend(&self, other: &Self, part: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * part.clamp(0.0, 1.0);
        Self {
            coverage: mix(self.coverage, other.coverage),
            kind: mix(self.kind, other.kind),
            rain: mix(self.rain, other.rain),
            density: mix(self.density, other.density),
            bottom: mix(self.bottom, other.bottom),
            thick: mix(self.thick, other.thick),
            ice: mix(self.ice, other.ice),
            ice_altitude: mix(self.ice_altitude, other.ice_altitude),
            wind: [
                mix(self.wind[0], other.wind[0]),
                mix(self.wind[1], other.wind[1]),
            ],
        }
    }

    /// Roughly how much of the sky is hidden behind them.
    fn hidden(&self) -> f32 {
        let part = ((self.coverage + self.rain * 0.12 - 0.5) / 0.35).clamp(0.0, 1.0);
        part * part * (3.0 - 2.0 * part)
    }
}

impl Default for Clouds {
    fn default() -> Self {
        Self::FAIR
    }
}

/// How far the wind has carried the clouds. The gem moves it by [`Clouds::wind`]. Two players
/// with the same values and the same [`Clouds`] see the same sky.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct CloudDrift {
    /// In metres along x and z.
    pub moved: [f64; 2],
    /// How many seconds clouds have changed their shape for.
    pub age: f64,
}

/// Paints the weather of a part of the world. Insert it as a resource.
#[derive(Resource, Clone, Debug)]
pub struct CloudMap {
    /// Red is [`Clouds::coverage`] of the place, green [`Clouds::kind`], blue
    /// [`Clouds::rain`], and alpha how much of this replaces the usual weather. x goes to the
    /// right and z down. Make it with [`ImageKind::Data`], and with alpha 0 at the edge.
    ///
    /// [`ImageKind::Data`]: astra_engine_client::render::ImageKind::Data
    pub image: Image,
    /// Where the middle of the image is. It stays there, and the wind blows through it.
    pub middle: Position,
    /// How many metres wide and long the image is.
    pub size: f32,
}

impl Gem for CloudGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn requires(&self, needs: &mut Requirements) {
        needs.gem::<AtmosphereGem>();
    }

    fn build(&self, app: &mut App) {
        app.insert_resource(self.quality)
            .init_resource::<Clouds>()
            .init_resource::<CloudDrift>()
            .add_systems(RenderStartup, draw::start.after(AirStartup))
            .add_systems(
                Render,
                (
                    drift,
                    hide_sky.before(AirLight),
                    place_shade,
                    draw::bring_map,
                )
                    .in_set(RenderSet::Prepare),
            );
    }
}

/// Around the camera, texels of the shade and of the light in clouds are this many metres
/// wide, times 2 and divided by their number along a side.
const SPREAD: f32 = 10_000.0;

fn drift(time: Res<FrameTime>, clouds: Res<Clouds>, mut drift: ResMut<CloudDrift>) {
    let seconds = time.delta.as_secs_f64();
    if seconds > 0.0 {
        for (moved, wind) in drift.moved.iter_mut().zip(clouds.wind) {
            *moved += f64::from(wind) * seconds;
        }
        drift.age += seconds;
    }
}

/// Tells the sky how much of it is hidden, in steps that nobody sees.
fn hide_sky(world: &mut World) {
    let height = View::of_frame(world, [1, 1]).map_or(0.0, |view| view.position().local.y);
    let clouds = world.resource::<Clouds>();
    // Over them, the sky is clear.
    let over = ((height - clouds.bottom) / (clouds.thick * 0.5).max(1.0)).clamp(0.0, 1.0);
    let hidden = (clouds.hidden() * (1.0 - over) * 256.0).round() / 256.0;
    let mut atmosphere = world.resource_mut::<Atmosphere>();
    if atmosphere.overcast != hidden {
        atmosphere.overcast = hidden;
    }
}

fn place_shade(world: &mut World) {
    let Some(view) = View::of_frame(world, [1, 1]) else {
        return;
    };
    let clouds = *world.resource::<Clouds>();
    let has_clouds = clouds.coverage > 0.0 || world.contains_resource::<CloudMap>();
    let mut center = view.position();
    center.local.y = clouds.bottom;
    world.resource_mut::<SunShade>().area = has_clouds.then_some(ShadeArea {
        center,
        thick: clouds.thick,
        spread: SPREAD,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_changes_smoothly() {
        let (a, b) = (Clouds::FAIR, Clouds::STORM);
        assert_eq!(a.blend(&b, 0.0), a);
        assert_eq!(a.blend(&b, 1.0).thick, b.thick);
        assert_eq!(a.blend(&b, 7.0).coverage, b.coverage);
        let half = a.blend(&b, 0.5);
        assert!((half.bottom - 1_350.0).abs() < 0.01 && half.kind > a.kind);
        assert_eq!(Clouds::CLEAR.hidden(), 0.0);
        assert!(Clouds::OVERCAST.hidden() > 0.95);
    }
}
