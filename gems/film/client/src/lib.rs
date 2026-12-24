//! What is seen and heard of a film.
//!
//! [`FilmClientGem`] brings [`FilmGem`] along, and adds the cameras, sounds and effects. While a
//! film has a camera, the picture is taken from there. The camera of the game stays where it is,
//! so that no script has to know about it.
//!
//! # Features
//!
//! `audio`, which is on, plays sounds with `ae-gem-audio-client`. `vfx` shows effects with
//! `ae-gem-vfx-client`. The game adds those gems itself.
//!
//! # Network
//!
//! Nothing here is sent. See `ae-gem-film`.

/// The code in the manual has to work.
#[cfg(doctest)]
#[doc = include_str!("../../../../docs/manual/films.md")]
mod manual {}

mod show;

use astra_engine_client::prelude::*;
use astra_engine_client::script::Late;

pub use ae_gem_film::*;

/// Lets films play, and shows them.
#[derive(Clone, Copy, Debug, Default)]
pub struct FilmClientGem;

/// The part of [`Update`] in which the picture goes over to the cameras of films, after everything
/// that moves the camera of the game.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shooting;

impl Gem for FilmClientGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        FilmGem.build(app);
        app.init_resource::<show::Shows>()
            .add_systems(Update, show::show.in_set(Shooting).after(Late));
    }
}
