//! Ways to get from one value to another.

use std::f32::consts::TAU;
use std::ops::{Add, Mul, Sub};

use ae_world::glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

crate::choices! {
    /// How something goes from its beginning to its end. As a field of a script it can be chosen
    /// in the editor.
    pub enum Ease {
        /// Begins and ends gently, as [`ease`](crate::ease) does.
        Gentle,
        /// Always as fast.
        Even,
        /// Begins slowly and gets faster.
        SlowStart,
        /// Begins fast and gets slower.
        SlowEnd,
        /// Takes a little run-up in the other direction.
        RunUp,
        /// Goes a little too far and comes back.
        Overshoot,
        /// Swings around its end like something on a rubber band.
        Swing,
        /// Falls to its end and bounces there.
        Bounce,
    }
}

impl Ease {
    /// How far it is after this part of the time. Both go from 0 to 1, but the result can be
    /// outside of that in between.
    pub fn at(self, part: f32) -> f32 {
        let t = part.clamp(0.0, 1.0);
        let left = 1.0 - t;
        match self {
            Self::Gentle => crate::ease(t),
            Self::Even => t,
            Self::SlowStart => t * t * t,
            Self::SlowEnd => 1.0 - left * left * left,
            Self::RunUp => back(t),
            Self::Overshoot => 1.0 - back(left),
            // Three times around, and still at the end.
            Self::Swing => 1.0 - left * left * left * (t * TAU * 3.0).cos(),
            Self::Bounce => bounce(t),
        }
    }
}

/// Goes back by a tenth of the way first.
fn back(t: f32) -> f32 {
    const FAR: f32 = 1.7;
    t * t * ((FAR + 1.0) * t - FAR)
}

/// A fall, and three jumps that are each half as long as the one before.
fn bounce(t: f32) -> f32 {
    // The fall is half of a jump: 1/2 + 1/2 + 1/4 + 1/8 of its length.
    const FALL: f32 = 1.0 / 2.75;
    let mut start = -FALL;
    let mut long = 2.0 * FALL;
    while t > start + long && long > 0.2 {
        start += long;
        long *= 0.5;
    }
    let from_middle = (t - start - long * 0.5) / FALL;
    let high = long * 0.5 / FALL;
    (1.0 - (high * high - from_middle * from_middle)).clamp(0.0, 1.0)
}

/// What a [`Spring`] can move: `f32`, [`Vec2`] and [`Vec3`].
pub trait Springy:
    Copy + Default + Add<Output = Self> + Sub<Output = Self> + Mul<f32, Output = Self>
{
    /// Whether it is a number that one can go on with.
    #[doc(hidden)]
    fn is_sound(self) -> bool;
}

impl Springy for f32 {
    fn is_sound(self) -> bool {
        self.is_finite()
    }
}

impl Springy for Vec2 {
    fn is_sound(self) -> bool {
        self.is_finite()
    }
}

impl Springy for Vec3 {
    fn is_sound(self) -> bool {
        self.is_finite()
    }
}

/// A value that follows another one softly, wherever that goes: a camera behind its hero, a bar
/// that shows health, a door that swings. The same at 30 and at 240 frames a second.
///
/// ```
/// use ae_script::Spring;
///
/// let mut height = Spring::new(0.0_f32);
/// for _ in 0..120 {
///     height.follow(10.0, 0.3, 1.0 / 60.0);
/// }
/// assert!((height.value - 10.0).abs() < 0.01);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Spring<T> {
    /// Where it is.
    pub value: T,
    /// How fast it goes, in each second. A push is an addition to it.
    pub speed: T,
}

impl<T: Springy> Spring<T> {
    /// One that rests.
    pub fn new(value: T) -> Self {
        let speed = T::default();
        Self { value, speed }
    }

    /// Follows without ever going too far. After `seconds` it has done nine tenths of the way.
    /// `delta` is the time since the last time, [`Me::delta`](crate::Me::delta).
    pub fn follow(&mut self, goal: T, seconds: f32, delta: f32) -> T {
        // (1 + x) e^-x is a tenth there.
        let rate = 3.89 / seconds.max(1e-4);
        self.go(goal, delta, |x, v, t| {
            let fade = (-rate * t).exp();
            let push = v + x * rate;
            ((x + push * t) * fade, (v - push * (rate * t)) * fade)
        })
    }

