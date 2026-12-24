//! Chance.

use std::ops::RangeInclusive;
use std::time::{SystemTime, UNIX_EPOCH};

use ae_ecs::prelude::*;
use ae_world::glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::Me;

/// Where chance comes from. [`Me::dice`] has one for the whole game. A `Dice` of its own always
/// goes the same way from the same seed, whatever else happens: for a level that is made anew
/// from its number. Not for secrets.
///
/// ```
/// use ae_script::Dice;
///
/// let mut level = Dice::new(42);
/// let rooms = level.whole(5..=9);
/// assert_eq!(rooms, Dice::new(42).whole(5..=9));
/// ```
#[derive(Resource, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dice(u64);

impl Default for Dice {
    /// Another one every time.
    fn default() -> Self {
        let time = SystemTime::now().duration_since(UNIX_EPOCH);
        Self(time.map_or(1, |t| t.as_nanos() as u64))
    }
}

impl Dice {
    /// One that goes the way of this seed.
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// Another one that goes its own way from here. What it is used for does not change what
    /// this one does next.
    pub fn split(&mut self) -> Self {
        Self(self.roll())
    }

    /// Any number in a range.
    pub fn number(&mut self, range: RangeInclusive<f32>) -> f32 {
        range.start() + (range.end() - range.start()) * self.part()
    }

    /// Any whole number in a range, with both ends.
    pub fn whole(&mut self, range: RangeInclusive<i32>) -> i32 {
        let (a, b) = range.into_inner();
        let (a, b) = (i64::from(a.min(b)), i64::from(a.max(b)));
        (a + self.below((b - a + 1) as u64) as i64) as i32
    }

    /// Whether something happens that does so in this part of all cases, from 0 to 1.
    pub fn chance(&mut self, part: f32) -> bool {
        self.part() < part
    }

    /// Any of several things. Nothing if there are none.
    pub fn pick<'a, T>(&mut self, all: &'a [T]) -> Option<&'a T> {
        if all.is_empty() {
            return None;
        }
        all.get(self.below(all.len() as u64) as usize)
    }

    /// Any of several things, of which some come more often: one with a weight of 2 twice as
    /// often as one with 1. Nothing if no weight is above 0.
    ///
    /// ```
    /// # let mut dice = ae_script::Dice::new(1);
    /// let loot = [("gold", 10.0), ("sword", 1.0), ("nothing", 0.0)];
    /// let found = dice.pick_by(&loot, |(_, weight)| *weight).unwrap();
    /// assert_ne!(found.0, "nothing");
    /// ```
    pub fn pick_by<'a, T>(&mut self, all: &'a [T], weight: impl Fn(&T) -> f32) -> Option<&'a T> {
        let weight = |item: &T| Some(weight(item)).filter(|w| w.is_finite() && *w > 0.0);
        let sum: f64 = all.iter().filter_map(weight).map(f64::from).sum();
        let mut left = f64::from(self.part()) * sum;
        let mut last = None;
        for item in all {
            let Some(weight) = weight(item) else {
                continue;
            };
            last = Some(item);
            left -= f64::from(weight);
            if left < 0.0 {
                break;
            }
        }
        last
    }

    /// Brings things into any order, as one does with cards.
    pub fn shuffle<T>(&mut self, all: &mut [T]) {
        for i in (1..all.len()).rev() {
            all.swap(i, self.below(i as u64 + 1) as usize);
        }
    }

    /// Any direction, with a length of 1.
    pub fn way(&mut self) -> Vec3 {
        let y = self.number(-1.0..=1.0);
        let (sin, cos) = (self.part() * std::f32::consts::TAU).sin_cos();
        let level = (1.0 - y * y).max(0.0).sqrt();
        Vec3::new(cos * level, y, sin * level)
    }

    /// Any place in a ball around 0, everywhere as likely.
    pub fn in_ball(&mut self, radius: f32) -> Vec3 {
        self.way() * radius * self.part().cbrt()
    }

    /// Any place on level ground in a circle around 0, everywhere as likely.
    pub fn in_circle(&mut self, radius: f32) -> Vec3 {
        let (sin, cos) = (self.part() * std::f32::consts::TAU).sin_cos();
        Vec3::new(cos, 0.0, sin) * radius * self.part().sqrt()
    }

    /// One of many that have nothing to do with each other.
    pub(crate) fn of(roll: u64, index: u64) -> Self {
        Self(roll ^ index.wrapping_mul(0xD6E8_FEB8_6659_FD93))
    }

    /// Any number from 0 up to, but not, 1. It has as many digits as an f32.
    pub fn part(&mut self) -> f32 {
        (self.roll() >> 40) as f32 / (1_u64 << 24) as f32
    }

    /// Any number of 64 bits.
    // SplitMix64, by Sebastiano Vigna, in the public domain.
    pub fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Below a number that is not 0.
    fn below(&mut self, end: u64) -> u64 {
        ((u128::from(self.roll()) * u128::from(end)) >> 64) as u64
    }
}

