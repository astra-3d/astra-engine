//! Sky, sun and haze, computed from what air does to light.
//!
//! ```no_run
//! use ae_gem_atmosphere_client::{Atmosphere, AtmosphereGem, sun_direction};
//! use astra_engine_client::prelude::*;
//!
//! fn evening(mut sun: ResMut<Sun>) {
//!     sun.direction = sun_direction(18.5, 45.0, 15.0);
//! }
//!
//! App::new()
//!     .add_gem(ClientGem::default())
//!     .add_gem(AtmosphereGem)
//!     .add_systems(Startup, evening)
//!     .run();
//! ```
//!
//! The game moves [`Sun::direction`], and this gem sets the other values of the [`Sun`] from
//! it: the colour of the sun and the light of the sky. By [`Atmosphere::adapt`] it also sets
//! [`Look::exposure`], as eyes get used to the dark.
//!
//! # Network
//!
//! Nothing here replicates or persists. A game that wants the same time of day for everyone
//! sends the time and calls [`sun_direction`] with it.

mod air;
mod draw;
mod skybox;

use astra_engine_client::prelude::*;
use astra_engine_client::render::{Look, RenderSet, SHADE_WGSL, SceneStartup, Surroundings, Wgsl};

use air::{Air, Tables};
pub use draw::{AIR_PASS, AirOnGpu, SKY_PASS, SkyCover};
pub use skybox::{SkyImage, SkyImageError, Skybox, SkyboxPlace};

/// The shader parts for reading [`AirOnGpu`], which is bind group 0.
///
/// They have `air`, with the camera and the sun, `sky_light` for the light from a direction,
/// `sky_light_below` for the same as seen from the ground and under clouds, for reflections,
/// `sky_light_below_blurred` for its average around a direction, `sky_light_from` for the same
/// as seen from a place on the water, `sun_at` for the colour of the sun at a height, and `haze_before` for the haze in front of
/// something.
pub const AIR_WGSL: [Wgsl; 3] = [SHADE_WGSL, draw::AIR, draw::READ];

/// The part of `RenderStartup` that creates [`AirOnGpu`].
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct AirStartup;

/// The part of `RenderSet::Prepare` that sets the [`Sun`] and the exposure.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct AirLight;

/// Adds sky, sun and haze.
#[derive(Clone, Copy, Debug, Default)]
pub struct AtmosphereGem;

/// What the air is like. Change it at any time.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Atmosphere {
    /// The sun outside of the air. With the default, a white wall at noon has a brightness
    /// of about 1.
    pub sun: [f32; 3],
    /// How much dust and mist there is. With 1, the air is as clear as on a mountain. With 20
    /// one sees about 40 km far, and with 100 about 9 km. A change takes some 30 ms, so do not
    /// change it in every frame.
    pub haze: f32,
    /// The colour of the ground that is seen where nothing is drawn, below the horizon.
    pub ground: [f32; 3],
    /// Makes the blue of the sky and of the haze brighter by day, but not the light that comes
    /// from it. With [1, 1, 1] the sky is as dark a blue as over high mountains.
    pub tint: [f32; 3],
    /// Light that is there at night too.
    pub night: [f32; 3],
    /// How far exposure follows the light: 0 leaves [`Look::exposure`] alone, and with 1 all
    /// times of the day are equally bright.
    pub adapt: f32,
    /// How much of the sky clouds hide, from 0 to 1. The gem with the clouds sets it. The
    /// light from above turns gray with it.
    pub overcast: f32,
}

impl Default for Atmosphere {
    fn default() -> Self {
        Self {
            sun: [1.2, 1.2, 1.2],
            haze: 1.0,
            ground: [0.08, 0.10, 0.07],
            tint: [2.4, 2.8, 2.1],
            night: [0.004, 0.006, 0.012],
            adapt: 0.75,
            overcast: 0.0,
        }
    }
}

/// How much of the light of a clear day there is under a closed layer of clouds.
const OVERCAST_LIGHT: f32 = 0.22;

/// Exposure is never raised further than this.
const MOST_EXPOSURE: f32 = 16.0;

/// A white surface that faces a sun at noon would be this bright. Hardly anything is that
/// white, so the picture as a whole is as light as a photograph.
const BRIGHT: f32 = 1.6;

/// How much things face the sun at least, on average, for the exposure.
const LEAST_FACING: f32 = 0.7;

/// The exposure also looks at the sun this high up, in kilometres, and so much.
const EXPOSED_HEIGHT: f32 = 4.0;
const HIGH_PART: f32 = 0.6;

