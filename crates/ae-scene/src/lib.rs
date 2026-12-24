//! Scene files: what the editor writes and games open.
//!
//! # Owns
//!
//! [`SceneFile`], a list of objects with a place and [parts](Part), the [`PartKinds`] that say
//! what a part can be set to and which components it becomes, and [`show`], which keeps the
//! entities of a world in step with a file.
//!
//! # Does not own
//!
//! Changing files by hand or mouse, which is the editor's, and drawing. `ae-scene-client` gives
//! shapes their meshes. A server opens the same files without it.
//!
//! # In a game
//!
//! ```no_run
//! use ae_app::App;
//! use ae_scene::SceneFileGem;
//!
//! App::new().add_gem(SceneFileGem::open("scenes/town.ascene"));
//! ```
//!
//! A project adds [kinds of parts](PartKind) of its own with [`AddPart::add_part`], and the
//! editor then offers them like those that come with the engine.
//!
//! # Limits
//!
//! While a game runs, children go where their parents go, in the [`Follow`] part of each tick
//! and frame. A shear, as from turning inside of a stretched parent, is left out.

mod builtin;
mod coming;
mod family;
mod file;
mod form;
mod kind;
mod pattern;
mod session;
mod shown;
mod tags;

pub use builtin::{CAMERA, LIGHT, SHAPE, SUN, TAGS, shape};
pub use coming::{Ahead, Arrive, helpers, load, loaded, take_loaded};
pub use family::{
    Added, Child, Follow, Inside, Kept, Loose, Objects, Regrouped, add_scene, create, despawn,
    entity_of, follow, keep, put_in, spawn, spawn_pattern, with_inside,
};
#[doc(hidden)]
pub use family::{follow as __follow, is_needed as __is_needed};
pub use file::{Branch, Object, ObjectId, Part, Place, SceneError, SceneFile, Value};
pub use form::Form;
pub use kind::{AddPart, Change, Draft, Holds, Offer, PartKind, PartKinds, Property, Settings};
pub use pattern::{Filled, Patterns};
pub use session::{KeepInGames, More, Resumed, Session, forget_kept};
pub use shown::{
    FromScene, Opened, Order, SceneFileGem, Shown, add_part, open, part, set, show, take_part,
};
pub use tags::{Tagged, Tags};

/// A colour as people and files write it, to the linear light that the renderer takes.
pub fn linear(color: [f32; 3]) -> [f32; 3] {
    color.map(|v| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    })
}
