//! Skeletons, movements from glTF files, and who does which of them.
//!
//! [`Motions`] are the movements in a file. An [`Animator`] says which one an entity does, since
//! when and how fast. A [`Gait`] chooses between standing, walking and running by how fast the
//! entity goes, so that feet do not slide.
//!
//! Nothing here draws. A server can ask where a hand is with [`Animator::pose`].
//!
//! # Time
//!
//! Movements follow the ticks. They wait while the game is paused, and are slow in slow motion.
//!
//! # Network
//!
//! Nothing is sent yet. Every movement is known by its file, its number and the tick in which it
//! began, so that is all there will be to send.

mod animator;
mod gait;
mod motions;

use astra_engine::prelude::*;
use astra_engine::world::Settle;

pub use animator::{Animator, seconds};
pub use gait::{Gait, Goes};
pub use motions::{Joint, Motion, Motions, MotionsError, SAMPLES, Spot};

/// Lets entities do the movements of their models.
#[derive(Clone, Copy, Debug, Default)]
pub struct AnimationGem;

/// When movements begin and end, near the end of each tick.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Animate;

impl Gem for AnimationGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        app.add_systems(
            FixedLast,
            (animator::finish, gait::go)
                .chain()
                .in_set(Animate)
                .after(Settle),
        );
    }
}
