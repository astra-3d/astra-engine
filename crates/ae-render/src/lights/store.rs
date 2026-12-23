//! All lamps of the world, close together and ready to be tested against a view.

use ae_app::FrameTime;
use ae_ecs::entity::EntityHashMap;
use ae_ecs::prelude::*;
use ae_world::glam::Vec3;
use ae_world::{Sector, Transform};

use super::{PointLight, SpotLight};
use crate::Hidden;
use crate::Smooth;

const MOST_STRENGTH: f32 = 1e7;
const MOST_RANGE: f32 = 1e5;
const LEAST_RADIUS: f32 = 1e-3;
/// Between the inner and the outer angle of a cone, at least.
const LEAST_EDGE: f32 = 0.01;

/// The ball around everything that a lamp lights, and how much it matters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    pub sector: Sector,
    /// Relative to the middle of the sector.
    pub middle: Vec3,
    pub radius: f32,
    /// How strong it is for the eye. 0 for a lamp that is off.
    pub power: f32,
    /// The range of the lamp. The ball around a cone can be smaller.
    pub range: f32,
    /// How wide a cone is at its end, as a radius. 0 for a lamp that shines to all sides.
    pub wide: f32,
    /// How much it is preferred to lamps that matter as much. It never changes for an entity.
    pub luck: f32,
}

/// The rest of a lamp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    /// From the middle of the ball to the lamp.
    pub to_lamp: Vec3,
    /// With the strength.
    pub color: Vec3,
    pub radius: f32,
    /// Times the direction from a place to the lamp, plus `cone_start`, it is how much light of
    /// a cone goes there. A lamp that shines to all sides has 0 and 1.
    pub cone: Vec3,
    pub cone_start: f32,
}

/// What stays the same while a lamp moves.
#[derive(Clone, Copy, Debug)]
struct Shape {
    color: [f32; 3],
    strength: f32,
    range: f32,
    radius: f32,
    /// The inner and the outer angle.
    cone: Option<[f32; 2]>,
}

impl From<&PointLight> for Shape {
    fn from(light: &PointLight) -> Self {
        Self {
            color: light.color,
            strength: light.strength,
            range: light.range,
            radius: light.radius,
            cone: None,
        }
    }
}

impl From<&SpotLight> for Shape {
    fn from(light: &SpotLight) -> Self {
        Self {
            color: light.color,
            strength: light.strength,
            range: light.range,
            radius: light.radius,
            cone: Some([light.inner, light.outer]),
        }
    }
}

impl Shape {
    fn is_finite(&self) -> bool {
        let [inner, outer] = self.cone.unwrap_or_default();
        let numbers = [self.strength, self.range, self.radius, inner, outer];
        numbers.iter().chain(&self.color).all(|v| v.is_finite())
    }

