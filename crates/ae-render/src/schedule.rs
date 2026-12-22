//! When rendering systems run.

use ae_app::{App, Render};
use ae_ecs::prelude::*;

use crate::RenderGraph;

/// Runs once, when [`Gpu`](crate::Gpu) and [`RenderGraph`] have just been created and before the first
/// frame is drawn. Gems create their pipelines and add their passes here.
///
/// It is not part of `Startup`, because on some systems there is no device before the
/// window is open.
#[derive(ScheduleLabel, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RenderStartup;

/// The stages of [`Render`]. Without a device only the first runs.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RenderSet {
    /// Creates the device when a window is there.
    Start,
    /// Copies what has changed in the world to the GPU.
    Prepare,
    /// Records the render graph and shows the result.
    Draw,
}

/// Sets up the render schedules of an application. The gem that provides the screen does
/// this once.
pub fn configure(app: &mut App) {
    app.configure_sets(
        Render,
        (
            RenderSet::Start,
            (RenderSet::Prepare, RenderSet::Draw)
                .chain()
                .run_if(resource_exists::<RenderGraph>),
        )
            .chain(),
    )
    // Exists even if no gem uses it.
    .add_systems(RenderStartup, || {});
}
