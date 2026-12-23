//! Every script in this folder. The editor writes this file, so do not change it.

use astra_engine_client::prelude::*;

#[path = "spin.rs"]
pub mod spin;
#[path = "walker.rs"]
pub mod walker;

/// Adds all of them to the game.
pub fn add(app: &mut App) {
    app.add_script::<spin::Spin>();
    app.add_script::<walker::Walker>();
}