    /// Follows and swings around the goal, `swings` times in each second. `rest` says how soon it
    /// calms down: 0 is never, and 1 at once, without a swing.
    pub fn swing(&mut self, goal: T, swings: f32, rest: f32, delta: f32) -> T {
        let around = swings.max(0.0) * TAU;
        let rest = rest.clamp(0.0, 1.0);
        if rest > 0.999 || around < 1e-4 {
            return self.follow(goal, 3.89 / around.max(1e-4), delta);
        }
        let rate = around * rest;
        let turn = around * (1.0 - rest * rest).sqrt();
        self.go(goal, delta, |x, v, t| {
            let fade = (-rate * t).exp();
            let (sin, cos) = (turn * t).sin_cos();
            let side = (v + x * rate) * (1.0 / turn);
            let now = (x * cos + side * sin) * fade;
            let speed = (side * cos - x * sin) * (turn * fade) - now * rate;
            (now, speed)
        })
    }

    /// Exact for any time, as long as the goal stays where it is.
    fn go(&mut self, goal: T, delta: f32, step: impl FnOnce(T, T, f32) -> (T, T)) -> T {
        let (away, speed) = step(self.value - goal, self.speed, delta.max(0.0));
        let value = goal + away;
        if value.is_sound() && speed.is_sound() {
            (self.value, self.speed) = (value, speed);
        }
        self.value
    }
}

/// The shortest way from one angle to another in degrees, from -180 to 180.
pub fn turn_between(from: f32, to: f32) -> f32 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

/// A value that comes and goes between 0 and 1, `rounds` times in each second, as in `pulse(me.time(), 0.5)`: for something
/// that glows or floats.
pub fn pulse(seconds: f64, rounds: f32) -> f32 {
    let round = (seconds * f64::from(rounds)).fract() as f32;
    0.5 - 0.5 * (round * TAU).cos()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_begins_and_ends_where_it_should() {
        for ease in Ease::ALL {
            assert!(ease.at(0.0).abs() < 1e-3, "{ease:?} {}", ease.at(0.0));
            assert!((ease.at(1.0) - 1.0).abs() < 1e-3, "{ease:?}");
            assert_eq!(ease.at(7.0), ease.at(1.0));
            let mut before = ease.at(0.0);
            for i in 1..=1000 {
                let now = ease.at(i as f32 / 1000.0);
                assert!((now - before).abs() < 0.03, "{ease:?} jumps at {i}");
                before = now;
            }
        }
        let most = |ease: Ease| (0..100).fold(0.0_f32, |m, i| m.max(ease.at(i as f32 / 100.0)));
        assert!(most(Ease::Overshoot) > 1.05 && most(Ease::Swing) > 1.05);
        assert!(most(Ease::Bounce) <= 1.0);
    }

    #[test]
    fn a_spring_does_not_depend_on_the_frames() {
        let run = |frames: u16, swings: bool| {
            let mut spring = Spring::new(Vec3::ZERO);
            for _ in 0..frames {
                let delta = 0.5 / f32::from(frames);
                if swings {
                    spring.swing(Vec3::X, 2.0, 0.2, delta);
                } else {
                    spring.follow(Vec3::X, 0.5, delta);
                }
            }
            spring
        };
        for swings in [false, true] {
            let (few, many) = (run(3, swings), run(300, swings));
            assert!((few.value - many.value).length() < 1e-3, "{few:?} {many:?}");
            assert!((few.speed - many.speed).length() < 1e-2, "{few:?} {many:?}");
        }
        assert!((run(30, false).value.x - 0.9).abs() < 0.01);
    }

    #[test]
    fn springs_take_anything() {
        let mut spring = Spring::new(1.0_f32);
        spring.follow(f32::NAN, 1.0, 0.1);
        spring.follow(2.0, 0.0, 0.1);
        spring.swing(2.0, 0.0, 0.0, 0.1);
        spring.swing(2.0, 1e9, 0.5, 1e9);
        assert!(spring.value.is_finite() && spring.speed.is_finite());
        let (mut most, mut swing) = (0.0_f32, Spring::new(0.0_f32));
        for _ in 0..200 {
            most = most.max(swing.swing(1.0, 1.0, 0.2, 0.01));
        }
        assert!((1.3..1.7).contains(&most), "{most}");
    }

    #[test]
    fn angles_go_the_short_way() {
        assert_eq!(turn_between(350.0, 10.0), 20.0);
        assert_eq!(turn_between(10.0, 350.0), -20.0);
        assert!(pulse(0.0, 2.0) < 1e-6 && pulse(0.25, 2.0) > 0.999);
    }
}
