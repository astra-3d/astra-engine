//! Why a lake or river cannot be.

use std::fmt;

/// What is wrong with the numbers of a lake or a river. Points are counted from 0, over the
/// outline first and then over the islands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refused {
    /// This value is not a number, or not one that can be.
    Value(&'static str),
    /// A point is not a number, or more than 16 km from the middle of the sector.
    Place(usize),
    /// There are too few points: an outline needs three, and a river two.
    TooFew,
    /// There are too many points. The highest number is given.
    TooMany(usize),
    /// A point is at the same place as the next one, or closer than 1 m in a river.
    TooClose(usize),
    /// The outline crosses itself or an island: at the lines from these two points.
    Crosses(usize, usize),
    /// An island is not in the water. They are counted from 0.
    IslandOutside(usize),
    /// The river goes up after this point.
    Uphill(usize),
    /// The river turns more tightly than it is wide, after this point.
    TooTight(usize),
    /// The river does not reach the other water.
    NeverMeets,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Value(name) => write!(f, "{name} has a value that cannot be"),
            Self::Place(i) => write!(f, "point {i} is no place within 16 km of its sector"),
            Self::TooFew => write!(f, "there are too few points"),
            Self::TooMany(most) => write!(f, "there are more than {most} points"),
            Self::TooClose(i) => write!(f, "point {i} is too close to the next one"),
            Self::Crosses(a, b) => write!(f, "the lines from points {a} and {b} cross"),
            Self::IslandOutside(i) => write!(f, "island {i} is not in the water"),
            Self::Uphill(i) => write!(f, "the river goes up after point {i}"),
            Self::TooTight(i) => write!(f, "the river turns too tightly after point {i}"),
            Self::NeverMeets => write!(f, "the river does not reach the other water"),
        }
    }
}

impl std::error::Error for Refused {}

/// How far points may be from the middle of their sector. Up to here, steps of a 1024th of a
/// metre are exact.
pub(crate) const FARTHEST: f32 = 16_000.0;

/// Moves a point to the nearest 1024th of a metre, so that differences between points have no
/// error, whichever sector they are seen from.
pub(crate) fn snap(point: [f32; 2]) -> [f32; 2] {
    point.map(|v| (v * 1024.0).round() / 1024.0)
}

/// Checks a number and gives it back.
pub(crate) fn within(
    name: &'static str,
    value: f32,
    range: std::ops::RangeInclusive<f32>,
) -> Result<f32, Refused> {
    if range.contains(&value) {
        Ok(value)
    } else {
        Err(Refused::Value(name))
    }
}

pub(crate) fn check_place(i: usize, place: [f32; 2]) -> Result<[f32; 2], Refused> {
    if place.iter().all(|v| v.abs() <= FARTHEST) {
        Ok(snap(place))
    } else {
        Err(Refused::Place(i))
    }
}
