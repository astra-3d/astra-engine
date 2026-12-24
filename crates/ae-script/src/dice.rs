//! Chance.

use std::ops::RangeInclusive;
use std::time::{SystemTime, UNIX_EPOCH};

use ae_ecs::prelude::*;
use ae_world::glam::Vec3;

use crate::Me;

/// Where chance comes from. Not for secrets.
#[derive(Resource)]
pub(crate) struct Dice(u64);

impl Default for Dice {
    /// Another one every time.
    fn default() -> Self {
        let time = SystemTime::now().duration_since(UNIX_EPOCH);
        Self(time.map_or(1, |t| t.as_nanos() as u64))
    }
}

impl Dice {
    /// One of many that have nothing to do with each other.
    pub(crate) fn of(roll: u64, index: u64) -> Self {
        Self(roll ^ index.wrapping_mul(0xD6E8_FEB8_6659_FD93))
    }

    /// From 0 up to, but not, 1. It has as many digits as an f32.
    pub(crate) fn part(&mut self) -> f32 {
        (self.roll() >> 40) as f32 / (1_u64 << 24) as f32
    }

    /// SplitMix64, by Sebastiano Vigna, in the public domain.
    pub(crate) fn roll(&mut self) -> u64 {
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
    fn dice(&mut self) -> Mut<'_, Dice> {
        self.world().resource_mut()
    }

    /// Lets chance go the same way every time, such as for the same level again.
    pub fn set_seed(&mut self, seed: u64) {
        self.dice().0 = seed;
    }

    /// Any number from 0 up to, but not, 1.
    pub fn random(&mut self) -> f32 {
        self.dice().part()
    }

    /// Any number in a range, as in `me.random_in(0.5..=2.0)`.
    pub fn random_in(&mut self, range: RangeInclusive<f32>) -> f32 {
        let part = self.random();
        range.start() + (range.end() - range.start()) * part
    }

    /// Any whole number in a range, with both ends: `me.random_whole(1..=6)` is a dice.
    pub fn random_whole(&mut self, range: RangeInclusive<i32>) -> i32 {
        let (a, b) = range.into_inner();
        let (a, b) = (i64::from(a.min(b)), i64::from(a.max(b)));
        (a + self.dice().below((b - a + 1) as u64) as i64) as i32
    }

    /// Whether something happens that does so in this part of all cases, from 0 to 1.
    pub fn chance(&mut self, part: f32) -> bool {
        self.random() < part
    }

    /// Any of several things. Nothing if there are none.
    pub fn pick<'a, T>(&mut self, all: &'a [T]) -> Option<&'a T> {
        if all.is_empty() {
            return None;
        }
        all.get(self.dice().below(all.len() as u64) as usize)
    }

    /// Any direction, with a length of 1.
    pub fn random_way(&mut self) -> Vec3 {
        let y = self.random_in(-1.0..=1.0);
        let (sin, cos) = (self.random() * std::f32::consts::TAU).sin_cos();
        let level = (1.0 - y * y).max(0.0).sqrt();
        Vec3::new(cos * level, y, sin * level)
    }
}
