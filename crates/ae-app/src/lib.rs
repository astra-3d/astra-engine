//! The application: gems, schedules, the fixed tick and the headless runner.
//!
//! # Owns
//!
//! [`App`], the [`Gem`] contract, the engine's [schedules](Startup), and the loop that
//! turns real time into ticks.
//!
//! # Does not own
//!
//! Features. Whatever is not needed by both a server and a client is a gem.
//!
//! ```
//! use ae_app::{App, Gem, GemInfo, FixedUpdate, gem_info};
//! use ae_ecs::prelude::*;
//!
//! #[derive(Resource, Default)]
//! struct Score(u32);
//!
//! struct ScoreGem;
//!
//! impl Gem for ScoreGem {
//!     fn info(&self) -> GemInfo {
//!         gem_info!()
//!     }
//!
//!     fn build(&self, app: &mut App) {
//!         app.init_resource::<Score>()
//!             .add_systems(FixedUpdate, |mut score: ResMut<Score>| score.0 += 1);
//!     }
//! }
//!
//! let mut app = App::new();
//! app.add_gem(ScoreGem);
//! app.run_ticks(3).unwrap();
//! assert_eq!(app.world().resource::<Score>().0, 3);
//! ```

mod app;
mod exit;
mod gem;
mod gem_time;
#[cfg(feature = "hot-patching")]
mod patch;

pub use app::{
    App, FixedLast, FixedUpdate, FrameTime, GameSpeed, Leave, Render, Resume, Startup, Suspend,
    TickAge, TickPace, TickStats, TickTime, Update,
};
pub use exit::{AppExit, ExitRequest};
pub use gem::{Gem, GemErrors, GemInfo, Requirements};
pub use gem_time::GemTimes;