impl Me<'_> {
    /// The chance of the whole game, with more than the functions here:
    /// `me.dice().shuffle(&mut cards)`.
    pub fn dice(&mut self) -> Mut<'_, Dice> {
        self.world().resource_mut()
    }

    /// Lets chance go the same way every time, such as for the same level again.
    pub fn set_seed(&mut self, seed: u64) {
        *self.dice() = Dice::new(seed);
    }

    /// Any number from 0 up to, but not, 1.
    pub fn random(&mut self) -> f32 {
        self.dice().part()
    }

    /// Any number in a range, as in `me.random_in(0.5..=2.0)`.
    pub fn random_in(&mut self, range: RangeInclusive<f32>) -> f32 {
        self.dice().number(range)
    }

    /// Any whole number in a range, with both ends: `me.random_whole(1..=6)` is a dice.
    pub fn random_whole(&mut self, range: RangeInclusive<i32>) -> i32 {
        self.dice().whole(range)
    }

    /// Whether something happens that does so in this part of all cases, from 0 to 1.
    pub fn chance(&mut self, part: f32) -> bool {
        self.dice().chance(part)
    }

    /// Any of several things. Nothing if there are none.
    pub fn pick<'a, T>(&mut self, all: &'a [T]) -> Option<&'a T> {
        self.dice().pick(all)
    }

    /// Any direction, with a length of 1.
    pub fn random_way(&mut self) -> Vec3 {
        self.dice().way()
    }
}

/// A number from -1 to 1 for every place, which changes softly from one to the next: for hills,
/// flames, clouds and a camera that shakes. The same place and seed always give the same. Something
/// changes about once in each metre, so `noise(place * 0.1, 0)` has hills of ten metres.
pub fn noise(place: Vec3, seed: u64) -> f32 {
    let corner = place.floor();
    let within = place - corner;
    // Level at the corners and without a sudden change of the slope there.
    let soft = within * within * within * (within * (within * 6.0 - 15.0) + 10.0);
    let slope = |x: u8, y: u8, z: u8| {
        let step = Vec3::new(f32::from(x), f32::from(y), f32::from(z));
        let [a, b, c] = (corner + step).to_array().map(|v| v as i64 as u64);
        let mut dice = Dice::of(seed, a);
        dice = Dice::of(dice.roll(), b);
        dice = Dice::of(dice.roll(), c);
        // Towards the middle of one of the twelve edges of a cube.
        let roll = dice.roll();
        let one = |bit: u64| if roll >> bit & 1 == 0 { 1.0 } else { -1.0 };
        let way = match (roll >> 32) % 3 {
            0 => Vec3::new(0.0, one(0), one(1)),
            1 => Vec3::new(one(0), 0.0, one(1)),
            _ => Vec3::new(one(0), one(1), 0.0),
        };
        way.dot(within - step)
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let row = |y, z| mix(slope(0, y, z), slope(1, y, z), soft.x);
    let sheet = |z| mix(row(0, z), row(1, z), soft.y);
    let all = mix(sheet(0), sheet(1), soft.z);
    if all.is_finite() {
        all.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavy_things_come_more_often() {
        let mut dice = Dice::new(3);
        let all = [("a", 1.0), ("b", 3.0), ("c", 0.0), ("d", f32::NAN)];
        let mut count = [0; 2];
        for _ in 0..4000 {
            match dice.pick_by(&all, |i| i.1).unwrap().0 {
                "a" => count[0] += 1,
                "b" => count[1] += 1,
                other => panic!("{other} has no weight"),
            }
        }
        assert!((850..1150).contains(&count[0]), "{count:?}");
        assert!(dice.pick_by(&all[2..], |i| i.1).is_none());
    }

    #[test]
    fn a_shuffle_loses_nothing_and_is_fair() {
        let mut dice = Dice::new(5);
        let mut first = [0; 4];
        for _ in 0..4000 {
            let mut cards = [0, 1, 2, 3];
            dice.shuffle(&mut cards);
            first[cards[0]] += 1;
            cards.sort_unstable();
            assert_eq!(cards, [0, 1, 2, 3]);
        }
        assert!(first.iter().all(|n| (850..1150).contains(n)), "{first:?}");
        dice.shuffle::<u8>(&mut []);
    }

    #[test]
    fn places_are_spread_evenly() {
        let mut dice = Dice::new(8);
        let places: Vec<Vec3> = (0..8000).map(|_| dice.in_ball(2.0)).collect();
        assert!(places.iter().all(|p| p.length() <= 2.0001));
        // Half as wide is an eighth of the space.
        let near = places.iter().filter(|p| p.length() < 1.0).count();
        assert!((850..1150).contains(&near), "{near}");
        let near = (0..4000).filter(|_| dice.in_circle(2.0).length() < 1.0);
        let near = near.count();
        assert!((850..1150).contains(&near), "{near}");
    }

    #[test]
    fn noise_is_soft_and_the_same_again() {
        let at = |i: i32| Vec3::new(i as f32 * 0.01, 0.37, -4.2);
        let (mut least, mut most) = (0.0_f32, 0.0_f32);
        for i in -5000..5000 {
            let (a, b) = (noise(at(i), 1), noise(at(i + 1), 1));
            assert!((a - b).abs() < 0.05, "{i}: {a} {b}");
            (least, most) = (least.min(a), most.max(a));
        }
        assert!(least < -0.4 && most > 0.4, "{least} {most}");
        assert_eq!(noise(at(7), 1), noise(at(7), 1));
        assert_ne!(noise(at(7), 1), noise(at(7), 2));
        assert_eq!(noise(Vec3::splat(f32::NAN), 1), 0.0);
    }
}
