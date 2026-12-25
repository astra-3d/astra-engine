//! Settings that are made of others: curves, colours that change, ranges, and places in a plane.

use std::ops::RangeInclusive;

use ae_scene::{Holds, Settings, Value};
use ae_world::glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::field::{Field, Hue, List, group, grouped};

crate::group! {
    /// A point of a curve.
    pub struct CurvePoint {
        /// Where it is along the curve.
        pub at: f32 = 0.0,
        /// What the curve is there.
        pub value: f32 = 0.0,
    }
}

crate::group! {
    /// A colour of a gradient.
    pub struct GradientPoint {
        /// Where it is, from 0 to 1.
        #[range(0.0..=1.0)]
        pub at: f32 = 0.0,
        /// The colour there.
        pub color: Hue = Hue([1.0, 1.0, 1.0]),
    }
}

impl PartialEq for CurvePoint {
    fn eq(&self, other: &Self) -> bool {
        (self.at, self.value) == (other.at, other.value)
    }
}

impl PartialEq for GradientPoint {
    fn eq(&self, other: &Self) -> bool {
        (self.at, self.color) == (other.at, other.color)
    }
}

/// A number that depends on another one, set by points in the editor: how hard a hit is after so
/// many metres, or how much experience the next level needs.
///
/// It goes softly through all points and never beyond them. Before the first and after the last
/// it stays as it is there.
///
/// ```
/// use ae_script::Curve;
///
/// let harm = Curve::new(&[(0.0, 50.0), (10.0, 40.0), (30.0, 0.0)]);
/// assert_eq!(harm.at(10.0), 40.0);
/// assert_eq!(harm.at(100.0), 0.0);
/// ```
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Curve(Vec<CurvePoint>);

impl Curve {
    /// A curve through these points: where, and how much. Their order does not matter.
    pub fn new(points: &[(f32, f32)]) -> Self {
        let points = points.iter().map(|&(at, value)| CurvePoint { at, value });
        Self::of(points.collect())
    }

    fn of(mut points: Vec<CurvePoint>) -> Self {
        points.retain(|p| p.at.is_finite() && p.value.is_finite());
        points.sort_by(|a, b| a.at.total_cmp(&b.at));
        Self(points)
    }

    /// What it is there. Without points it is 0.
    pub fn at(&self, at: f32) -> f32 {
        let all = &self.0;
        let next = all.partition_point(|p| p.at <= at);
        let (Some(b), Some(i)) = (all.get(next), next.checked_sub(1)) else {
            let end = if next == 0 { all.first() } else { all.last() };
            return end.map_or(0.0, |p| p.value);
        };
        let a = &all[i];
        let wide = b.at - a.at;
        let (from, to) = (self.slope(i) * wide, self.slope(next) * wide);
        // Hermite, from the value and slope at both ends.
        let t = (at - a.at) / wide;
        let (t2, t3) = (t * t, t * t * t);
        a.value * (2.0 * t3 - 3.0 * t2 + 1.0)
            + from * (t3 - 2.0 * t2 + t)
            + b.value * (3.0 * t2 - 2.0 * t3)
            + to * (t3 - t2)
    }

    /// How steep it is at a point. Level where it turns around, and never so steep that it would
    /// leave the space between two points.
    fn slope(&self, i: usize) -> f32 {
        let all = &self.0;
        let steep = |i: usize| {
            let wide = all[i + 1].at - all[i].at;
            (wide > 0.0).then(|| (all[i + 1].value - all[i].value) / wide)
        };
        let before = i.checked_sub(1).and_then(steep);
        let after = (i + 1 < all.len()).then(|| steep(i)).flatten();
        match (before, after) {
            (Some(a), Some(b)) if a * b <= 0.0 => 0.0,
            // The harmonic mean is below three times the smaller one, which is steep enough.
            (Some(a), Some(b)) => 2.0 * a * b / (a + b),
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => 0.0,
        }
    }

    /// Where it begins and ends. Nothing without points.
    pub fn range(&self) -> Option<RangeInclusive<f32>> {
        Some(self.0.first()?.at..=self.0.last()?.at)
    }

    /// Its points in their order.
    pub fn points(&self) -> &[CurvePoint] {
        &self.0
    }
}

/// Colours that turn into each other, from 0 to 1: for the sky of a day, or a bar that gets red.
///
/// ```
/// use ae_script::{Gradient, Hue};
///
/// let health = Gradient::new(&[(0.0, Hue::hex(0xFF0000)), (1.0, Hue::hex(0x00FF00))]);
/// assert_eq!(health.at(0.5), Hue([0.5, 0.5, 0.0]));
/// ```
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Gradient(Vec<GradientPoint>);

impl Gradient {
    /// One with these colours. Their order does not matter.
    pub fn new(colors: &[(f32, Hue)]) -> Self {
        let points = colors
            .iter()
            .map(|&(at, color)| GradientPoint { at, color });
        Self::of(points.collect())
    }

    fn of(mut points: Vec<GradientPoint>) -> Self {
        points.retain(|p| p.at.is_finite());
        points.sort_by(|a, b| a.at.total_cmp(&b.at));
        Self(points)
    }

