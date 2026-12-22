//! What air does to light, after Sébastien Hillaire, "A Scalable and Production Ready Sky
//! and Atmosphere Rendering Technique" (2020). All lengths are in kilometres.
//!
//! `air.wgsl` has the same formulas. Heights are counted from the ground and not from the
//! middle of the planet, because `f32` cannot tell the difference close to the ground.

use astra_engine_client::prelude::*;

/// From the middle of the planet to the ground.
const GROUND: f32 = 6_360.0;
/// How far up there is air.
const TOP: f32 = 100.0;
/// Half the width of the sun in the sky, in radians.
const SUN_RADIUS: f32 = 0.004_65;

pub const THROUGH_SIZE: [usize; 2] = [256, 64];
pub const AGAIN_SIZE: [usize; 2] = [32, 32];

/// What the air consists of.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Air {
    /// Light that molecules turn aside per kilometre at the ground, which is mostly blue.
    pub molecules: [f32; 3],
    /// Light that dust turns aside.
    pub dust: f32,
    /// Light that ozone takes away.
    pub ozone: [f32; 3],
    /// Light that dust takes away, about a tenth of what it turns aside.
    pub dust_takes: f32,
}

impl Air {
    /// The air of the earth with so many times the usual dust.
    pub fn with_haze(haze: f32) -> Self {
        Self {
            molecules: [5.802e-3, 13.558e-3, 33.1e-3],
            dust: 3.996e-3 * haze,
            ozone: [0.650e-3, 1.881e-3, 0.085e-3],
            dust_takes: 0.444e-3 * haze,
        }
    }

    /// What is turned aside by molecules and by dust at this height, and everything that is
    /// lost on the way through a kilometre.
    fn at(&self, height: f32) -> (Vec3, Vec3, Vec3) {
        let molecules = Vec3::from(self.molecules) * (-height / 8.0).exp();
        let thin = (-height / 1.2).exp();
        let dust = Vec3::splat(self.dust * thin);
        let ozone = (1.0 - (height - 25.0).abs() / 15.0).max(0.0);
        let lost =
            molecules + dust + Vec3::splat(self.dust_takes * thin) + Vec3::from(self.ozone) * ozone;
        (molecules, dust, lost)
    }
}

fn to_top(height: f32, up: f32) -> f32 {
    let b = (GROUND + height) * up;
    let c = (height - TOP) * (2.0 * GROUND + height + TOP);
    -b + (b * b - c).max(0.0).sqrt()
}

fn to_ground(height: f32, up: f32) -> Option<f32> {
    let b = (GROUND + height) * up;
    let c = height * (2.0 * GROUND + height);
    let root = b * b - c;
    (up < 0.0 && root >= 0.0).then(|| c / (root.sqrt() - b))
}

/// The height after this way.
fn height_after(height: f32, up: f32, way: f32) -> f32 {
    let more = height * (2.0 * GROUND + height) + 2.0 * (GROUND + height) * up * way + way * way;
    (more / ((GROUND * GROUND + more).max(0.0).sqrt() + GROUND)).max(0.0)
}

/// Two tables that hold for any place of the sun.
pub struct Tables {
    air: Air,
    /// The part of the light that comes through from outside, by height and direction.
    pub through: Vec<Vec3>,
    /// Light that has been turned aside more than once, for a sun of brightness 1.
    pub again: Vec<Vec3>,
}

impl Tables {
    pub fn new(air: Air) -> Self {
        let mut tables = Self {
            air,
            through: Vec::new(),
            again: Vec::new(),
        };
        let edge = (TOP * (2.0 * GROUND + TOP)).sqrt();
        tables.through = table(THROUGH_SIZE, |x, y| {
            let rho = y * edge;
            let height = rho * rho / ((rho * rho + GROUND * GROUND).sqrt() + GROUND);
            let (least, most) = (TOP - height, rho + edge);
            let way = least + x * (most - least);
            let middle = GROUND + height;
            let up = match way > 0.0 {
                true => (edge * edge - rho * rho - way * way) / (2.0 * middle * way),
                false => 1.0,
            };
            tables.loss(height, up.clamp(-1.0, 1.0), way)
        });
        tables.again = table(AGAIN_SIZE, |x, y| {
            tables.bounces((y * TOP).max(0.001), x * 2.0 - 1.0)
        });
        tables
    }

    fn loss(&self, height: f32, up: f32, way: f32) -> Vec3 {
        const STEPS: usize = 40;
        let step = way / STEPS as f32;
        let mut sum = Vec3::ZERO;
        for i in 0..STEPS {
            let here = height_after(height, up, (i as f32 + 0.5) * step);
            sum += self.air.at(here).2 * step;
        }
        (-sum).exp()
    }