/// The direction to the sun, for [`Sun::direction`].
///
/// - `hour` goes from 0 to 24, and at 12 the sun is highest.
/// - `latitude` in degrees: 0 at the equator, and 90 at the north pole.
/// - `season` in degrees: 23.4 is midsummer in the north, 0 spring and autumn, and -23.4
///   midwinter.
///
/// East is along x, and north against z.
pub fn sun_direction(hour: f32, latitude: f32, season: f32) -> Vec3 {
    let (sin_turn, cos_turn) = ((hour - 12.0) * 15.0).to_radians().sin_cos();
    let (sin_place, cos_place) = latitude.to_radians().sin_cos();
    let (sin_season, cos_season) = season.to_radians().sin_cos();
    let north = cos_place * sin_season - sin_place * cos_season * cos_turn;
    let up = sin_place * sin_season + cos_place * cos_season * cos_turn;
    Vec3::new(-cos_season * sin_turn, up, -north)
}

impl Gem for AtmosphereGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        let atmosphere = Atmosphere::default();
        app.insert_resource(atmosphere)
            .init_resource::<ClearLight>()
            .insert_resource(Computed(Tables::new(Air::with_haze(atmosphere.haze))))
            .add_systems(
                RenderStartup,
                draw::start.in_set(AirStartup).after(SceneStartup),
            )
            .add_systems(
                Render,
                (light.in_set(AirLight), draw::bring_skybox).in_set(RenderSet::Prepare),
            );
    }
}

/// The light of the sun and the sky at the ground, if there were no clouds.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct ClearLight {
    /// Linear red, green and blue of the sun.
    pub sun: [f32; 3],
    /// Of the sky, as in [`Sun::ambient`].
    pub sky: [f32; 3],
}

/// The tables for the haze of now.
#[derive(Resource)]
struct Computed(Tables);

fn light(
    atmosphere: Res<Atmosphere>,
    mut computed: ResMut<Computed>,
    (mut sun, mut look, mut clear): (ResMut<Sun>, ResMut<Look>, ResMut<ClearLight>),
    skybox: Option<Res<Skybox>>,
    around: Option<Res<Surroundings>>,
    mut last: Local<Option<(Vec3, Atmosphere, Option<Vec3>)>>,
) {
    let direction = sun.direction.normalize_or(Vec3::Y);
    // The light of a picture that replaces the sky.
    let shown = skybox.filter(|skybox| skybox.place == SkyboxPlace::Instead);
    let shown = shown.map(|skybox| skybox.ambient());
    let now = (direction, *atmosphere, shown);
    if *last == Some(now) {
        return;
    }
    if last.is_some_and(|(_, last, _)| last.haze != atmosphere.haze) {
        computed.0 = Tables::new(Air::with_haze(atmosphere.haze.max(0.0)));
    }
    *last = Some(now);
    let outside = Vec3::from(atmosphere.sun);
    let color = outside * computed.0.sun(0.0, direction.y);
    let ambient = shown
        .unwrap_or_else(|| outside * computed.0.sky(0.0, direction) + Vec3::from(atmosphere.night));
    *clear = ClearLight {
        sun: color.to_array(),
        sky: ambient.to_array(),
    };
    // Under a closed layer, a part of all light comes down evenly and has no colour of the
    // sky any more.
    let overcast = atmosphere.overcast.clamp(0.0, 1.0);
    let closed = (color * direction.y.max(0.0) + ambient) * OVERCAST_LIGHT;
    let ambient = ambient.lerp(closed, overcast);
    sun.color = color.to_array();
    sun.ambient = ambient.to_array();
    if let Some(around) = around {
        let on_ground = color * (direction.y.max(0.0) * (1.0 - overcast)) + ambient;
        around.set_ground((Vec3::from(atmosphere.ground) * on_ground).to_array());
    }
    if atmosphere.adapt > 0.0 {
        // Flat ground gets little of a low sun, but clouds and walls get all of it.
        let facing = direction.y.max(LEAST_FACING);
        // High clouds still have a strong sun when the ground has hardly any, and must not
        // turn white.
        let high = outside * computed.0.sun(EXPOSED_HEIGHT, direction.y);
        let shining = color.lerp(high, HIGH_PART);
        let all = shining * (facing * (1.0 - overcast)) + ambient;
        let brightness = all.dot(Vec3::new(0.2126, 0.7152, 0.0722)).max(1e-6);
        // A closed gray sky has no bright spots and should stay gray.
        let bright = BRIGHT + (0.95 - BRIGHT) * overcast;
        look.exposure = (bright * brightness.powf(-atmosphere.adapt)).min(MOST_EXPOSURE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_rises_in_the_east_and_is_south_at_noon() {
        let morning = sun_direction(6.0, 45.0, 0.0);
        assert!(morning.distance(Vec3::X) < 1e-6, "{morning}");
        let noon = sun_direction(12.0, 45.0, 0.0);
        assert!(
            noon.x.abs() < 1e-6 && noon.z > 0.7 && noon.y > 0.7,
            "{noon}"
        );
        assert!(sun_direction(18.0, 45.0, 0.0).x < -0.99);
        assert!(sun_direction(0.0, 45.0, 0.0).y < -0.7);
        // It does not set in summer far in the north.
        assert!(sun_direction(0.0, 80.0, 23.4).y > 0.0);
        let any = sun_direction(9.3, 52.0, 11.0);
        assert!((any.length() - 1.0).abs() < 1e-6);
    }
}