    /// The colour there. Without colours it is white.
    pub fn at(&self, at: f32) -> Hue {
        let all = &self.0;
        let next = all.partition_point(|p| p.at <= at);
        let (Some(b), Some(a)) = (all.get(next), next.checked_sub(1).map(|i| &all[i])) else {
            let end = if next == 0 { all.first() } else { all.last() };
            return end.map_or(Hue([1.0; 3]), |p| p.color);
        };
        let part = (at - a.at) / (b.at - a.at);
        Hue(std::array::from_fn(|i| {
            a.color.0[i] + (b.color.0[i] - a.color.0[i]) * part
        }))
    }

    /// Its colours in their order.
    pub fn points(&self) -> &[GradientPoint] {
        &self.0
    }
}

macro_rules! points {
    ($name:ident, $point:ident) => {
        impl Field for $name {
            type End = ();

            fn holds(self, _: Option<RangeInclusive<()>>, _: &'static str) -> Holds {
                self.0.holds(None, "")
            }

            fn fits(holds: &Holds) -> bool {
                Vec::<$point>::fits(holds)
            }

            fn read(from: &Settings<'_>, key: &str) -> Self {
                Self::of(Vec::read(from, key))
            }

            fn value(&self) -> Value {
                self.0.value()
            }
        }
    };
}

points!(Curve, CurvePoint);
points!(Gradient, GradientPoint);

/// Two settings of the same type, side by side in a group.
fn pair<F: Field>(
    keys: [&'static str; 2],
    values: [F; 2],
    range: Option<RangeInclusive<F::End>>,
    unit: &'static str,
) -> Holds
where
    F::End: Clone,
{
    let mut list = List::default();
    for (key, value) in keys.into_iter().zip(values) {
        list.add(key, &[], value, range.clone(), unit);
    }
    group(list)
}

fn is_pair<F: Field>(keys: [&str; 2], holds: &Holds) -> bool {
    let Holds::Group([a, b]) = holds else {
        return false;
    };
    [a.key, b.key] == keys && F::fits(&a.holds) && F::fits(&b.holds)
}

fn read_pair<F: Field + Default + Copy>(keys: [&str; 2], from: &Settings<'_>, key: &str) -> [F; 2] {
    let group = from.group(key);
    keys.map(|key| F::read(&group, key))
}

const ENDS: [&str; 2] = ["from", "to"];
const PLANE: [&str; 2] = ["x", "y"];

/// From where to where, as in `pause: RangeInclusive<f32> = 1.0..=3.0`. The
/// inspector shows both ends.
macro_rules! ranges {
    ($($number:ty),*) => {$(
        impl Field for RangeInclusive<$number> {
            type End = $number;

            fn holds(self, range: Option<Self>, unit: &'static str) -> Holds {
                pair(ENDS, [*self.start(), *self.end()], range, unit)
            }

            fn fits(holds: &Holds) -> bool {
                is_pair::<$number>(ENDS, holds)
            }

            fn read(from: &Settings<'_>, key: &str) -> Self {
                let [a, b] = read_pair::<$number>(ENDS, from, key);
                // The other way around it would hold nothing.
                if b < a { b..=a } else { a..=b }
            }

            fn value(&self) -> Value {
                let ends = [self.start().value(), self.end().value()];
                let [a, b] = ends;
                grouped([(ENDS[0], a), (ENDS[1], b)])
            }
        }
    )*};
}

ranges!(f32, i32, u32);

impl Field for Vec2 {
    type End = f32;

    fn holds(self, range: Option<RangeInclusive<f32>>, unit: &'static str) -> Holds {
        pair(PLANE, self.to_array(), range, unit)
    }

    fn fits(holds: &Holds) -> bool {
        is_pair::<f32>(PLANE, holds)
    }

    fn read(from: &Settings<'_>, key: &str) -> Self {
        read_pair(PLANE, from, key).into()
    }

    fn value(&self) -> Value {
        grouped([(PLANE[0], self.x.value()), (PLANE[1], self.y.value())])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_stays_between_its_points() {
        let points = [(3.0, 1.0), (0.0, 0.0), (1.0, 0.1), (2.0, 5.0), (4.0, 1.0)];
        let curve = Curve::new(&points);
        for (at, value) in points {
            assert!((curve.at(at) - value).abs() < 1e-5);
        }
        assert_eq!((curve.at(-9.0), curve.at(9.0)), (0.0, 1.0));
        assert_eq!(curve.range(), Some(0.0..=4.0));
        let mut before = curve.at(0.0);
        for i in 0..=400 {
            let now = curve.at(i as f32 * 0.01);
            assert!((-1e-4..=5.0001).contains(&now), "{now}");
            assert!((now - before).abs() < 0.12, "it jumps at {i}");
            if i <= 200 {
                assert!(now >= before - 1e-4, "it goes back at {i}");
            }
            before = now;
        }
        // Two points are a line.
        let line = Curve::new(&[(0.0, 0.0), (2.0, 4.0)]);
        assert!((line.at(0.5) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn curves_take_anything() {
        assert_eq!(Curve::default().at(1.0), 0.0);
        let odd = Curve::new(&[(1.0, 2.0), (1.0, 3.0), (f32::NAN, 1.0), (2.0, 3.0)]);
        for at in [0.0, 1.0, 1.5, 2.0, f32::NAN, f32::INFINITY] {
            assert!(odd.at(at).is_finite(), "{at}");
        }
        assert_eq!(Gradient::default().at(0.5), Hue([1.0; 3]));
    }
}
