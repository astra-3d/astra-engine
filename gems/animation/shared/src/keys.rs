//! Values that change from key to key.

use astra_engine::math::Vec4;
use astra_engine::prelude::*;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// How a value goes on from a key to the next one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// In a curve through all keys, which never goes further than they do.
    #[default]
    Soft,
    /// Always as fast.
    Even,
    /// Not at all. It jumps at the next key.
    Hold,
}

/// A value at a time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound = "")]
pub struct Key<T: Keyed> {
    /// In seconds.
    pub at: f32,
    /// The value.
    #[serde(serialize_with = "write", deserialize_with = "read")]
    pub to: T,
    /// How it goes on from here.
    #[serde(default, skip_serializing_if = "is_soft")]
    pub how: How,
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde wants it")]
fn is_soft(how: &How) -> bool {
    *how == How::Soft
}

fn write<T: Keyed, S: Serializer>(value: &T, to: S) -> Result<S::Ok, S::Error> {
    value.save().serialize(to)
}

fn read<'a, T: Keyed, D: Deserializer<'a>>(from: D) -> Result<T, D::Error> {
    T::Saved::deserialize(from).map(T::load)
}

/// A value that can have keys.
pub trait Keyed: Copy {
    /// How it is in a file.
    type Saved: Serialize + DeserializeOwned;
    /// For a file.
    fn save(self) -> Self::Saved;
    /// From a file.
    fn load(saved: Self::Saved) -> Self;
    /// Its numbers.
    fn parts(self) -> Vec4;
    /// The value with some numbers.
    fn of(parts: Vec4) -> Self;
    /// The same value on the side of another one, for turns, which have two sides.
    fn beside(parts: Vec4, _other: Vec4) -> Vec4 {
        parts
    }
}

impl Keyed for f32 {
    type Saved = f32;
    fn save(self) -> f32 {
        self
    }
    fn load(saved: f32) -> Self {
        saved
    }
    fn parts(self) -> Vec4 {
        Vec4::X * self
    }
    fn of(parts: Vec4) -> Self {
        parts.x
    }
}

impl Keyed for Vec3 {
    type Saved = [f32; 3];
    fn save(self) -> [f32; 3] {
        self.into()
    }
    fn load(saved: [f32; 3]) -> Self {
        saved.into()
    }
    fn parts(self) -> Vec4 {
        self.extend(0.0)
    }
    fn of(parts: Vec4) -> Self {
        parts.truncate()
    }
}

impl Keyed for Quat {
    type Saved = [f32; 4];
    fn save(self) -> [f32; 4] {
        self.into()
    }
    fn load(saved: [f32; 4]) -> Self {
        let turn = Self::from_array(saved);
        // What was written here stays the same to the last digit.
        if (turn.length_squared() - 1.0).abs() < 1e-5 {
            turn
        } else {
            Self::of(Vec4::from(saved))
        }
    }
    fn parts(self) -> Vec4 {
        self.into()
    }
    fn of(parts: Vec4) -> Self {
        if parts.length_squared() > 1e-9 {
            Self::from_vec4(parts).normalize()
        } else {
            Self::IDENTITY
        }
    }
    fn beside(parts: Vec4, other: Vec4) -> Vec4 {
        if parts.dot(other) < 0.0 {
            -parts
        } else {
            parts
        }
    }
}

/// The value at a time. The keys are in the order of their times. `round` is how long the whole
/// takes if it begins again at its end: then a curve goes on smoothly from the last key to the
/// first one, if they are at both ends and have the same value.
///
/// None without keys.
pub fn at<T: Keyed>(keys: &[Key<T>], time: f32, round: Option<f32>) -> Option<T> {
    let next = keys.partition_point(|k| k.at <= time);
    let Some(from) = next.checked_sub(1).map(|i| &keys[i]) else {
        return keys.first().map(|k| k.to);
    };
    let Some(to) = keys.get(next) else {
        return Some(from.to);
    };
    let gap = to.at - from.at;
    if from.how == How::Hold || gap <= 0.0 {
        return Some(from.to);
    }
    let t = (time - from.at) / gap;
    let a = from.to.parts();
    let b = T::beside(to.to.parts(), a);
    if from.how == How::Even {
        return Some(T::of(a.lerp(b, t)));
    }
    let last = keys.len() - 1;
    let goes_round = round.is_some_and(|whole| {
        let (first, end) = (&keys[0], &keys[last]);
        let (x, y) = (first.to.parts(), end.to.parts());
        first.at <= 1e-3 && end.at >= whole - 1e-3 && x.distance(T::beside(y, x)) < 1e-3
    });
    // The key before the first one, and the one after the second.
    let before = match next - 1 {
        0 if goes_round => Some((&keys[last - 1], keys[last].at - keys[last - 1].at)),
        0 => None,
        i => Some((&keys[i - 1], from.at - keys[i - 1].at)),
    };
    let after = match next {
        i if i == last && goes_round => Some((&keys[1], keys[1].at - keys[0].at)),
        i if i == last => None,
        i => Some((&keys[i + 1], keys[i + 1].at - to.at)),
    };
    let slope = (b - a) / gap;
    let first = before.map_or(Vec4::ZERO, |(key, long)| {
        let way = (a - T::beside(key.to.parts(), a)) / long.max(1e-6);
        tangent([way, slope], [long, gap])
    });
    let second = after.map_or(Vec4::ZERO, |(key, long)| {
        let way = (T::beside(key.to.parts(), b) - b) / long.max(1e-6);
        tangent([slope, way], [gap, long])
    });
    let (t2, t3) = (t * t, t * t * t);
    let sum = a * (2.0 * t3 - 3.0 * t2 + 1.0)
        + first * ((t3 - 2.0 * t2 + t) * gap)
        + b * (3.0 * t2 - 2.0 * t3)
        + second * ((t3 - t2) * gap);
    Some(T::of(sum))
}

/// How fast a value goes at a key, by how fast it goes before and after it. At a highest or
/// lowest key it stands, and nowhere is it so fast that the curve goes further than the keys.
/// This is the weighted harmonic mean of Fritsch and Butland, 1984.
fn tangent([before, after]: [Vec4; 2], [short, long]: [f32; 2]) -> Vec4 {
    let (w1, w2) = (2.0 * long + short, long + 2.0 * short);
    let one = |i: usize| {
        let (a, b) = (before[i], after[i]);
        if a * b <= 0.0 {
            0.0
        } else {
            (w1 + w2) / (w1 / a + w2 / b)
        }
    };
    Vec4::new(one(0), one(1), one(2), one(3))
}

/// Sets the value at a time: that of the key that is there, or a new one goes on like the one
/// before it.
pub fn set<T: Keyed>(keys: &mut Vec<Key<T>>, time: f32, to: T) {
    let next = keys.partition_point(|k| k.at < time - SAME);
    match keys.get_mut(next) {
        Some(key) if (key.at - time).abs() <= SAME => key.to = to,
        _ => {
            let how = next.checked_sub(1).map_or(How::Soft, |i| keys[i].how);
            keys.insert(next, Key { at: time, to, how });
        }
    }
}

/// Keys that are not further from each other than this, in seconds, are at the same time.
pub const SAME: f32 = 0.004;

#[cfg(test)]
mod tests {
    use super::*;

