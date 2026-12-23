//! Clouds with a volume: seen from the ground, from above and from within, with their
//! shade on the land, shafts of light in the haze, and their image in water.
//!
//! ```no_run
//! use ae_gem_atmosphere_client::AtmosphereGem;
//! use ae_gem_clouds_client::{CloudGem, Clouds};
//! use astra_engine_client::prelude::*;
//!
//! fn weather(mut clouds: ResMut<Clouds>) {
//!     *clouds = Clouds::CUMULONIMBUS;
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
mod reflect;

use ae_gem_atmosphere_client::{AirLight, AirStartup, Atmosphere, AtmosphereGem, SkyCover};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Image, RenderSet, ShadeArea, SunShade, View};
use astra_engine_client::world::SECTOR_SIZE;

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
    /// A second, thin layer high over them.
    pub high: HighClouds,
    /// Metres per second along x and z.
    pub wind: [f32; 2],
}

/// A thin layer of clouds high up. It is one of three things, or something between them: small
/// heaps, an even veil, or streaks of ice if both are 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HighClouds {
    /// How much of the sky it has. At 0 there is none.
    pub coverage: f32,
    /// How high it is, in metres.
    pub altitude: f32,
    /// How much of it is small heaps that stand in groups and rows.
    pub heaps: f32,
    /// How wide one of these heaps is, in metres.
    pub size: f32,
    /// How much the heaps stand in rows. With 0 they are soft lumps that run into each other.
    pub rows: f32,
    /// How much of it is an even veil.
    pub veil: f32,
    /// How much light it takes: 0.5 is thin ice, and with 5 the sun does not show any more.
    pub density: f32,
}

impl HighClouds {
    /// No clouds high up.
    pub const NONE: Self = Self {
        coverage: 0.0,
        ..Self::CIRRUS
    };

    /// Streaks of ice.
    pub const CIRRUS: Self = Self {
        coverage: 0.6,
        altitude: 8_500.0,
        heaps: 0.0,
        size: 900.0,
        rows: 1.0,
        veil: 0.0,
        density: 1.0,
    };

    /// A thin veil of ice, through which the sun shines.
    pub const CIRROSTRATUS: Self = Self {
        coverage: 0.8,
        altitude: 7_500.0,
        veil: 0.85,
        density: 0.45,
        ..Self::CIRRUS
    };

    /// Many small white heaps in rows, like the scales of a fish.
    pub const CIRROCUMULUS: Self = Self {
        coverage: 0.6,
        altitude: 7_000.0,
        heaps: 1.0,
        size: 260.0,
        density: 0.8,
        ..Self::CIRRUS
    };

    /// Soft lumps in patches, with a gray side.
    pub const ALTOCUMULUS: Self = Self {
        coverage: 0.6,
        altitude: 4_200.0,
        heaps: 1.0,
        size: 420.0,
        rows: 0.12,
        density: 1.0,
        ..Self::CIRRUS
    };

    /// A gray sheet, through which the sun is a pale spot at most.
    pub const ALTOSTRATUS: Self = Self {
        coverage: 1.0,
        altitude: 4_000.0,
        veil: 1.0,
        density: 3.0,
        ..Self::CIRRUS
    };

    /// Between two layers of the same form, all values go over. Other forms fade out and in.
    fn blend(&self, other: &Self, part: f32) -> Self {
        if part <= 0.0 {
            return *self;
        }
        if part >= 1.0 {
            return *other;
        }
        let mix = |a: f32, b: f32| a + (b - a) * part;
        let coverage = mix(self.coverage, other.coverage);
        let is_same = self.heaps == other.heaps && self.size == other.size;
        if is_same || self.coverage <= 0.0 || other.coverage <= 0.0 {
            let form = if self.coverage > 0.0 { self } else { other };
            let is_one = self.coverage <= 0.0 || other.coverage <= 0.0;
            let value = |a: f32, b: f32, of: f32| if is_one { of } else { mix(a, b) };
            return Self {
                coverage,
                altitude: value(self.altitude, other.altitude, form.altitude),
                heaps: form.heaps,
                size: form.size,
                rows: value(self.rows, other.rows, form.rows),
                veil: value(self.veil, other.veil, form.veil),
                density: value(self.density, other.density, form.density),
            };
        }
        let (form, left) = if part < 0.5 {
            (self, 1.0 - 2.0 * part)
        } else {
            (other, 2.0 * part - 1.0)
        };
        Self {
            coverage: form.coverage * left,
            ..*form
        }
    }
}

impl Clouds {
    /// Nothing but a little ice high up.
    pub const CLEAR: Self = Self {
        coverage: 0.0,
        kind: 0.45,
        rain: 0.0,
        density: 0.05,
        bottom: 1_600.0,
        thick: 1_600.0,
        high: HighClouds {
            coverage: 0.3,
            ..HighClouds::CIRRUS
        },
        wind: [8.0, 3.0],
    };

    /// Single white heaps on a summer's day, with nothing over them. See [`Clouds::under`].
    pub const CUMULUS: Self = Self {
        coverage: 0.61,
        thick: 1_400.0,
        high: HighClouds::NONE,
        ..Self::CLEAR
    };

    /// Large heaps with some blue between them.
    pub const BROKEN: Self = Self {
        coverage: 0.64,
        kind: 0.5,
        thick: 2_200.0,
        high: HighClouds::NONE,
        ..Self::CLEAR
    };

    /// A low layer of wide gray heaps.
    pub const STRATOCUMULUS: Self = Self {
        coverage: 0.74,
        kind: 0.26,
        rain: 0.15,
        bottom: 1_300.0,
        thick: 1_500.0,
        high: HighClouds::NONE,
        ..Self::CLEAR
    };