    fn at(&self, (sector, transform): (Sector, Transform)) -> (Ball, Glow) {
        let place = transform.translation;
        let range = self.range.clamp(0.0, MOST_RANGE);
        let color = Vec3::from(self.color).max(Vec3::ZERO);
        let color = color * self.strength.clamp(0.0, MOST_STRENGTH);
        let color = color.min(Vec3::splat(MOST_STRENGTH));
        let is_good = self.is_finite()
            && place.is_finite()
            && transform.rotation.is_finite()
            && range > LEAST_RADIUS;
        let power = color.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        let mut ball = Ball {
            sector,
            middle: place,
            radius: range,
            power: if is_good { power } else { 0.0 },
            range,
            wide: 0.0,
            luck: 1.0,
        };
        let mut glow = Glow {
            to_lamp: Vec3::ZERO,
            color,
            radius: self.radius.clamp(LEAST_RADIUS, range.max(LEAST_RADIUS)),
            cone: Vec3::ZERO,
            cone_start: 1.0,
        };
        if let (true, Some([inner, outer])) = (is_good, self.cone) {
            let ahead = (transform.rotation * Vec3::NEG_Z).normalize_or(Vec3::NEG_Z);
            let quarter = std::f32::consts::FRAC_PI_2;
            let outer = outer.clamp(LEAST_EDGE, quarter);
            let inner = inner.clamp(0.0, outer - LEAST_EDGE);
            let scale = 1.0 / (inner.cos() - outer.cos()).max(1e-6);
            glow.cone = -ahead * scale;
            glow.cone_start = -outer.cos() * scale;
            // The smallest ball around the cone. Up to 45 degrees it goes through the lamp and
            // the edge, and then around the widest circle.
            let (away, radius) = if outer < quarter / 2.0 {
                let half = range / (2.0 * outer.cos());
                (half, half)
            } else {
                (range * outer.cos(), range * outer.sin())
            };
            ball.middle = place + ahead * away;
            ball.radius = radius;
            ball.wide = range * outer.sin();
            glow.to_lamp = -ahead * away;
        }
        (ball, glow)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Point,
    Spot,
}

/// All lamps of the world. Kept up to date by change detection.
#[derive(Resource, Default)]
pub struct Lamps {
    pub balls: Vec<Ball>,
    pub glows: Vec<Glow>,
    owners: Vec<(Entity, Kind)>,
    /// The places in the lists, for each kind.
    slots: [EntityHashMap<u32>; 2],
    gone: Vec<(Entity, Kind)>,
    /// Another number after every change.
    pub version: u64,
}

/// From 0.9 to 10, and so that half of all lamps have less than 1.7.
fn luck(entity: Entity) -> f32 {
    let mixed = entity.to_bits().wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mixed = (mixed ^ (mixed >> 32)).wrapping_mul(0xD6E8_FEB8_6659_FD93);
    1.0 / (f32::from((mixed >> 48) as u16) / 65_535.0 + 0.1)
}

impl Lamps {
    fn set(&mut self, owner: (Entity, Kind), (mut ball, glow): (Ball, Glow)) {
        ball.luck = luck(owner.0);
        let slots = &mut self.slots[owner.1 as usize];
        if let Some(&slot) = slots.get(&owner.0) {
            let slot = slot as usize;
            if self.balls[slot] != ball || self.glows[slot] != glow {
                self.balls[slot] = ball;
                self.glows[slot] = glow;
                self.version += 1;
            }
            return;
        }
        slots.insert(owner.0, self.balls.len() as u32);
        self.balls.push(ball);
        self.glows.push(glow);
        self.owners.push(owner);
        self.version += 1;
    }

