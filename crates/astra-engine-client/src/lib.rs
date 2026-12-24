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
pub use ae_scene as scene;
pub use ae_script as script;
pub use astra_engine::*;
pub use present::ClientGem;

/// What clients usually need.
pub mod prelude {
    pub use crate::ClientGem;
    pub use ae_platform::{
        Gamepad, GamepadButton, Input, KeyCode, MainWindow, MouseButton, WindowGem,
    };
    pub use ae_render::{
        Camera, Detail, Gpu, Material, Mesh, MeshId, MeshInstance, Model, Pass, Picker, PointLight,
        RenderGraph, RenderStartup, Scene, Smooth, SpotLight, Sun,
    };
    pub use ae_script::{
        AddScript, Collision, Hue, Me, ModelPath, One, Pattern, ScenePath, Script, Target, Timer,
        choices, ease, group, script,
    };
    pub use astra_engine::prelude::*;
}
