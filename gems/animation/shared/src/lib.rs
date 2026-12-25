//! Skeletons, movements from glTF files, and who does which of them.
//!
//! [`Motions`] are the movements in a file. An [`Animator`] says which one an entity does, since
//! when and how fast. A [`Gait`] chooses between standing, walking and running by how fast the
//! entity goes, so that feet do not slide.
//!
//! A [`Figure`] does more, and is worked out on the CPU: what a [`Graph`] with states says,
//! different things with different parts of the body, and movements over all of that.
//!
//! A [`Face`] has shapes that blend, such as a smile.
//!
//! Nothing here draws. A server can ask where a hand is with [`Animator::pose`] and
//! [`Figure::pose`].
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
mod build;
mod choice;
mod clip;
mod face;
mod fall;

mod figure;
mod flesh;
mod gait;
mod graph;
mod hit;
mod keys;
mod lend;
mod limb;
mod mirror;
mod motion;
mod motions;
mod part;
mod perform;
mod plan;
mod plant;
mod sway;
mod touch;

use astra_engine::look::Remember;
use astra_engine::prelude::*;
use astra_engine::scene::follow;
use astra_engine::script::Scripts;
use astra_engine::world::Settle;

pub use animator::{Animator, seconds};
pub use build::{Build, Limb};
pub use clip::{CLIP, Clip, ClipError, HANDLES, Moves, Rig, handle};
pub use face::{Curve, Face};
pub use fall::{FALLING, Falls};
pub use figure::{Aim, Figure, Play};
pub use gait::{Gait, Goes};
pub use graph::{
    Auto, Course, Does, Graph, GraphError, GraphValue, Layer, MOST_MIXED, Machine, Moment, Much,
    State, Test, Way,
};
pub use keys::{How, Key, Keyed, SAME, at, set};
pub use motion::{Motion, Track};
pub use motions::{Joint, Motions, MotionsError, SAMPLES, Spot};
pub use part::{ANIMATION, Act, Animated, HELD, Happened, change_graph};
pub use perform::{Performance, leave, leave_face, perform, perform_face};
pub use plan::Plan;
pub use sway::{Breeze, SWINGS, Sway, Sways};
pub use touch::{Goal, Held};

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
        part::add(app);
        sway::add(app);
        app.world_mut().add_observer(fall::clear);
        let begin = || part::begin.run_if(part::is_needed).before(Scripts);
        app.add_systems(
            FixedUpdate,
            (
                begin(),
                (part::take, sway::begin.run_if(any_with_component::<Sways>)).after(Scripts),
            ),
        )
        .add_systems(Update, begin())
        .add_systems(FixedLast, part::after.after(Animate));
        app.add_systems(
            FixedLast,
            (
                animator::finish,
                gait::go,
                figure::step,
                face::step,
                fall::fall,
                touch::carry,
                // What is inside of a sword goes with it at once.
                follow.run_if(any_with_component::<Held>),
            )
                .chain()
                .in_set(Animate)
                .after(Settle)
                .before(Remember),
        );
    }
}