    /// A low, even and gray layer.
    pub const STRATUS: Self = Self {
        coverage: 1.0,
        kind: 0.0,
        rain: 0.55,
        density: 0.12,
        bottom: 700.0,
        thick: 1_100.0,
        high: HighClouds::NONE,
        ..Self::CLEAR
    };

    /// A closed layer with darker and lighter parts.
    pub const OVERCAST: Self = Self {
        coverage: 0.88,
        kind: 0.12,
        rain: 0.5,
        density: 0.08,
        thick: 2_600.0,
        high: HighClouds::NONE,
        ..Self::CLEAR
    };

    /// A thick dark layer on a day when the rain does not stop.
    pub const NIMBOSTRATUS: Self = Self {
        coverage: 1.0,
        kind: 0.06,
        rain: 0.85,
        density: 0.08,
        bottom: 800.0,
        thick: 3_800.0,
        high: HighClouds::NONE,
        ..Self::CLEAR
    };

    /// Dark towers: a storm.
    pub const CUMULONIMBUS: Self = Self {
        coverage: 0.68,
        kind: 0.9,
        rain: 0.8,
        density: 0.07,
        bottom: 1_100.0,
        thick: 6_500.0,
        high: HighClouds {
            coverage: 0.3,
            altitude: 10_000.0,
            ..HighClouds::CIRRUS
        },
        wind: [16.0, 6.0],
    };

    /// The same weather with other clouds high up.
    ///
    /// ```
    /// use ae_gem_clouds_client::{Clouds, HighClouds};
    ///
    /// let evening = Clouds::CUMULUS.under(HighClouds::ALTOCUMULUS);
    /// ```
    #[must_use]
    pub const fn under(self, high: HighClouds) -> Self {
        Self { high, ..self }
    }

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
            high: self.high.blend(&other.high, part.clamp(0.0, 1.0)),
            wind: [
                mix(self.wind[0], other.wind[0]),
                mix(self.wind[1], other.wind[1]),
            ],
        }
    }

    /// Roughly how much of the sky is hidden behind them.
    fn hidden(&self) -> f32 {
        let part = ((self.coverage + self.rain * 0.12 - 0.5) / 0.35).clamp(0.0, 1.0);
        let high = &self.high;
        let veiled = high.coverage * high.veil * (high.density / 3.0).min(1.0);
        (part * part * (3.0 - 2.0 * part)).max(veiled * 0.8)
    }

    /// Whether the ground has any shade from them. That of thin ice does not show.
    fn makes_shade(&self) -> bool {
        self.coverage > 0.0 || self.high.coverage * self.high.density > 0.6
    }
}

impl Default for Clouds {
    fn default() -> Self {
        Self::CUMULUS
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
                    (drift, hide_sky.before(AirLight), place_shade, place_cover).chain(),
                    draw::bring_map,
                )
                    .in_set(RenderSet::Prepare),
            );
    }
}

/// Around the camera, texels of the shade and of the light in clouds are this many metres
/// wide, times 2 and divided by their number along a side.
const SPREAD: f32 = 6_400.0;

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
    let has_clouds = clouds.makes_shade() || world.contains_resource::<CloudMap>();
    let mut center = view.position();
    // It goes along in whole texels of the widest level, counted in the clouds. Otherwise the
    // light in them and their shade would tremble while the camera or the wind moves.
    let drift = world.resource::<CloudDrift>().moved;
    let grid = SunShade::grid(SPREAD, draw::LIGHT_SIZE[1]);
    let beyond = |sector: i32, local: f32, moved: f64| {
        let place = f64::from(sector) * f64::from(SECTOR_SIZE) + f64::from(local) - moved;
        (place - (place / grid).round() * grid) as f32
    };
    let [x, z] = [
        beyond(center.sector.x, center.local.x, drift[0]),
        beyond(center.sector.z, center.local.z, drift[1]),
    ];
    center = center + Vec3::new(-x, 0.0, -z);
    center.local.y = clouds.bottom;
    world.resource_mut::<SunShade>().area = has_clouds.then_some(ShadeArea {
        center,
        thick: clouds.thick,
        spread: SPREAD,
    });
}

/// Tells reflections how high the clouds are.
fn place_cover(world: &mut World) {
    let has_view = View::of_frame(world, [1, 1]).is_some();
    let has_map = world.contains_resource::<CloudMap>();
    let height = reflect::height_of(world.resource::<Clouds>(), has_map);
    let is_on = has_view && draw::has_clouds(world);
    world.resource_mut::<SkyCover>().height = is_on.then_some(height);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_changes_smoothly() {
        let (a, b) = (Clouds::CUMULUS, Clouds::CUMULONIMBUS);
        assert_eq!(a.blend(&b, 0.0), a);
        assert_eq!(a.blend(&b, 1.0).thick, b.thick);
        assert_eq!(a.blend(&b, 7.0).coverage, b.coverage);
        let half = a.blend(&b, 0.5);
        assert!((half.bottom - 1_350.0).abs() < 0.01 && half.kind > a.kind);
        // High clouds of another form fade out before the others come.
        let (a, b) = (HighClouds::ALTOCUMULUS, HighClouds::CIRRUS);
        assert_eq!(a.blend(&b, 0.0), a);
        assert_eq!(a.blend(&b, 1.0), b);
        assert_eq!(a.blend(&b, 0.5).coverage, 0.0);
        assert_eq!(HighClouds::NONE.blend(&a, 0.5).altitude, a.altitude);
        assert_eq!(Clouds::CLEAR.hidden(), 0.0);
        assert!(Clouds::OVERCAST.hidden() > 0.95);
    }
}
