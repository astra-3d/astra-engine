//! Land made of heights, in a world without an edge.
//!
//! [`cook`] turns a [`Source`] into files, and [`Land`] reads them. A source is a function,
//! or an [`Export`] of Astra Terrain. [`Relief`] answers how high the ground is, and where a
//! ray meets it.
//!
//! The land is cut into square pages of 128 × 128 quads. At level 0 a quad is 2 m wide, and
//! each level doubles that. The four pages of a level below a page cover the same ground.
//!
//! With the feature `physics`, `SolidLandGem` lets bodies and characters of `ae-gem-physics` stand
//! on it.
//!
//! # Network
//!
//! Nothing here replicates or persists. The files are assets: they are cooked once, and
//! servers and clients read the same ones.

mod cook;
mod edits;
mod export;
mod files;
mod finer;
mod import;
mod lay;
mod pack;
mod page;
mod part;
mod raster;
mod relief;
mod sculpt;
#[cfg(feature = "physics")]
mod solid;

pub use cook::{Area, Ground, Source, cook};
pub use export::Export;
pub use files::{Land, Scale};
pub use import::{Import, ImportGround, Picture};
pub use lay::{Only, Press, Stamp, Way};
pub use page::{LAYERS, LEVELS, PAGE_QUADS, Page, PageId, SPACING, WEIGHT_QUADS};
pub use part::{LAND, LandFile, ShownLand, add_land_part, follow_land};
pub use relief::Relief;
pub use sculpt::{Falloff, Flattens, LandBrush, Sculptor, Tool};
#[cfg(feature = "physics")]
pub use solid::{SolidLandGem, SolidPage};
