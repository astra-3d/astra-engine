//! The renderer.
//!
//! # Owns
//!
//! The GPU device and the render graph.
//!
//! # Does not own
//!
//! Windows, which are `ae-platform`'s, and effects such as water or fog, which are gems
//! that add passes to the graph.

mod gpu;
mod graph;
mod picture;
mod schedule;
mod surface;

pub use gpu::{Gpu, GpuError};
pub use graph::{GraphError, Pass, PassContext, RenderGraph, TextureDescription, TextureId};
pub use picture::Picture;
pub use schedule::{RenderSet, RenderStartup, configure};
pub use surface::{Frame, WindowSurface};
pub use wgpu;
