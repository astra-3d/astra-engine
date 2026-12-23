//! What the bottom and the size of a water do to its waves.

/// The functions `held` and `held_more` for shaders. Their text is in the
/// [crate docs](crate#shallow-water).
pub const SHALLOW_WGSL: &str = include_str!("shallow.wgsl");

/// By how many metres [`Shallow::calm`] may change over one metre along x or z. With more, a
/// wave could fold over itself on its way to the shore.
pub const STEEPEST: f32 = 0.35;

/// The part of the depth that is always left under a trough.
pub(crate) const TROUGH: f32 = 0.9;

/// What waves feel at a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shallow {
    /// The depth that waves feel, in metres: never more than the real one, 0 at the shore, and
    /// with slopes of at most [`STEEPEST`].
    pub calm: f32,
    /// How `calm` changes along x and z, in metres per metre.
    pub slope: [f32; 2],
    /// The length of the longest waves that the water has room for, divided by 2π.
    pub reach: f32,
}

impl Shallow {
    /// The open sea far from any coast.
    pub const DEEP: Self = Self {
        calm: 1e6,
        slope: [0.0; 2],
        reach: 1e6,
    };
}

/// How long the waves are that wind can make on water of this size, in metres.
///
/// Twice the length with the most energy in a storm of 20 m/s, from the same measurements as
/// [`Spectrum`](crate::Spectrum). 2 km of water give 14 m, and 10 km give 41 m.
pub fn longest_wave(size: f32) -> f32 {
    let part = (size.max(0.0) * 20.0 / 96.236).cbrt();
    0.2547 * part * part
}

fn min(a: f32, b: f32) -> f32 {
    a.min(b)
}

fn max(a: f32, b: f32) -> f32 {
    a.max(b)
}

// The two functions of `shallow.wgsl`. `return` and `f32` literals look odd here, but keep the
// text the same.

/// The part of a wave's height that is left.
#[expect(clippy::needless_return)]
#[inline(always)]
pub fn held(number: f32, calm: f32, reach: f32) -> f32 {
    let feel = min(max(number * calm * 0.6666667, 0.0), 1.0);
    let room = min(max(number * reach - 1.0, 0.0), 1.0);
    return feel * feel * (3.0 - 2.0 * feel) * room;
}

/// How much more of it is left for each metre that the water gets deeper.
#[expect(clippy::needless_return)]
#[inline(always)]
pub fn held_more(number: f32, calm: f32, reach: f32) -> f32 {
    let feel = min(max(number * calm * 0.6666667, 0.0), 1.0);
    let room = min(max(number * reach - 1.0, 0.0), 1.0);
    return 4.0 * feel * (1.0 - feel) * number * room;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text of a function without comments and spaces.
    fn body(source: &str, name: &str) -> String {
        let start = source.find(&format!("fn {name}(")).expect("it is there");
        let end = start + source[start..].find("\n}").expect("it ends");
        source[start..end].split_whitespace().collect()
    }

    #[test]
    fn shaders_do_the_same() {
        let rust = include_str!("shallow.rs");
        for name in ["held", "held_more"] {
            assert_eq!(body(rust, name), body(SHALLOW_WGSL, name));
        }
        // The docs show the same text.
        let docs = include_str!("lib.rs").replace("//! ", "");
        for name in ["held", "held_more"] {
            assert_eq!(body(&docs, name), body(SHALLOW_WGSL, name));
        }
    }

    #[test]
    fn long_waves_feel_the_bottom_first() {
        let number = |length: f32| std::f32::consts::TAU / length;
        for depth in [0.5_f32, 2.0, 10.0, 40.0] {
            let parts = [8.0, 30.0, 120.0, 500.0].map(|l| held(number(l), depth, 1e6));
            assert!(parts.is_sorted_by(|a, b| a >= b), "{depth} m: {parts:?}");
        }
        assert_eq!(held(number(1000.0), 240.0, 1e6), 1.0);
        assert_eq!(held(number(8.0), 0.0, 1e6), 0.0);
        assert_eq!(held(number(8.0), -3.0, 1e6), 0.0);
        // Waves that are as long as the longest are gone, and those half as long are all there.
        let reach = 40.0 / std::f32::consts::TAU;
        assert!(held(number(40.0), 1e6, reach) < 1e-5);
        assert!(held(number(19.9), 1e6, reach) == 1.0);
    }

    #[test]
    fn the_change_is_that_of_the_part() {
        for i in 1..200 {
            let (number, depth) = (0.05 + i as f32 * 0.003, i as f32 * 0.04);
            let step = 1e-2;
            let up = held(number, depth + step, 1e6) - held(number, depth - step, 1e6);
            let more = held_more(number, depth, 1e6);
            assert!((up / (2.0 * step) - more).abs() < 2e-3, "{number} {depth}");
        }
    }

    #[test]
    fn small_water_has_short_waves() {
        assert!((longest_wave(2_000.0) - 14.1).abs() < 0.2);
        assert!((longest_wave(10_000.0) - 41.3).abs() < 0.5);
        assert_eq!(longest_wave(-1.0), 0.0);
    }
}
