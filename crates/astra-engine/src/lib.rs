//! Astra Engine: a 3D game engine for large, persistent, online worlds.
//!
//! This crate is what games and gems depend on. It re-exports the crates of the engine and
//! has no code of its own.
//!
//! | Module | Crate | Contents |
//! |---|---|---|
//! | [`app`] | `ae-app` | `App`, gems, schedules, the headless runner |
//! | [`core`] | `ae-core` | Time and logging |
//! | [`ecs`] | `ae-ecs` | Entities, components, systems |
//! | [`world`] | `ae-world` | Places in the world |
//! | [`scene`] | `ae-scene` | Scene files, and what they become |
//! | [`script`] | `ae-script` | Behaviour of single objects |
//! | [`input`] | `ae-input` | What the player presses, which nobody does on a server |
//! | [`look`] | `ae-look` | Cameras, lamps and smooth movement, as data |
//! | [`math`] | `glam` | Vectors, matrices, rotations |
//!
//! ```
//! use astra_engine::prelude::*;
//!
//! #[derive(Component)]
//! struct Age(u64);
//!
//! fn grow(mut query: Query<&mut Age>) {
//!     for mut age in &mut query {
//!         age.0 += 1;
//!     }
//! }
//!
//! let mut app = App::new();
//! app.world_mut().spawn(Age(0));
//! app.add_systems(FixedUpdate, grow);
//! app.run_ticks(10).unwrap();
//! ```
//!
//! # Status
//!
//! Windows and drawing are in `astra-engine-client`. See the roadmap in `PROJECT.md`.

pub use ae_app as app;
pub use ae_core as core;
pub use ae_ecs as ecs;
pub use ae_input as input;
pub use ae_look as look;
pub use ae_scene as scene;
pub use ae_script as script;
pub use ae_world as world;
pub use ae_world::glam as math;

/// What games and gems usually need.
pub mod prelude {
    pub use ae_app::{
        App, AppExit, ExitRequest, FixedLast, FixedUpdate, FrameTime, GameSpeed, Gem, GemInfo,
        GemTimes, Render, Requirements, Startup, TickStats, TickTime, Update, gem_info,
    };
    pub use ae_core::log;
    pub use ae_core::time::TickRate;
    pub use ae_ecs::prelude::*;
    pub use ae_input::{Gamepad, GamepadButton, Input, KeyCode, MouseButton};
    pub use ae_look::{Camera, Elsewhere, PointLight, Smooth, SpotLight, Sun};
    pub use ae_script::{
        AddScript, Collision, Curve, Dice, Ease, Edited, Failing, GameSaved, Gradient, Hue, Me,
        ModelPath, One, Pattern, SavedGame, SceneOpened, ScenePath, Script, Spring, State,
        Stateful, StatefulOne, States, Steps, Target, Timer, choices, ease, group, noise, pulse,
        script, states, turn_between,
    };
    pub use ae_world::glam::{Quat, Vec2, Vec3};
    pub use ae_world::{Position, Sector, Transform, WorldGem};
}
