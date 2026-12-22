//! Land made of heights, in a world without an edge.
//!
//! [`cook`] turns a [`Source`] into files, and [`Land`] reads them. A source is a function,
//! or an [`Export`] of Astra Terrain.
//!
//! The land is cut into square pages of 128 × 128 quads. At level 0 a quad is 2 m wide, and
//! each level doubles that. The four pages of a level below a page cover the same ground.
//!
//! # Network
//!
//! Nothing here replicates or persists. The files are assets: they are cooked once, and
//! servers and clients read the same ones.

mod cook;
mod export;
mod files;
mod page;

pub use cook::{Area, Ground, Source, cook};
pub use export::Export;
pub use files::{Land, Scale};
pub use page::{LAYERS, LEVELS, PAGE_QUADS, Page, PageId, SPACING, WEIGHT_QUADS};
