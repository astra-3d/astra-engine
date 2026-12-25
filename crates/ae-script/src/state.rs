//! State machines: what an object does now, and what it does next.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{Me, One};

/// How deep states can be inside of each other.
const DEEPEST: usize = 6;

/// The states of a machine. [`states!`](crate::states) writes this.
pub trait State: Copy + PartialEq + Send + Sync + 'static {
    /// All of them. It begins in the first.
    const ALL: &'static [Self];

    /// The name as in the code.
    fn name(self) -> &'static str;

    /// The state that it is a part of.
    fn outer(self) -> Option<Self>;
}

/// Declares states. Those in braces belong to the one before them, and the first of them is
/// where it begins.
///
/// ```
/// use ae_script::{State, states};
///
/// states! {
///     /// What a guard does.
///     pub enum Mood {
///         /// Walks from place to place.
///         Patrol,
///         /// Has seen somebody.
///         Fight {
///             Chase,
///             Strike,
///         },
///         Flee,
///     }
/// }
///
/// assert_eq!(Mood::Strike.outer(), Some(Mood::Fight));
/// assert_eq!(Mood::Patrol.outer(), None);
/// ```
#[macro_export]
macro_rules! states {
    ($(#[$meta:meta])* $vis:vis enum $name:ident { $($body:tt)* }) => {
        $crate::__states!(@go { [$(#[$meta])*] $vis $name } [] () [] $($body)*);
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __states {
    // One with others inside.
    (@go $head:tt [$($done:tt)*] $outer:tt [$($later:tt)*]
        $(#[$meta:meta])* $state:ident { $($inner:tt)* } $(, $($rest:tt)*)?) => {
        $crate::__states!(@go $head [$($done)* { [$(#[$meta])*] $state $outer }] ($state)
            [{ $outer $($($rest)*)? } $($later)*] $($inner)*);
    };
    // One alone.
    (@go $head:tt [$($done:tt)*] $outer:tt $later:tt
        $(#[$meta:meta])* $state:ident $(, $($rest:tt)*)?) => {
        $crate::__states!(@go $head [$($done)* { [$(#[$meta])*] $state $outer }] $outer $later
            $($($rest)*)?);
    };
    // The end of those inside: on with what comes after them.
    (@go $head:tt $done:tt $ended:tt [{ $outer:tt $($rest:tt)* } $($later:tt)*]) => {
        $crate::__states!(@go $head $done $outer [$($later)*] $($rest)*);
    };
    (@go { [$(#[$meta:meta])*] $vis:vis $name:ident }
        [$({ [$(#[$about:meta])*] $state:ident ($($outer:ident)?) })+] $ended:tt []) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        $vis enum $name { $( $(#[$about])* $state, )+ }

        impl $crate::State for $name {
            const ALL: &'static [Self] = &[$(Self::$state),+];

            fn name(self) -> &'static str {
                match self { $( Self::$state => ::core::stringify!($state), )+ }
            }

            fn outer(self) -> ::core::option::Option<Self> {
                let none = ::core::option::Option::<Self>::None;
                match self {
                    $( Self::$state => none$(.or(::core::option::Option::Some(Self::$outer)))?, )+
                }
            }
        }
    };
}

/// Which state it is in. A field of a script, without a value. See [`Stateful`].
#[derive(Clone, Copy)]
pub struct States<S> {
    /// None before the first run.
    now: Option<S>,
    before: Option<S>,
    wish: Option<S>,
    /// For how long it has been in the state at each depth.
    seconds: [f32; DEEPEST],
}

impl<S> Default for States<S> {
    fn default() -> Self {
        Self {
            now: None,
            before: None,
            wish: None,
            seconds: [0.0; DEEPEST],
        }
    }
}

/// How saved games have it.
#[derive(Serialize, Deserialize)]
struct Saved {
    now: Option<String>,
    before: Option<String>,
    wish: Option<String>,
    seconds: [f32; DEEPEST],
}

impl<S: State> Serialize for States<S> {
    fn serialize<T: serde::Serializer>(&self, to: T) -> Result<T::Ok, T::Error> {
        let name = |state: Option<S>| state.map(|s| s.name().to_owned());
        let saved = Saved {
            now: name(self.now),
            before: name(self.before),
            wish: name(self.wish),
            seconds: self.seconds,
        };
        saved.serialize(to)
    }
}

impl<'de, S: State> Deserialize<'de> for States<S> {
    /// It goes on in the state, without entering it again.
    fn deserialize<T: serde::Deserializer<'de>>(from: T) -> Result<Self, T::Error> {
        let saved = Saved::deserialize(from)?;
        let find = |name: Option<String>| {
            let name = name?;
            S::ALL.iter().copied().find(|s| s.name() == name)
        };
        Ok(Self {
            now: find(saved.now),
            before: find(saved.before),
            wish: find(saved.wish),
            seconds: saved.seconds,
        })
    }
}

impl<S: State> fmt::Debug for States<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", Path(self.now()))
    }
}

/// How many states one is inside of.
fn depth<S: State>(state: S) -> usize {
    std::iter::successors(state.outer(), |s| s.outer())
        .take(DEEPEST - 1)
        .count()
}

/// The one at some depth that a state is inside of, or the state.
fn at<S: State>(state: S, wanted: usize) -> S {
    let mut state = state;
    for _ in wanted..depth(state) {
        state = state.outer().unwrap_or(state);
    }
    state
}

/// The one that it begins in, if others are inside of it.
fn innermost<S: State>(state: S) -> S {
    let mut state = state;
    while depth(state) < DEEPEST - 1
        && let Some(inner) = S::ALL.iter().find(|s| s.outer() == Some(state))
    {
        state = *inner;
    }
    state
}

fn is_inside<S: State>(state: S, of: S) -> bool {
    let of_depth = depth(of);
    of_depth <= depth(state) && at(state, of_depth) == of
}

/// Shows a state with all that it is inside of.
struct Path<S>(S);

impl<S: State> fmt::Display for Path<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for i in 0..depth(self.0) {
            write!(f, "{} / ", at(self.0, i).name())?;
        }
        f.write_str(self.0.name())
    }
}

impl<S: State> States<S> {
    /// The state that it is in, the innermost one.
    pub fn now(&self) -> S {
        self.now.unwrap_or_else(|| innermost(S::ALL[0]))
    }

    /// Whether it is in a state, or in one that is inside of it.
    pub fn is_in(&self, state: S) -> bool {
        self.now.is_some_and(|now| is_inside(now, state))
    }

    /// The state that it was in before this one.
    pub fn before(&self) -> Option<S> {
        self.before
    }

    /// For how many seconds it has been in this state, the innermost one.
    pub fn seconds(&self) -> f32 {
        self.now.map_or(0.0, |now| self.seconds[depth(now)])
    }

    /// For how many seconds it has been in a state or in those inside of it. 0 if it is not.
    pub fn seconds_in(&self, state: S) -> f32 {
        if self.is_in(state) {
            self.seconds[depth(state)]
        } else {
            0.0
        }
    }

    /// Goes to another state when the states run the next time. For what happens from outside,
    /// such as a hit. The last one counts. Nothing happens if it is in there already.
    pub fn go(&mut self, state: S) {
        self.wish = Some(state);
    }
}

macro_rules! stateful {
    ($(#[$meta:meta])* $name:ident, $me:ident) => {
        $(#[$meta])*
        pub trait $name: Sized {
            /// Its states, from [`states!`](crate::states).
            type State: State;

            /// The field that remembers in which state it is.
            fn states(&mut self) -> &mut States<Self::State>;

            /// Once, when it comes into a state. For one inside of another, first the outer one
            /// is entered.
            #[allow(unused_variables)]
            fn enter(&mut self, state: Self::State, me: &mut $me<'_>) {}

            /// In each run, for the state that it is in and before that for those around it.
            /// Gives the state to go to, or nothing to stay.
            #[allow(unused_variables)]
            fn during(&mut self, state: Self::State, me: &mut $me<'_>) -> Option<Self::State> {
                None
            }

            /// Once, when it leaves a state. First the innermost one is left.
            #[allow(unused_variables)]
            fn leave(&mut self, state: Self::State, me: &mut $me<'_>) {}

            /// Runs the states. Call it in every tick, and nothing of the others.
            fn run_states(&mut self, me: &mut $me<'_>) {
                let delta = me.delta();
                let wish = self.states().wish.take();
                let Some(now) = self.states().now else {
                    let first = innermost(wish.unwrap_or(Self::State::ALL[0]));
                    self.states().now = Some(first);
                    for i in 0..=depth(first) {
                        self.enter(at(first, i), me);
                    }
                    me.note("state", Path(first));
                    return;
                };
                for seconds in &mut self.states().seconds {
                    *seconds += delta;
                }
                let is_new = |next: &Self::State| !is_inside(now, *next);
                let mut next = wish.filter(is_new);
                for i in 0..=depth(now) {
                    if next.is_some() {
                        break;
                    }
                    next = self.during(at(now, i), me).filter(is_new);
                    // It may also have asked for another one on the way.
                    let wish = self.states().wish.take_if(|_| next.is_none());
                    next = next.or(wish.filter(is_new));
                }
                if let Some(next) = next {
                    let next = innermost(next);
                    // What is around both is neither left nor entered.
                    let most = depth(now).min(depth(next));
                    let same = (0..=most).take_while(|i| at(now, *i) == at(next, *i)).count();
                    for i in (same..=depth(now)).rev() {
                        self.leave(at(now, i), me);
                    }
                    let states = self.states();
                    states.now = Some(next);
                    states.before = Some(now);
                    states.seconds[same..].fill(0.0);
                    for i in same..=depth(next) {
                        self.enter(at(next, i), me);
                    }
                    me.note("before", Path(now));
                }
                let now = self.states().now();
                let seconds = self.states().seconds();
                me.note("state", format_args!("{}, {seconds:.1} s", Path(now)));
            }
        }
    };
}

stateful! {
    /// A script with states, such as a guard who patrols, fights or flees.
    ///
    /// ```
    /// use ae_script::{Me, Script, Stateful, States, script, states};
    ///
    /// states! {
    ///     pub enum Light {
    ///         Red,
    ///         Green { Steady, Blinks },
    ///     }
    /// }
    ///
    /// script! {
    ///     /// Tells others when they may walk.
    ///     pub struct Crossing {
    ///         light: States<Light>,
    ///     }
    /// }
    ///
    /// impl Stateful for Crossing {
    ///     type State = Light;
    ///
    ///     fn states(&mut self) -> &mut States<Light> {
    ///         &mut self.light
    ///     }
    ///
    ///     fn enter(&mut self, state: Light, me: &mut Me) {
    ///         if state == Light::Green {
    ///             me.show();
    ///         }
    ///     }
    ///
    ///     fn during(&mut self, state: Light, me: &mut Me) -> Option<Light> {
    ///         let seconds = self.light.seconds_in(state);
    ///         match state {
    ///             Light::Red if seconds > 10.0 => Some(Light::Green),
    ///             Light::Green if seconds > 8.0 => Some(Light::Red),
    ///             Light::Steady if seconds > 6.0 => Some(Light::Blinks),
    ///             _ => None,
    ///         }
    ///     }
    ///
    ///     fn leave(&mut self, state: Light, me: &mut Me) {
    ///         if state == Light::Green {
    ///             me.hide();
    ///         }
    ///     }
    /// }
    ///
    /// impl Script for Crossing {
    ///     fn fixed_update(&mut self, me: &mut Me) {
    ///         self.run_states(me);
    ///     }
    /// }
    /// ```
    Stateful, Me
}

stateful! {
    /// The same as [`Stateful`] for scripts that run as a crowd, in
    /// [`crowd_update`](crate::Script::crowd_update).
    StatefulOne, One
}
