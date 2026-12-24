//! Astra Engine for programs with a window: everything in `astra-engine`, and drawing.
//!
//! Clients and the `-client` crates of gems depend on this. Servers and shared crates
//! depend on `astra-engine`, which has no graphics. They are two crates and not a feature,
//! because Cargo merges features and would bring the renderer into a server.
//!
//! ```no_run
//! use astra_engine_client::prelude::*;
//!
//! fn main() -> AppExit {
//!     App::new().add_gem(ClientGem::default()).run()
//! }
//! ```

mod present;

pub use ae_platform as platform;
pub use ae_render as render;
pub use astra_engine::*;
pub use present::ClientGem;

/// Scene files, and how they are drawn: everything in [`ae_scene`], with a [`SceneFileGem`](scene::SceneFileGem)
/// that gives shapes their meshes.
pub mod scene {
    pub use ae_scene::*;
    pub use ae_scene_client::{Meshes, SceneFileGem};
}

/// What clients usually need.
pub mod prelude {
    pub use crate::ClientGem;
    pub use ae_platform::{MainWindow, WindowGem};
    pub use ae_render::{
        Detail, Gpu, Material, Mesh, MeshId, MeshInstance, Model, Pass, Picker, RenderGraph,
        RenderStartup, Scene,
    };
    pub use astra_engine::prelude::*;
}