    fn remove(&mut self, (entity, kind): (Entity, Kind)) {
        let Some(slot) = self.slots[kind as usize].remove(&entity) else {
            return;
        };
        let at = slot as usize;
        self.balls.swap_remove(at);
        self.glows.swap_remove(at);
        self.owners.swap_remove(at);
        // The last one has moved here.
        if let Some(&(entity, kind)) = self.owners.get(at) {
            self.slots[kind as usize].insert(entity, slot);
        }
        self.version += 1;
    }
}

impl Lamps {
    /// Turns the lamps of an entity off before the next frame.
    pub(crate) fn forget(&mut self, entity: Entity) {
        self.gone
            .extend([(entity, Kind::Point), (entity, Kind::Spot)]);
    }
}

// Bevy's own record of removed components only reaches back two ticks.
pub fn forget_point(removed: On<Remove<PointLight>>, mut lamps: ResMut<Lamps>) {
    lamps.gone.push((removed.entity, Kind::Point));
}

pub fn forget_spot(removed: On<Remove<SpotLight>>, mut lamps: ResMut<Lamps>) {
    lamps.gone.push((removed.entity, Kind::Spot));
}

type Placed = (&'static Sector, &'static Transform, Option<&'static Smooth>);
type Changes<L> = (
    Or<(
        Changed<L>,
        Changed<Sector>,
        Changed<Transform>,
        // In every frame while it moves, as what shows meshes writes to it.
        Changed<Smooth>,
    )>,
    Without<Hidden>,
);

/// Runs each frame.
pub fn sync(
    time: Res<FrameTime>,
    mut lamps: ResMut<Lamps>,
    points: Query<(Entity, &PointLight, Placed), Changes<PointLight>>,
    spots: Query<(Entity, &SpotLight, Placed), Changes<SpotLight>>,
) {
    let mut gone = std::mem::take(&mut lamps.gone);
    for owner in gone.drain(..) {
        lamps.remove(owner);
    }
    lamps.gone = gone;
    let seen = |(&sector, &transform, smooth): (&Sector, &Transform, Option<&Smooth>)| {
        let now = (sector, transform);
        smooth.map_or(now, |smooth| smooth.seen(now, time.fraction))
    };
    for (entity, light, place) in &points {
        lamps.set((entity, Kind::Point), Shape::from(light).at(seen(place)));
    }
    for (entity, light, place) in &spots {
        lamps.set((entity, Kind::Spot), Shape::from(light).at(seen(place)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ae_world::glam::Quat;

    const HERE: (Sector, Transform) = (Sector::ORIGIN, Transform::IDENTITY);

    #[test]
    fn numbers_that_make_no_sense_turn_a_lamp_off() {
        let good = PointLight::default();
        assert!(Shape::from(&good).at(HERE).0.power > 0.0);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let lights = [
                PointLight {
                    strength: bad,
                    ..good
                },
                PointLight { range: bad, ..good },
                PointLight {
                    radius: bad,
                    ..good
                },
                PointLight {
                    color: [bad, 1.0, 1.0],
                    ..good
                },
            ];
            for light in lights {
                assert_eq!(Shape::from(&light).at(HERE).0.power, 0.0, "{light:?}");
            }
            let nowhere = Transform::at(Vec3::new(0.0, bad, 0.0));
            let lost = Shape::from(&good).at((Sector::ORIGIN, nowhere));
            assert_eq!(lost.0.power, 0.0);
            let spot = SpotLight {
                outer: bad,
                ..SpotLight::default()
            };
            assert_eq!(Shape::from(&spot).at(HERE).0.power, 0.0);
            let turned = Transform {
                rotation: Quat::from_xyzw(bad, 0.0, 0.0, 1.0),
                ..Transform::IDENTITY
            };
            let spot = SpotLight::default();
            assert_eq!(Shape::from(&spot).at((Sector::ORIGIN, turned)).0.power, 0.0);
        }
        for light in [
            PointLight {
                strength: -5.0,
                ..good
            },
            PointLight {
                range: -5.0,
                ..good
            },
            PointLight { range: 0.0, ..good },
            PointLight {
                color: [-1.0; 3],
                ..good
            },
        ] {
            assert_eq!(Shape::from(&light).at(HERE).0.power, 0.0, "{light:?}");
        }
    }

    #[test]
    fn huge_and_negative_numbers_are_brought_into_limits() {
        let light = SpotLight {
            color: [f32::MAX, -1.0, 1.0],
            strength: f32::MAX,
            range: f32::MAX,
            radius: -3.0,
            inner: 9.0,
            outer: 7.0,
        };
        let (ball, glow) = Shape::from(&light).at(HERE);
        assert_eq!(glow.color, Vec3::new(MOST_STRENGTH, 0.0, MOST_STRENGTH));
        assert_eq!((ball.range, glow.radius), (MOST_RANGE, LEAST_RADIUS));
        assert!(ball.radius <= MOST_RANGE && ball.radius > 0.99 * MOST_RANGE);
        assert!(glow.cone.is_finite() && glow.cone_start.is_finite());
    }

    #[test]
    fn the_ball_of_a_cone_holds_all_of_it() {
        for degrees in [1.0_f32, 20.0, 44.0, 46.0, 70.0, 90.0] {
            let outer = degrees.to_radians();
            let light = SpotLight {
                outer,
                ..SpotLight::default()
            };
            let transform = Transform::at(Vec3::new(3.0, 4.0, 5.0)).looking_at(Vec3::X * 9.0);
            let (ball, glow) = Shape::from(&light).at((Sector::ORIGIN, transform));
            let lamp = ball.middle + glow.to_lamp;
            assert!(lamp.distance(transform.translation) < 1e-4);
            let mut nearest = f32::MAX;
            for along in [0.0, 0.3, 0.999, 1.0] {
                for turn in [0.0_f32, 1.0, 2.0, 3.0, 4.0, 5.0] {
                    for part in [0.0, 0.5, 1.0] {
                        let angle = outer * part;
                        let ray = Vec3::new(
                            angle.sin() * turn.cos(),
                            angle.sin() * turn.sin(),
                            -angle.cos(),
                        );
                        let place =
                            transform.translation + transform.rotation * ray * light.range * along;
                        let left = ball.radius - place.distance(ball.middle);
                        assert!(left > -1e-3, "{degrees}: {left}");
                        nearest = nearest.min(left);
                    }
                }
            }
            assert!(
                nearest < 1e-3,
                "{degrees}: the ball is too large by {nearest}"
            );
        }
    }
}
