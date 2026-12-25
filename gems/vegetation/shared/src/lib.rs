//! Plants, rocks and whatever else stands on land by the million: painted with a brush, or grown
//! by rules.
//!
//! A [`Garden`] is a folder with the [`PlantKind`]s and with every plant that somebody has
//! painted. Those that grow by rules are in no file: the same place gives the same plants on
//! every computer, so a whole country of grass takes no room. [`Grower`] says which plants stand
//! in a cell, and [`Gardener`] has the brushes.
//!
//! A plant that was painted on land knows no height of its own. If the land is shaped later, it
//! goes along. How large plants are, how they lean and which way they look comes from the values
//! of their kind, so a change of those reaches all that are there.
//!
//! Drawing is in `ae-gem-vegetation-client`, and the mode of the editor in
//! `ae-gem-vegetation-editor`.
//!
//! # Network
//!
//! Nothing here replicates. Every computer has the same files, and gets the same plants from them.

mod files;
mod footing;
mod garden;
mod gardener;
mod grow;
mod kind;
mod part;
#[cfg(feature = "physics")]
mod solid;

pub use garden::{CellId, Garden, Plant};
pub use gardener::{Gardener, Onto, Surface, Taken};
pub use grow::{Grower, Placed};
pub use kind::PlantKind;
pub use part::{PLANTS, PlantsFile, ShownPlants, add_plants_part, follow_plants};
#[cfg(feature = "physics")]
pub use solid::{SolidPlant, SolidPlantsGem};
