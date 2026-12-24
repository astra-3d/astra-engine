//! Fields of scripts as the editor shows them.

use std::ops::RangeInclusive;
use std::sync::OnceLock;

use ae_scene::{Holds, ObjectId, Property, Settings, Value};
use ae_world::glam::Vec3;
use serde::{Deserialize, Serialize};

/// What [`script!`](crate::script) knows about a script. It writes this by itself.
pub trait Fields: Default + Send + Sync + 'static {
    /// The name of the type, which scenes remember.
    const NAME: &'static str;
    /// The lines of its comment.
    const ABOUT: &'static [&'static str];
    /// The file in which it is written.
    const SOURCE: &'static str;

    /// Lists the fields that are shown.
    #[doc(hidden)]
    fn list(list: &mut List);

    /// Takes over what is set in the editor. Other fields stay as they are.
    #[doc(hidden)]
    fn read(&mut self, from: &Settings<'_>);

    /// Adds the same fields as settings.
    #[doc(hidden)]
    fn write(&self, to: &mut Vec<(&'static str, Value)>);

    /// Adds what is in saved games besides the settings.
    #[doc(hidden)]
    fn keep(&self, to: &mut ae_scene::More);

    /// Takes that over again. What is missing or cannot be read stays as it is.
    #[doc(hidden)]
    fn bring_back(&mut self, from: &ae_scene::More);
}

/// A type that a field in the editor can have: [`f32`], [`i32`], [`u32`], [`bool`],
/// [`String`], [`Vec2`](ae_world::glam::Vec2), [`Vec3`], [`Hue`], [`Curve`](crate::Curve),
/// [`Gradient`](crate::Gradient), ranges as in `1.0..=3.0`, [`Target`], [`Pattern`], [`ScenePath`], [`ModelPath`], those
/// that [`choices!`](crate::choices) and [`group!`](crate::group) declare, and a `Vec` of any of
/// them.
pub trait Field: Sized {
    /// What a range has at its ends. Nothing for types without a range.
    type End;

    #[doc(hidden)]
    fn holds(self, range: Option<RangeInclusive<Self::End>>, unit: &'static str) -> Holds;

    /// Whether a setting of an engine part can be read as this type.
    #[doc(hidden)]
    fn fits(holds: &Holds) -> bool;

    #[doc(hidden)]
    fn read(from: &Settings<'_>, key: &str) -> Self;

    /// The setting that is read as this.
    #[doc(hidden)]
    fn value(&self) -> Value;
}

/// Without a range, numbers go as far as they stay exact enough to be set by hand.
const FAR: i32 = 16_000_000;

impl Field for f32 {
    type End = f32;

    fn holds(self, range: Option<RangeInclusive<f32>>, unit: &'static str) -> Holds {
        let far = FAR as f32;
        let (least, most) = range.unwrap_or(-far..=far).into_inner();
        // The other way around it would be no range, and clamping would panic.
        let range = (least.min(most), least.max(most));
        Holds::Number {
            default: self.clamp(range.0, range.1),
            range,
            unit,
        }
    }

    fn fits(holds: &Holds) -> bool {
        matches!(holds, Holds::Number { .. })
    }

    fn read(from: &Settings<'_>, key: &str) -> Self {
        from.number(key)
    }

    fn value(&self) -> Value {
        Value::Number(*self)
    }
}

fn whole(default: i32, (a, b): (i32, i32)) -> Holds {
    let range = (a.min(b).max(-FAR), a.max(b).min(FAR));
    let range = (range.0.min(range.1), range.1);
    Holds::Whole {
        default: default.clamp(range.0, range.1),
        range,
    }
}

impl Field for i32 {
    type End = i32;

    fn holds(self, range: Option<RangeInclusive<i32>>, _: &'static str) -> Holds {
        whole(self, range.unwrap_or(-FAR..=FAR).into_inner())
    }

    fn fits(holds: &Holds) -> bool {
        matches!(holds, Holds::Whole { .. })
    }

    fn read(from: &Settings<'_>, key: &str) -> Self {
        from.whole(key)
    }

    fn value(&self) -> Value {
        Value::Number(*self as f32)
    }
}

impl Field for u32 {
    type End = u32;

    fn holds(self, range: Option<RangeInclusive<u32>>, _: &'static str) -> Holds {
        let small = |v: u32| i32::try_from(v).unwrap_or(FAR);
        let (a, b) = range.unwrap_or(0..=FAR as u32).into_inner();
        whole(small(self), (small(a), small(b)))
    }

    fn fits(holds: &Holds) -> bool {
        matches!(holds, Holds::Whole { .. })
    }

    fn read(from: &Settings<'_>, key: &str) -> Self {
        from.whole(key).max(0) as u32
    }

    fn value(&self) -> Value {
        Value::Number(*self as f32)
    }
}

impl Field for bool {
    type End = ();

    fn holds(self, _: Option<RangeInclusive<()>>, _: &'static str) -> Holds {
        Holds::Switch(self)
    }

    fn fits(holds: &Holds) -> bool {
        matches!(holds, Holds::Switch(_))
    }

    fn read(from: &Settings<'_>, key: &str) -> Self {
        from.switch(key)
    }

    fn value(&self) -> Value {
        Value::Switch(*self)
    }
}

impl Field for String {
    type End = ();

    fn holds(self, _: Option<RangeInclusive<()>>, _: &'static str) -> Holds {
        // Once for every kind of script, not for every script.
        Holds::Text(self.leak())
    }

    fn fits(holds: &Holds) -> bool {
        matches!(holds, Holds::Text(_) | Holds::Choice(_) | Holds::File(_))
    }

    fn read(from: &Settings<'_>, key: &str) -> Self {
        from.text(key).into()
    }

    fn value(&self) -> Value {
        Value::Text(self.clone())
    }
}

impl Field for Vec3 {
    type End = ();

    fn holds(self, _: Option<RangeInclusive<()>>, _: &'static str) -> Holds {
        Holds::Vector(self.to_array())
    }

    fn fits(holds: &Holds) -> bool {
        matches!(holds, Holds::Vector(_))
    }

    fn read(from: &Settings<'_>, key: &str) -> Self {
        from.vector(key).into()
    }

    fn value(&self) -> Value {
        Value::Vector(self.to_array())
    }
}

/// A colour that is chosen in the editor: red, green and blue from 0 to 1, as people write
/// them. [`linear`](Self::linear) is what lights and materials take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Hue(pub [f32; 3]);

impl Hue {
    /// A colour as in `Hue::hex(0xFF8800)`.
    pub const fn hex(rgb: u32) -> Self {
        Self([
            ((rgb >> 16) & 0xFF) as f32 / 255.0,
            ((rgb >> 8) & 0xFF) as f32 / 255.0,
            (rgb & 0xFF) as f32 / 255.0,
        ])
    }

    /// The colour in linear light.
    pub fn linear(self) -> [f32; 3] {
        ae_scene::linear(self.0)
    }
}

impl Field for Hue {
    type End = ();

    fn holds(self, _: Option<RangeInclusive<()>>, _: &'static str) -> Holds {
        Holds::Color(self.0)
    }

    fn fits(holds: &Holds) -> bool {
        matches!(holds, Holds::Color(_))
    }

    fn read(from: &Settings<'_>, key: &str) -> Self {
        Self(from.color(key))
    }

    fn value(&self) -> Value {
        (*self).into()
    }
}

impl From<Hue> for Value {
    fn from(hue: Hue) -> Self {
        Self::Vector(hue.0)
    }
}

/// A scene of the project, which is chosen in the editor, for
/// [`Me::open_scene`](crate::Me::open_scene). It is empty until then.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenePath(pub String);

impl ScenePath {
    /// None, until one is chosen.
    pub const NONE: Self = Self(String::new());
}

impl Field for ScenePath {
    type End = ();

    fn holds(self, _: Option<RangeInclusive<()>>, _: &'static str) -> Holds {
        Holds::File(&["ascene"])
    }

    fn fits(holds: &Holds) -> bool {
        matches!(holds, Holds::File(_))
    }

    fn read(from: &Settings<'_>, key: &str) -> Self {
        Self(from.text(key).into())
    }

    fn value(&self) -> Value {
        Value::Text(self.0.clone())
    }
}

/// An object with a file of its own, which is chosen in the editor, for
/// [`Me::spawn_pattern`](crate::Me::spawn_pattern). It is empty until then.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pattern(pub String);

impl Pattern {
    /// None, until one is chosen.
    pub const NONE: Self = Self(String::new());
}

impl Field for Pattern {
    type End = ();

    fn holds(self, _: Option<RangeInclusive<()>>, _: &'static str) -> Holds {
        Holds::File(&[ae_scene::Patterns::EXTENSION])
    }

    fn fits(holds: &Holds) -> bool {
        matches!(holds, Holds::File(_))
    }

    fn read(from: &Settings<'_>, key: &str) -> Self {
        Self(from.text(key).into())
    }

    fn value(&self) -> Value {
        Value::Text(self.0.clone())
    }
}

/// A model of the project, which is chosen in the editor. It is empty until then.
///
/// `me.set("shape", "model", self.model.clone())` shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelPath(pub String);

impl ModelPath {
    /// None, until one is chosen.
    pub const NONE: Self = Self(String::new());
}

impl From<ModelPath> for Value {
    fn from(path: ModelPath) -> Self {
        Self::Text(path.0)
    }
}

impl Field for ModelPath {
    type End = ();

    fn holds(self, _: Option<RangeInclusive<()>>, _: &'static str) -> Holds {
        Holds::File(&["glb", "gltf"])
    }

    fn fits(holds: &Holds) -> bool {
        matches!(holds, Holds::File(_))
    }

    fn read(from: &Settings<'_>, key: &str) -> Self {
        Self(from.text(key).into())
    }

    fn value(&self) -> Value {
        Value::Text(self.0.clone())
    }
}

/// Any number of the same. A range and a unit are those of each of them.
impl<T: Field + Default> Field for Vec<T> {
    type End = T::End;

    fn holds(self, range: Option<RangeInclusive<T::End>>, unit: &'static str) -> Holds {
        let default = self.into_iter();
        let default: Vec<Value> = default.map(|v| v.holds(None, "").default_value()).collect();
        let item = T::default().holds(range, unit);
        Holds::List {
            // Once for every kind of script, not for every script.
            of: vec![Property::new(Settings::ITEM, "", "", item)].leak(),
            default: default.leak(),
        }
    }

    fn fits(holds: &Holds) -> bool {
        matches!(holds, Holds::List { of: [item], .. } if T::fits(&item.holds))
    }

    fn read(from: &Settings<'_>, key: &str) -> Self {
        let items = from.list(key);
        items.map(|item| T::read(&item, Settings::ITEM)).collect()
    }

    fn value(&self) -> Value {
        Value::List {
            list: self.iter().map(T::value).collect(),
        }
    }
}

#[doc(hidden)]
pub fn group(list: List) -> Holds {
    Holds::Group(list.0.leak())
}

/// A group out of a saved game. What it can hold is found out once.
#[doc(hidden)]
pub fn regrouped<'de, F: Field + Default, T: serde::Deserializer<'de>>(
    from: T,
    holds: &'static OnceLock<[Property; 1]>,
) -> Result<F, T::Error> {
    let value = Value::deserialize(from)?;
    let holds = holds.get_or_init(|| {
        let holds = F::default().holds(None, "");
        [Property::new(Settings::ITEM, "", "", holds)]
    });
    Ok(F::read(&Settings::of(holds, &value), Settings::ITEM))
}

#[doc(hidden)]
pub fn grouped<const N: usize>(all: [(&str, Value); N]) -> Value {
    let all = all.into_iter().map(|(key, value)| (key.into(), value));
    Value::Group {
        group: all.collect(),
    }
}

/// Another object of the scene, which is chosen in the editor. Unlike a name, it stays right
/// when that object is renamed. [`Me::target`](crate::Me::target) gives its entity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target(pub(crate) Option<ObjectId>);

impl Target {
    /// Nothing, until something is chosen.
    pub const NONE: Self = Self(None);
}

impl Field for Target {
    type End = ();

    fn holds(self, _: Option<RangeInclusive<()>>, _: &'static str) -> Holds {
        Holds::Object
    }

    fn fits(holds: &Holds) -> bool {
        matches!(holds, Holds::Object)
    }

    fn read(from: &Settings<'_>, key: &str) -> Self {
        Self(from.object(key))
    }

    fn value(&self) -> Value {
        match self.0 {
            Some(object) => Value::Object { object },
            None => Holds::Object.default_value(),
        }
    }
}

/// Collects the fields of a script.
#[doc(hidden)]
#[derive(Default)]
pub struct List(pub(crate) Vec<Property>);

impl List {
    pub fn add<F: Field>(
        &mut self,
        key: &'static str,
        about: &[&str],
        default: F,
        range: Option<RangeInclusive<F::End>>,
        unit: &'static str,
    ) {
        let label: &'static str = words(key, false).leak();
        let about = match sentence(about) {
            text if text.is_empty() => label,
            text => text.leak(),
        };
        let holds = default.holds(range, unit);
        self.0.push(Property::new(key, label, about, holds));
    }
}

/// The lines of a comment as one text.
pub(crate) fn sentence(lines: &[&str]) -> String {
    let lines: Vec<&str> = lines.iter().map(|l| l.trim()).collect();
    // What follows an empty line is for those who read the code.
    let first = lines.split(|l| l.is_empty()).next().unwrap_or_default();
    first.join(" ")
}

/// `turn_speed` as `Turn speed`, or `TurnSpeed` as `Turn Speed`.
pub(crate) fn words(name: &str, is_type: bool) -> String {
    let mut words = String::new();
    let mut before = '_';
    for c in name.chars() {
        let is_new = is_type && c.is_uppercase() && before.is_lowercase();
        if (c == '_' || is_new) && !words.is_empty() && !words.ends_with(' ') {
            words.push(' ');
        }
        if words.is_empty() {
            words.extend(c.to_uppercase().filter(|c| *c != '_'));
        } else if c != '_' {
            words.push(c);
        }
        before = c;
    }
    words.trim_end().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_written_for_people() {
        let names = [("turn_speed", "Turn speed"), ("_x", "X"), ("hp2", "Hp2")];
        for (name, expected) in names {
            assert_eq!(words(name, false), expected);
        }
        assert_eq!(words("DoorOpener", true), "Door Opener");
        assert_eq!(words("UIPanel", true), "UIPanel");
        assert_eq!(
            sentence(&[" Opens", " a door.", "", " More."]),
            "Opens a door."
        );
    }

    #[test]
    fn a_range_that_makes_no_sense_does_no_harm() {
        #[allow(clippy::reversed_empty_ranges)]
        let holds = 5.0_f32.holds(Some(3.0..=1.0), "");
        let expected = Holds::Number {
            default: 3.0,
            range: (1.0, 3.0),
            unit: "",
        };
        assert_eq!(holds, expected);
        let all = Holds::Whole {
            default: FAR,
            range: (0, FAR),
        };
        assert_eq!(u32::MAX.holds(None, ""), all);
    }
}
