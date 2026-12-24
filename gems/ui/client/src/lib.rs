//! The interface of a game: texts, buttons, bars and menus, over the picture and over things.
//!
//! Everything is an object of the scene with a [`Place`] and something to see, such as a [`Text`]
//! or a [`Button`], so it is built in the editor like the rest of a game. What is inside of a
//! [`Panel`] can be put in a row or a column. An object that is not on the screen but [over its
//! place](Place::over) in the world is a name or a health bar.
//!
//! Scripts change it with [`Interface`], and hear about it in
//! [`on_click`](astra_engine_client::script::Script::on_click) and
//! [`on_change`](astra_engine_client::script::Script::on_change).
//!
//! ```
//! use ae_gem_ui_client::Interface;
//! use astra_engine_client::prelude::*;
//!
//! script! {
//!     /// Counts how often its button was clicked.
//!     struct Counter { count: u32 }
//! }
//! impl Script for Counter {
//!     fn on_click(&mut self, me: &mut Me, button: Entity) {
//!         self.count += 1;
//!         me.other(button).write(format!("{} times", self.count));
//!     }
//! }
//! ```
//!
//! # Size
//!
//! Lengths are in points, and a screen is 1080 points high. So an interface looks the same on a
//! small window and on a large screen, and its letters are sharp on both. On a screen that is
//! narrower than 4 to 3, it is 1440 points wide instead.
//!
//! # Speed
//!
//! A text is set once and kept until it changes. Things over places that are out of sight or too
//! far away are left out before anything else is done for them. `cargo bench -p
//! ae-gem-ui-client` measures thousands of names with health bars.
//!
//! # Limits
//!
//! A [`Field`] has one line and does not hide what is written, so it is not for passwords. What is
//! over a thing is also seen through walls.
//!
//! # Network
//!
//! Nothing here is sent. An interface belongs to one player, and shows what the others have sent.

/// The code in the manual has to work.
#[cfg(doctest)]
#[doc = include_str!("../../../../docs/manual/interface.md")]
mod manual {}

mod draw;
mod field;
mod interface;
mod layout;
mod parts;
mod touch;

use astra_engine_client::app::Render;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{RenderSet, Screen};
use astra_engine_client::script::{Answers, Signals};

pub use draw::INTERFACE_PASS;
pub use interface::Interface;
pub use layout::Shaped;
pub use parts::{
    BAR, BUTTON, Bar, Button, FIELD, Field, Inside, PANEL, PICTURE, PLACE, Panel, Picture, Place,
    SLIDER, SWITCH, Scrolled, Slider, Switch, TEXT, Text,
};

/// How many things of the interface the last picture has.
pub fn shown(world: &World) -> usize {
    world
        .get_resource::<layout::Laid>()
        .map_or(0, |laid| laid.nodes.len())
}

/// Draws the interface and tells scripts what the player does with it.
#[derive(Clone, Copy, Debug, Default)]
pub struct UiClientGem;

impl Gem for UiClientGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        parts::add(app);
        app.init_resource::<layout::Laid>()
            .init_resource::<layout::Fonts>()
            .init_resource::<touch::Touched>()
            .init_resource::<draw::Drawing>()
            .init_resource::<field::Writing>()
            .init_resource::<Signals>()
            .init_resource::<Screen>()
            .init_resource::<Input>()
            .add_systems(RenderStartup, draw::add_pass)
            .add_systems(
                Render,
                (layout::forget, layout::lay_out, draw::paint)
                    .chain()
                    .in_set(RenderSet::Prepare),
            )
            .add_systems(Update, touch::touch.before(Answers));
    }
}
