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
//! A kind of script without an `update` is not asked in every frame, and
//! one without another function not again for that either. So one that gets its first by hot
//! patching has to be started again.

mod choice;
mod controls;
mod crowd;
mod curve;
mod data;
mod dice;
mod edit;
mod event;
mod failing;
mod field;
mod find;
#[cfg(test)]
mod find_tests;
mod games;
#[cfg(test)]
mod games_tests;
mod me;
mod message;
mod motion;
mod note;
mod run;
mod scenes;
#[cfg(test)]
mod scenes_tests;
mod sketch;
mod state;
#[cfg(test)]
mod state_tests;
mod steps;
#[cfg(test)]
mod steps_tests;
mod store;
#[cfg(test)]
mod tests;
mod timer;
mod touch;

use ae_ecs::prelude::Entity;
pub use controls::{Control, Controls, Press, Stick};
pub use crowd::{Crowd, One};
pub use curve::{Curve, CurvePoint, Gradient, GradientPoint};
pub use dice::{Dice, noise};
pub use edit::Edited;
pub use event::Pointed;
pub use failing::Failing;
pub use field::{Field, Fields, Hue, ModelPath, Pattern, ScenePath, Target};
pub use games::{GameSaved, SavedGame};
pub use me::{Me, pointer_ray};
pub use message::tell;
pub use motion::{Ease, Spring, Springy, pulse, turn_between};
pub use note::{Notes, note};
pub use run::{AddScript, Answers, Late, Reactions, Scripts, Waits, end, sketch_still};
pub use scenes::SceneOpened;
pub use sketch::{Sketch, SketchLine, sketch};
pub use state::{State, Stateful, StatefulOne, States};
pub use steps::Steps;
pub use store::Saves;
pub use timer::{Timer, ease};
pub use touch::{Bumps, Collision, Meeting, Meetings, Signal, Signals, Touching, bearer};

