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
//! Headless only. Windows and drawing arrive in M1; see the roadmap in `PROJECT.md`.

pub use ae_app as app;
pub use ae_core as core;
pub use ae_ecs as ecs;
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
    pub use ae_world::glam::{Quat, Vec2, Vec3};
    pub use ae_world::{Position, Sector, Transform, WorldGem};
}