    fn key(at: f32, to: f32) -> Key<f32> {
        Key {
            at,
            to,
            how: How::Soft,
        }
    }

    #[test]
    fn a_curve_goes_through_its_keys_and_not_further() {
        let keys = [key(0.0, 0.0), key(0.2, 1.0), key(1.0, 1.1), key(1.5, 0.0)];
        for k in &keys {
            assert_eq!(at(&keys, k.at, None), Some(k.to));
        }
        let all = (0..=150).map(|i| at(&keys, i as f32 / 100.0, None).unwrap());
        let all: Vec<f32> = all.collect();
        assert!(all.iter().all(|v| (0.0..=1.1).contains(v)));
        assert!(
            all.windows(2).all(|w| (w[1] - w[0]).abs() < 0.12),
            "{all:?}"
        );
        assert_eq!(at(&keys, 9.0, None), Some(0.0));
        assert_eq!(at::<f32>(&[], 0.0, None), None);
    }

    #[test]
    fn a_round_has_no_corner_at_its_end() {
        let keys = [
            key(0.0, 0.0),
            key(0.25, 1.0),
            key(0.75, -1.0),
            key(1.0, 0.0),
        ];
        let speed = |a: f32, b: f32, round| {
            (at(&keys, b, round).unwrap() - at(&keys, a, round).unwrap()) / (b - a)
        };
        let round = Some(1.0);
        let gap = speed(0.0, 0.005, round) - speed(0.995, 1.0, round);
        assert!(gap.abs() < 0.3, "{gap}");
        assert!(speed(0.0, 0.005, round) > 2.0);
        assert!(speed(0.0, 0.005, None) < 1.0, "it begins slowly");
    }

    #[test]
    fn a_key_that_is_there_is_changed() {
        let mut keys = Vec::new();
        for (time, to) in [(1.0, 1.0), (0.0, 0.0), (1.001, 3.0), (0.5, 2.0)] {
            set(&mut keys, time, to);
        }
        let all: Vec<_> = keys.iter().map(|k| (k.at, k.to)).collect();
        assert_eq!(all, [(0.0, 0.0), (0.5, 2.0), (1.0, 3.0)]);
    }
}