/// What an object does. All times are optional.
///
/// Within one tick or frame, all scripts of one kind run, and then those of the next. Which
/// kind comes first is not promised.
#[allow(unused_variables)]
pub trait Script: Fields {
    /// Once, before the [`start`](Self::start) of all scripts that came at the same time. For what
    /// others look for in their `start`.
    fn awake(&mut self, me: &mut Me<'_>) {}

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

    /// Every tick while it goes on touching something solid, after the one in which that began.
    fn on_collision_stay(&mut self, me: &mut Me<'_>, other: Entity) {
        me.mark_unused();
    }

    /// When it no longer touches something solid, which may be gone already.
    fn on_collision_exit(&mut self, me: &mut Me<'_>, other: Entity) {}

    /// When something comes into it, if it is a trigger, or when it goes into one.
    fn on_trigger_enter(&mut self, me: &mut Me<'_>, other: Entity) {}

    /// Every tick while something stays in it, if it is a trigger, or while it is in one.
    fn on_trigger_stay(&mut self, me: &mut Me<'_>, other: Entity) {
        me.mark_unused();
    }

    /// When it is out again. What was in there may be gone already.
    fn on_trigger_exit(&mut self, me: &mut Me<'_>, other: Entity) {}

    /// Every tick in which it walks against something that it cannot go through, if it is a
    /// character. The ground does not count.
    fn on_bump(&mut self, me: &mut Me<'_>, hit: &Collision) {
        me.mark_unused();
    }

    /// Every frame, if somebody looks at what scripts draw: over the running game, and in the
    /// editor also over the scene while nothing runs. There, `start` was not called yet, and only
    /// settings have their values. For [`Me::draw_line`] and [`Me::draw_ball`].
    ///
    /// It can look at everything and change nothing, as it must not change a scene that somebody
    /// edits. A finished game never calls it.
    fn on_sketch(&self, me: &Me<'_>) {
        me.mark_unused();
    }

    /// When its updates go on after they [rested](Me::set_running). Not at its start.
    fn on_enable(&mut self, me: &mut Me<'_>) {}

    /// When its updates begin to [rest](Me::set_running). Not at its end.
    fn on_disable(&mut self, me: &mut Me<'_>) {}

    /// When what held it to something else was pulled too hard and broke.
    fn on_joint_break(&mut self, me: &mut Me<'_>) {}

    /// When the pointer of the mouse comes over it, or over something inside of it. This and the
    /// nine below need a gem that knows where things are, such as physics, and a collider. The
    /// interface of a game is in front of everything.
    fn on_mouse_enter(&mut self, me: &mut Me<'_>) {
        me.mark_unused();
    }

    /// Every frame while the pointer is over it.
    fn on_mouse_over(&mut self, me: &mut Me<'_>) {
        me.mark_unused();
    }

    /// When the pointer is no longer over it.
    fn on_mouse_exit(&mut self, me: &mut Me<'_>) {
        me.mark_unused();
    }

    /// When the left button is pressed over it.
    fn on_mouse_down(&mut self, me: &mut Me<'_>) {
        me.mark_unused();
    }

    /// Every frame while the button that was pressed over it is held, wherever the pointer is.
    fn on_mouse_drag(&mut self, me: &mut Me<'_>) {
        me.mark_unused();
    }

    /// When the button that was pressed over it is let go, wherever the pointer is.
    fn on_mouse_up(&mut self, me: &mut Me<'_>) {
        me.mark_unused();
    }

    /// When the button is let go over it, after it was pressed over it.
    fn on_mouse_click(&mut self, me: &mut Me<'_>) {
        me.mark_unused();
    }

    /// When the right button is pressed and let go over it.
    fn on_mouse_right_click(&mut self, me: &mut Me<'_>) {
        me.mark_unused();
    }

    /// When the middle button, or the wheel, is pressed and let go over it.
    fn on_mouse_middle_click(&mut self, me: &mut Me<'_>) {
        me.mark_unused();
    }

    /// When the wheel turns, or a touchpad scrolls, while the pointer is over it. `lines` is how
    /// far, and more than 0 away from the player.
    fn on_mouse_scroll(&mut self, me: &mut Me<'_>, lines: f32) {
        me.mark_unused();
    }

    /// When its own shape comes into the picture or leaves it. Something behind a wall counts as
    /// in the picture. Never on a server.
    fn on_visible(&mut self, me: &mut Me<'_>, is_visible: bool) {
        me.mark_unused();
    }

    /// When something comes into it or leaves it, directly and not deeper.
    fn on_children_changed(&mut self, me: &mut Me<'_>) {
        me.mark_unused();
    }

    /// When it was put into something else, or taken out.
    fn on_parent_changed(&mut self, me: &mut Me<'_>) {
        me.mark_unused();
    }

    /// When somebody changes its settings in the editor, or puts it on an object there. No game
    /// has to run, and [`Me`] is not there. It can correct its own settings and set the other
    /// parts of the same object. That is kept in the scene and undone together with the change.
    ///
    /// ```
    /// use ae_script::{Edited, Script, script};
    ///
    /// script! {
    ///     /// Waits for a while that is never the same.
    ///     pub struct Waits {
    ///         least: f32 = 1.0,
    ///         most: f32 = 2.0,
    ///     }
    /// }
    ///
    /// impl Script for Waits {
    ///     fn on_edit(&mut self, _: &mut Edited<'_>) {
    ///         self.most = self.most.max(self.least);
    ///     }
    /// }
    /// ```
    ///
    /// Only settings are kept, and no other fields. A game never calls it.
    fn on_edit(&mut self, object: &mut Edited<'_>) {}

    /// When somebody changes its settings while it runs, in the editor or with
    /// [`Me::set`]. For what it has made of them.
    fn on_settings_changed(&mut self, me: &mut Me<'_>) {}

    /// When the player goes to another window or comes back.
    fn on_focus(&mut self, me: &mut Me<'_>, has_focus: bool) {
        me.mark_unused();
    }

    /// When the whole game is held from outside, as with the pause of the editor, or goes on.
    /// [`Me::set_game_speed`] does not count.
    fn on_pause(&mut self, me: &mut Me<'_>, is_paused: bool) {
        me.mark_unused();
    }

    /// When the game ends, before [`on_destroy`](Self::on_destroy) of any script.
    fn on_quit(&mut self, me: &mut Me<'_>) {
        me.mark_unused();
    }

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

    /// When the object or this script on it goes, and when the game ends.
    fn on_destroy(&mut self, me: &mut Me<'_>) {}
}

/// Declares a script and what can be set in the editor.
///
/// Fields with a value are shown there, with their comment as the help. The value is the
/// default. `#[range(..)]` and `#[unit("..")]` may stand between the comment and the name, in
/// this order. Fields without a value belong to the script alone and begin empty. With `#[saved]`
/// they are in [saved games](Me::save_game), where those with a value always are. See [`Field`]
/// for the types that can be shown.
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
                $(#[saved $($no:ident)?])?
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

            #[allow(unused_variables)]
            fn write(&self, all: &mut ::std::vec::Vec<(&'static str, $crate::__Value)>) {
                $( $crate::__field!(@write self, all, $field, $type $(, $value)?); )*
            }

            #[allow(unused_variables)]
            fn keep(&self, all: &mut $crate::__More) {
                $( $( $($no)? $crate::__keep(::core::stringify!($field), &self.$field, all); )? )*
            }

            #[allow(unused_variables)]
            fn bring_back(&mut self, all: &$crate::__More) {
                $( $( $($no)? $crate::__bring_back(
                    ::core::stringify!($field),
                    &mut self.$field,
                    all,
                ); )? )*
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

        impl $crate::__serde::Serialize for $name {
            fn serialize<T: $crate::__serde::Serializer>(
                &self,
                to: T,
            ) -> ::core::result::Result<T::Ok, T::Error> {
                $crate::__serde::Serialize::serialize(&$crate::Field::value(self), to)
            }
        }

        impl<'de> $crate::__serde::Deserialize<'de> for $name {
            fn deserialize<T: $crate::__serde::Deserializer<'de>>(
                from: T,
            ) -> ::core::result::Result<Self, T::Error> {
                static HOLDS: ::std::sync::OnceLock<[$crate::__Property; 1]> =
                    ::std::sync::OnceLock::new();
                $crate::__regrouped(from, &HOLDS)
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

            fn value(&self) -> $crate::__Value {
                $crate::__grouped([$( (
                    ::core::stringify!($field),
                    <$type as $crate::Field>::value(&self.$field),
                ), )*])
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
    (@write $self:ident, $all:ident, $field:ident, $type:ty) => {};
    (@write $self:ident, $all:ident, $field:ident, $type:ty, $value:expr) => {
        $all.push((
            ::core::stringify!($field),
            <$type as $crate::Field>::value(&$self.$field),
        ));
    };
}

#[doc(hidden)]
pub use ae_scene::More as __More;
#[doc(hidden)]
pub use ae_scene::{
    Holds as __Holds, Property as __Property, Settings as __Settings, Value as __Value,
};
#[doc(hidden)]
pub use choice::{
    choice as __choice, chosen as __chosen, holds as __holds, is_choice as __is_choice,
    named as __named,
};
#[doc(hidden)]
pub use field::List as __List;
#[doc(hidden)]
pub use field::{group as __group, grouped as __grouped, regrouped as __regrouped};
#[doc(hidden)]
pub use games::{bring_back as __bring_back, keep as __keep};
#[doc(hidden)]
pub use serde as __serde;
