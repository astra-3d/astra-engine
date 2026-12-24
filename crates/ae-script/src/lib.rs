//! Scripts: behaviour that is put on single objects of a scene, in ordinary Rust.
//!
//! # Owns
//!
//! The [`Script`] trait with its times, [`Me`], through which a script reaches its object and
//! the world, and the [`script!`] macro, which shows fields of a script in the editor.
//!
//! # Does not own
//!
//! Compiling scripts and starting them again, which is the editor's.
//!
//! # Writing one
//!
//! ```
//! use ae_app::App;
//! use ae_script::{AddScript, Me, Script, script};
//!
//! script! {
//!     /// Goes up and down.
//!     pub struct Floats {
//!         /// How far it goes.
//!         #[range(0.0..=10.0)]
//!         #[unit("m")]
//!         height: f32 = 0.5,
//!         // Without a value it is the script's own business, and the editor does not show it.
//!         start: f32,
//!     }
//! }
//!
//! impl Script for Floats {
//!     fn start(&mut self, me: &mut Me) {
//!         self.start = me.position().y;
//!     }
//!
//!     fn update(&mut self, me: &mut Me) {
//!         let mut at = me.position();
//!         at.y = self.start + me.time().sin() as f32 * self.height;
//!         me.set_position(at);
//!     }
//! }
//!
//! App::new().add_script::<Floats>();
//! ```
//!
//! # When to write a system instead
//!
//! A script is asked one object at a time, and can do anything in the world while it is. That
//! is easy to write, and costs about as much as a function call and a few look-ups. For
//! thousands of equal things there is [`Script::crowd_update`], which uses all cores. A system
//! is faster still, as it goes through memory in order.
//!
//! # Limits
//!
//! [`Script::on_destroy`] is not called when the whole program ends. Scripts run in clients
//! only, as scenes do. A kind of script without an `update` is not asked in every frame, so one
//! that gets its first by hot patching has to be started again.

mod choice;
mod controls;
mod crowd;
mod dice;
mod field;
mod me;
mod message;
mod note;
mod run;
mod sketch;
mod state;
#[cfg(test)]
mod state_tests;
mod store;
#[cfg(test)]
mod tests;
mod timer;
mod touch;

use ae_ecs::prelude::Entity;
pub use controls::{Control, Controls, Press, Stick};
pub use crowd::One;
pub use field::{Field, Fields, Hue, ModelPath, Pattern, ScenePath, Target};
pub use me::Me;
pub use message::tell;
pub use note::{Notes, note};
pub use run::{AddScript, Answers, Late, Reactions, Scripts, end};
pub use sketch::{Sketch, SketchLine, sketch};
pub use state::{State, Stateful, StatefulOne, States};
pub use store::Saves;
pub use timer::{Timer, ease};
pub use touch::{Collision, Meeting, Meetings, Signal, Signals, bearer};

