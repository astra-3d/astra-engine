//! Fields with a few things to choose from.

use ae_scene::{Holds, Settings, Value};
use serde::Deserialize;

use crate::field::words;

/// Declares a type with a few values, one of which is chosen in the editor. It is an ordinary
/// `enum`, and without anything else its first value is the default.
///
/// ```
/// use ae_script::{Script, choices, script};
///
/// choices! {
///     /// What a guard does.
///     pub enum Mood {
///         Asleep,
///         /// Goes from place to place.
///         OnPatrol,
///     }
/// }
///
/// script! {
///     /// Stands in the way.
///     pub struct Guard {
///         /// What it does first.
///         mood: Mood = Mood::OnPatrol,
///     }
/// }
///
/// impl Script for Guard {}
/// ```
///
/// Scenes remember the names of the values, so renaming one sets it back to the default.
#[macro_export]
macro_rules! choices {
    (
        $(#[doc = $about:literal])*
        $vis:vis enum $name:ident {
            $(#[doc = $first_doc:literal])* $first:ident
            $(, $(#[doc = $doc:literal])* $more:ident)* $(,)?
        }
    ) => {
        $(#[doc = $about])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
        #[allow(missing_docs)]
        $vis enum $name {
            $(#[doc = $first_doc])*
            #[default]
            $first,
            $( $(#[doc = $doc])* $more, )*
        }

        impl $name {
            /// All of them, in their order.
            #[allow(dead_code)]
            $vis const ALL: &'static [Self] = &[Self::$first $(, Self::$more)*];
            const NAMES: &'static [&'static str] = &[
                ::core::stringify!($first) $(, ::core::stringify!($more))*
            ];
        }

        impl $crate::__serde::Serialize for $name {
            fn serialize<T: $crate::__serde::Serializer>(
                &self,
                to: T,
            ) -> ::core::result::Result<T::Ok, T::Error> {
                to.serialize_str(Self::NAMES[*self as usize])
            }
        }

        impl<'de> $crate::__serde::Deserialize<'de> for $name {
            fn deserialize<T: $crate::__serde::Deserializer<'de>>(
                from: T,
            ) -> ::core::result::Result<Self, T::Error> {
                let at = $crate::__named(from, Self::NAMES)?;
                ::core::result::Result::Ok(Self::ALL[at])
            }
        }

        impl $crate::Field for $name {
            type End = ();

            fn holds(
                self,
                _: ::core::option::Option<::core::ops::RangeInclusive<()>>,
                _: &'static str,
            ) -> $crate::__Holds {
                $crate::__holds(Self::NAMES, self as usize)
            }

            fn fits(holds: &$crate::__Holds) -> bool {
                $crate::__is_choice(holds)
            }

            fn read(from: &$crate::__Settings<'_>, key: &str) -> Self {
                Self::ALL[$crate::__chosen(Self::NAMES, from, key)]
            }

            fn value(&self) -> $crate::__Value {
                $crate::__choice(Self::NAMES[*self as usize])
            }
        }
    };
}

/// Which of several names is saved.
#[doc(hidden)]
pub fn named<'de, T: serde::Deserializer<'de>>(from: T, names: &[&str]) -> Result<usize, T::Error> {
    let name = String::deserialize(from)?;
    let at = names.iter().position(|n| **n == name);
    at.ok_or_else(|| serde::de::Error::custom(format_args!("there is no {name} any more")))
}

/// The default is the first of what a setting can be.
#[doc(hidden)]
pub fn holds(names: &[&str], default: usize) -> Holds {
    let mut all: Vec<&'static str> = Vec::with_capacity(names.len());
    let first = names.get(default);
    let others = names.iter().enumerate().filter(|(i, _)| *i != default);
    for name in first.into_iter().chain(others.map(|(_, n)| n)) {
        // Once for every kind of script, not for every script.
        all.push(words(name, true).leak());
    }
    Holds::Choice(all.leak())
}

#[doc(hidden)]
pub fn choice(name: &str) -> Value {
    Value::Text(words(name, true))
}

#[doc(hidden)]
pub fn is_choice(holds: &Holds) -> bool {
    matches!(holds, Holds::Choice(_))
}

#[doc(hidden)]
pub fn chosen(names: &[&str], from: &Settings<'_>, key: &str) -> usize {
    let chosen = from.choice(key);
    let same = |name: &&str| words(name, true) == chosen;
    names.iter().position(same).unwrap_or_default()
}
