//! Films inside of a game: cameras, characters, sounds, effects and settings on one timeline.
//!
//! A film is a file that ends with `.afilm`, see [`Reel`]. The part `Film` of an object plays it,
//! and scripts do so with [`Filmed`]:
//!
//! ```
//! use ae_gem_film::{Cue, FilmEnded, Filmed};
//! use astra_engine::prelude::*;
//!
//! script! {
//!     /// Shows how the gate opens.
//!     pub struct Gate {}
//! }
//!
//! impl Script for Gate {
//!     fn start(&mut self, me: &mut Me) {
//!         me.play_film("films/gate.afilm");
//!         me.listen(|_: &mut Self, _: &mut Me, cue: &Cue| println!("now: {}", cue.name));
//!         me.listen(|_: &mut Self, me: &mut Me, _: &FilmEnded| me.destroy());
//!     }
//! }
//! ```
//!
//! # Owns
//!
//! The time of films, and what it does to objects: places, movements, settings, and scripts that
//! wait. Cameras, sounds and effects are in `ae-gem-film-client`.
//!
//! # How it works
//!
//! Everything in a film follows from its time alone, so one can go to any moment of it. Only who
//! walks because he is moved, and the soft change from one movement to the next, need the ticks
//! before. The film has the last word in each tick, after scripts and bodies.
//!
//! # Limits
//!
//! A body that falls or is pushed keeps its own speed while a film moves it. Give things that a
//! film moves a body that is moved by scripts, or none.
//!
//! # Network
//!
//! Nothing is sent. A server that plays a film moves its objects, and they are replicated like
//! everything that moves. Start the same film on clients to see its cameras.
//! Nothing is kept.

mod play;
mod reel;
mod script;

use astra_engine::prelude::*;
use astra_engine::world::Settle;

pub use play::{Film, Filming};
pub use reel::{
    ANGLE, Actor, FilmCamera, Mark, Noise, REEL, Reel, ReelError, SEEN, Seen, Set, Setting, Shot,
    Spark, Take, Who,
};
pub use script::{Cue, FILM, FilmEnded, Filmed};

/// Lets films play. It needs `AnimationGem`, or the gem for clients that brings it.
#[derive(Clone, Copy, Debug, Default)]
pub struct FilmGem;

impl Gem for FilmGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        script::add(app);
        app.add_systems(FixedLast, play::step.in_set(Filming).before(Settle));
    }
}