/// What an object does. All times are optional.
///
/// Within one tick or frame, all scripts of one kind run, and then those of the next. Which
/// kind comes first is not promised.
#[allow(unused_variables)]
pub trait Script: Fields {
    /// Once, before the first of the others.
    fn start(&mut self, me: &mut Me<'_>) {}

    /// Every frame. For what is seen, and for keys that were just pressed.
    fn update(&mut self, me: &mut Me<'_>) {
        me.mark_unused();
    }

    /// Every frame, after everything has moved and children have followed their parents. For
    /// cameras and whatever else looks at others.
    fn late_update(&mut self, me: &mut Me<'_>) {
        me.mark_unused();
    }

    /// Every tick, which always takes the same time. For rules and movement that must not
    /// depend on how fast the computer is.
    fn fixed_update(&mut self, me: &mut Me<'_>) {
        me.mark_unused();
    }

    /// Every tick, for thousands: all scripts of this kind run at the same time, on all cores.
    /// Each can look at everything and change only itself, with [`One`] in place of [`Me`]. It
    /// comes after [`fixed_update`](Self::fixed_update).
    fn crowd_update(&mut self, me: &mut One<'_>) {
        me.mark_unused();
    }

    /// When the object, or a part of its body, begins to touch something solid. Once for each
    /// two colliders. This and the three below need a gem that notices it, such as physics.
    fn on_collision_enter(&mut self, me: &mut Me<'_>, hit: &Collision) {}

    /// When it no longer touches something solid, which may be gone already.
    fn on_collision_exit(&mut self, me: &mut Me<'_>, other: Entity) {}

    /// When something comes into it, if it is a trigger, or when it goes into one.
    fn on_trigger_enter(&mut self, me: &mut Me<'_>, other: Entity) {}

    /// When it is out again. What was in there may be gone already.
    fn on_trigger_exit(&mut self, me: &mut Me<'_>, other: Entity) {}

    /// When a button is clicked, which is this object or anywhere inside of it. So one script on
    /// a menu can answer all of its buttons: `me.other(button).name()` says which one it was.
    fn on_click(&mut self, me: &mut Me<'_>, button: Entity) {}

    /// When the player moves a slider, which is this object or anywhere inside of it.
    fn on_change(&mut self, me: &mut Me<'_>, slider: Entity, value: f32) {}

    /// Whenever the player writes something else into a field, which is this object or anywhere
    /// inside of it. The gem of the interface gives the text with `me.other(field).written()`.
    fn on_write(&mut self, me: &mut Me<'_>, field: Entity) {}

    /// When the player presses Enter in a field, which ends writing.
    fn on_enter(&mut self, me: &mut Me<'_>, field: Entity) {}

    /// When the object or this script on it goes, and when the game stops in the editor.
    fn on_destroy(&mut self, me: &mut Me<'_>) {}
}

/// Declares a script and what can be set in the editor.
///
/// Fields with a value are shown there, with their comment as the help. The value is the
/// default. `#[range(..)]` and `#[unit("..")]` may stand between the comment and the name, in
/// this order. Fields without a value belong to the script alone and begin empty. See
/// [`Field`] for the types that can be shown.
///
/// The name of the type is what scenes remember, so renaming it takes it off its objects.
#[macro_export]
macro_rules! script {
    (
        $(#[doc = $about:literal])*
        $vis:vis struct $name:ident {
            $(
                $(#[doc = $doc:literal])*
                $(#[range($range:expr)])?
                $(#[unit($unit:literal)])?
                $field_vis:vis $field:ident : $type:ty $(= $value:expr)?
            ),* $(,)?
        }
    ) => {
        $(#[doc = $about])*
        $vis struct $name {
            $( $(#[doc = $doc])* $field_vis $field: $type, )*
        }

        impl ::core::default::Default for $name {
            fn default() -> Self {
                Self { $( $field: $crate::__field!(@default $type $(, $value)?), )* }
            }
        }

        impl $crate::Fields for $name {
            const NAME: &'static str = ::core::stringify!($name);
            const ABOUT: &'static [&'static str] = &[$($about),*];
            const SOURCE: &'static str = ::core::file!();

            #[allow(unused_variables)]
            fn list(list: &mut $crate::__List) {
                $( $crate::__field!(
                    @list list, $field, $type, [$($doc),*], [$($range)?], [$($unit)?]
                    $(, $value)?
                ); )*
            }

            #[allow(unused_variables)]
            fn read(&mut self, from: &$crate::__Settings<'_>) {
                $( $crate::__field!(@read self, from, $field, $type $(, $value)?); )*
            }
        }
    };
}

/// Declares several settings that belong together, for fields of scripts and lists of them.
///
/// ```
/// use ae_script::{Script, group, script};
///
/// group! {
///     /// Something that can be found.
///     pub struct Loot {
///         /// What it is called.
///         name: String = "Coin".into(),
///         /// How often it is found.
///         #[range(0.0..=1.0)]
///         chance: f32 = 0.5,
///     }
/// }
///
/// script! {
///     /// Has something inside.
///     pub struct Chest {
///         /// What can be in it.
///         loot: Vec<Loot> = vec![],
///     }
/// }
///
/// impl Script for Chest {}
/// ```
///
/// Every field needs a value, as in [`script!`].
#[macro_export]
macro_rules! group {
    (
        $(#[doc = $about:literal])*
        $vis:vis struct $name:ident {
            $(
                $(#[doc = $doc:literal])*
                $(#[range($range:expr)])?
                $(#[unit($unit:literal)])?
                $field_vis:vis $field:ident : $type:ty = $value:expr
            ),* $(,)?
        }
    ) => {
        $(#[doc = $about])*
        #[derive(Clone, Debug)]
        $vis struct $name {
            $( $(#[doc = $doc])* $field_vis $field: $type, )*
        }

        impl ::core::default::Default for $name {
            fn default() -> Self {
                Self { $( $field: $value, )* }
            }
        }

        impl $crate::Field for $name {
            type End = ();

            fn holds(
                self,
                _: ::core::option::Option<::core::ops::RangeInclusive<()>>,
                _: &'static str,
            ) -> $crate::__Holds {
                let mut list = <$crate::__List as ::core::default::Default>::default();
                $( $crate::__field!(
                    @list list, $field, $type, [$($doc),*], [$($range)?], [$($unit)?], self.$field
                ); )*
                $crate::__group(list)
            }

            fn fits(holds: &$crate::__Holds) -> bool {
                ::core::matches!(holds, $crate::__Holds::Group(_))
            }

            fn read(from: &$crate::__Settings<'_>, key: &str) -> Self {
                let from = from.group(key);
                Self {
                    $( $field: <$type as $crate::Field>::read(
                        &from,
                        ::core::stringify!($field),
                    ), )*
                }
            }
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __field {
    (@default $type:ty) => { <$type as ::core::default::Default>::default() };
    (@default $type:ty, $value:expr) => { $value };
    (@list $list:ident, $field:ident, $type:ty, [$($doc:literal),*], [], [$($unit:literal)?]) => {};
    (@list $list:ident, $field:ident, $type:ty, [$($doc:literal),*], [$range:expr],
        [$($unit:literal)?]) => {
        ::core::compile_error!("only a field with a value can have a range");
    };
    (@list $list:ident, $field:ident, $type:ty, [$($doc:literal),*], [$($range:expr)?],
        [$($unit:literal)?], $value:expr) => {{
        #[allow(unused_mut, unused_assignments)]
        let mut range = ::core::option::Option::None;
        $( range = ::core::option::Option::Some($range); )?
        $list.add::<$type>(
            ::core::stringify!($field),
            &[$($doc),*],
            $value,
            range,
            ::core::concat!($($unit)?),
        );
    }};
    (@read $self:ident, $from:ident, $field:ident, $type:ty) => {};
    (@read $self:ident, $from:ident, $field:ident, $type:ty, $value:expr) => {
        $self.$field = <$type as $crate::Field>::read($from, ::core::stringify!($field));
    };
}

#[doc(hidden)]
pub use ae_scene::{Holds as __Holds, Settings as __Settings};
#[doc(hidden)]
pub use choice::{chosen as __chosen, holds as __holds, is_choice as __is_choice};
#[doc(hidden)]
pub use field::List as __List;
#[doc(hidden)]
pub use field::group as __group;