    fn bounces(&self, height: f32, sun_up: f32) -> Vec3 {
        const SIDE: usize = 8;
        let to_sun = Vec3::new((1.0 - sun_up * sun_up).max(0.0).sqrt(), sun_up, 0.0);
        let (mut second, mut passed_on) = (Vec3::ZERO, Vec3::ZERO);
        for i in 0..SIDE * SIDE {
            let up = ((i / SIDE) as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0;
            let turn = ((i % SIDE) as f32 + 0.5) / SIDE as f32 * std::f32::consts::TAU;
            let flat = (1.0 - up * up).sqrt();
            let direction = Vec3::new(flat * turn.cos(), up, flat * turn.sin());
            let ground = to_ground(height, up);
            let way = ground.unwrap_or_else(|| to_top(height, up));
            let mut through = Vec3::ONE;
            const STEPS: usize = 20;
            let step = way / STEPS as f32;
            for i in 0..STEPS {
                let at = (i as f32 + 0.5) * step;
                let here = height_after(height, up, at);
                let (molecules, dust, lost) = self.air.at(here);
                let aside = molecules + dust;
                let after = (-lost * step).exp();
                let share = through * (Vec3::ONE - after) / lost.max(Vec3::splat(1e-9));
                let sun = self.sun(here, sun_after(height, direction, to_sun, at));
                second += share * aside * sun / (4.0 * std::f32::consts::PI);
                passed_on += share * aside;
                through *= after;
            }
            if ground.is_some() {
                // Ground that sends back 30% of the light in all directions.
                let sun_up = sun_after(height, direction, to_sun, way);
                let light = self.sun(0.0, sun_up) * sun_up.max(0.0);
                second += through * light * 0.3 / std::f32::consts::PI;
            }
        }
        let count = (SIDE * SIDE) as f32;
        second / count / (Vec3::ONE - passed_on / count)
    }

    /// The part of the sun's light that arrives at this height, for a sun this far up.
    pub fn sun(&self, height: f32, sun_up: f32) -> Vec3 {
        let rho = (height * (2.0 * GROUND + height)).max(0.0).sqrt();
        let horizon = -rho / (GROUND + height);
        let part = ((sun_up - horizon) / SUN_RADIUS * 0.5 + 0.5).clamp(0.0, 1.0);
        let visible = part * part * (3.0 - 2.0 * part);
        let edge = (TOP * (2.0 * GROUND + TOP)).sqrt();
        let (least, most) = (TOP - height, rho + edge);
        let x = (to_top(height, sun_up) - least) / (most - least);
        visible * look_up(&self.through, THROUGH_SIZE, x, rho / edge)
    }

    /// The light that a ray through the air brings along, for a sun of brightness 1.
    fn ray(&self, height: f32, direction: Vec3, to_sun: Vec3) -> Vec3 {
        const STEPS: usize = 24;
        let up = direction.y;
        let way = to_ground(height, up).unwrap_or_else(|| to_top(height, up));
        let along = direction.dot(to_sun);
        let (round, forward) = (molecule_phase(along), dust_phase(along));
        let (mut light, mut through, mut before) = (Vec3::ZERO, Vec3::ONE, 0.0);
        for i in 1..=STEPS {
            let end = way * (i as f32 / STEPS as f32).powi(2);
            let (at, step) = ((before + end) * 0.5, end - before);
            before = end;
            let here = height_after(height, up, at);
            let (molecules, dust, lost) = self.air.at(here);
            let sun_up = sun_after(height, direction, to_sun, at);
            let once = (molecules * round + dust * forward) * self.sun(here, sun_up);
            let x = sun_up * 0.5 + 0.5;
            let again = look_up(&self.again, AGAIN_SIZE, x, here / TOP);
            let after = (-lost * step).exp();
            let share = through * (Vec3::ONE - after) / lost.max(Vec3::splat(1e-9));
            light += share * (once + again * (molecules + dust));
            through *= after;
        }
        light
    }

    /// What level ground gets from the whole sky, for a sun that lights a white wall with 1.
    pub fn sky(&self, height: f32, to_sun: Vec3) -> Vec3 {
        const TURNS: usize = 12;
        const RINGS: usize = 6;
        let mut sum = Vec3::ZERO;
        for ring in 0..RINGS {
            // Rings of equal weight for light that falls on level ground.
            let up = ((ring as f32 + 0.5) / RINGS as f32).sqrt();
            let flat = (1.0 - up * up).sqrt();
            for turn in 0..TURNS {
                let turn = (turn as f32 + 0.5) / TURNS as f32 * std::f32::consts::TAU;
                let direction = Vec3::new(flat * turn.cos(), up, flat * turn.sin());
                sum += self.ray(height, direction, to_sun);
            }
        }
        sum * std::f32::consts::PI / (RINGS * TURNS) as f32
    }
}

/// How far up the sun is, seen from the end of a way.
fn sun_after(height: f32, direction: Vec3, to_sun: Vec3, way: f32) -> f32 {
    let middle = GROUND + height;
    let end = GROUND + height_after(height, direction.y, way);
    ((way * direction.dot(to_sun) + middle * to_sun.y) / end).clamp(-1.0, 1.0)
}

fn molecule_phase(along: f32) -> f32 {
    3.0 / (16.0 * std::f32::consts::PI) * (1.0 + along * along)
}

fn dust_phase(along: f32) -> f32 {
    const G: f32 = 0.8;
    let top = 3.0 * (1.0 - G * G) * (1.0 + along * along);
    let below = (2.0 + G * G) * (1.0 + G * G - 2.0 * G * along).powf(1.5);
    top / (8.0 * std::f32::consts::PI * below)
}

/// Fills a table whose first and last values are for 0 and 1.
fn table([width, height]: [usize; 2], value: impl Fn(f32, f32) -> Vec3) -> Vec<Vec3> {
    let part = |i: usize, count: usize| i as f32 / (count - 1) as f32;
    let places = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    places
        .map(|(x, y)| value(part(x, width), part(y, height)))
        .collect()
}

fn look_up(table: &[Vec3], [width, height]: [usize; 2], x: f32, y: f32) -> Vec3 {
    let split = |at: f32, count: usize| {
        let at = at.clamp(0.0, 1.0) * (count - 1) as f32;
        let first = (at as usize).min(count - 2);
        (first, at - first as f32)
    };
    let ((x, across), (y, down)) = (split(x, width), split(y, height));
    let row = |y: usize| table[y * width + x].lerp(table[y * width + x + 1], across);
    row(y).lerp(row(y + 1), down)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sun_at(degrees: f32) -> Vec3 {
        let angle = degrees.to_radians();
        Vec3::new(angle.cos(), angle.sin(), 0.0)
    }

    #[test]
    fn heights_near_the_ground_are_exact() {
        // Two metres up and level: after 10 km the planet has curved away by 7.86 m.
        let after = height_after(0.002, 0.0, 10.0);
        assert!((after - 0.009_86).abs() < 1e-4, "{after}");
        // From 1.8 m one sees 4.78 km far, a little below level.
        let height = 0.001_8_f32;
        let far = (height * (2.0 * GROUND + height)).sqrt();
        let up = -far / (GROUND + height);
        let ground = to_ground(height, up * 1.0001).unwrap();
        assert!((ground - 4.78).abs() < 0.1, "{ground}");
        assert_eq!(to_ground(height, 0.0), None);
    }

    #[test]
    fn the_sun_is_white_at_noon_red_in_the_evening_and_gone_at_night() {
        let tables = Tables::new(Air::with_haze(1.0));
        let noon = tables.sun(0.0, 1.0);
        assert!(noon.min_element() > 0.65 && noon.x < 0.97, "{noon}");
        let evening = tables.sun(0.0, 2_f32.to_radians().sin());
        assert!(evening.x > evening.y * 1.8, "{evening}");
        assert!(evening.y > evening.z * 2.0, "{evening}");
        assert!(evening.x < noon.x * 0.6, "{evening}");
        assert_eq!(tables.sun(0.0, -0.05), Vec3::ZERO);
        // High up, the sun is seen a little below level, and nearly nothing is lost.
        assert!(tables.sun(20.0, -0.05).x > 0.0);
        assert!(tables.sun(99.0, 1.0).min_element() > 0.99);
    }

    #[test]
    fn the_sky_is_blue_by_day_and_a_small_part_of_the_light() {
        let tables = Tables::new(Air::with_haze(1.0));
        let day = tables.sky(0.0, sun_at(60.0));
        assert!(day.z > day.x * 1.5, "{day}");
        // On clear days the sky gives a tenth to a quarter of all light.
        let all = tables.sun(0.0, 60_f32.to_radians().sin()) * 60_f32.to_radians().sin() + day;
        let part = day.y / all.y;
        assert!((0.07..0.25).contains(&part), "{part}");
        // It goes dark after sunset, and not at once.
        let [set, dusk, night] = [0.0, -4.0, -12.0].map(|d| tables.sky(0.0, sun_at(d)).y);
        assert!(
            set > dusk * 2.0 && dusk > 1e-4 && night < dusk * 0.05,
            "{set} {dusk} {night}"
        );
    }

    #[test]
    fn haze_takes_light_from_the_sun_and_gives_it_to_the_sky() {
        let [clear, thick] = [0.0, 40.0].map(|haze| Tables::new(Air::with_haze(haze)));
        let to_sun = sun_at(40.0);
        assert!(thick.sun(0.0, to_sun.y).y < clear.sun(0.0, to_sun.y).y * 0.8);
        assert!(thick.sky(0.0, to_sun).y > clear.sky(0.0, to_sun).y * 1.3);
    }
}
