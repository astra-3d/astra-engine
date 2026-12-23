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

/// What the next frame is drawn on. Whoever shows the frames sets it before each
/// [`Render`], or in [`RenderSet::Start`].
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screen {
    /// Width and height in pixels. Both are 0 as long as there is none.
    pub size: [u32; 2],
    /// Whether what lies over the picture is drawn, such as the interface of a game. An editor
    /// turns it off while it looks at a scene from elsewhere.
    pub has_overlay: bool,
}

impl Default for Screen {
    fn default() -> Self {
        Self::of([0; 2])
    }
}

impl Screen {
    /// A screen of this size, with everything on it.
    pub fn of(size: [u32; 2]) -> Self {
        Self {
            size,
            has_overlay: true,
        }
    }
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
    .init_resource::<Screen>()
    // Exists even if no gem uses it.
    .add_systems(RenderStartup, || {});
}
