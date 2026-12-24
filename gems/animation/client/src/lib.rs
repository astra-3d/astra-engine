//! Characters that move.
//!
//! An object with a model that has bones, and the part `Animation`, stands, walks and runs by how
//! fast it goes. Scripts do everything else with [`Animated`]:
//!
//! ```
//! use ae_gem_animation_client::{Act, Animated};
//! use astra_engine_client::prelude::*;
//!
//! script! {
//!     /// Strikes with the left button of the mouse.
//!     struct Fighter {}
//! }
//! impl Script for Fighter {
//!     fn update(&mut self, me: &mut Me) {
//!         if me.button_pressed(MouseButton::Left) && !me.is_animating("Attack") {
//!             me.animate(Act::once("Attack").speed(1.2));
//!         }
//!     }
//! }
//! ```
//!
//! # Many characters
//!
//! The GPU works out the bones, and only of those who can be seen. It is told when somebody
//! begins something else, and nothing while they go on. A movement goes over to the next one from
//! the pose that was shown last, so it can be interrupted at any time.
//! `cargo bench -p ae-gem-animation-client` measures it.
//!
//! # Limits
//!
//! In the crowd each character does one movement at a time and does not know the ground. Whoever
//! needs more has a [`Figure`]. In the editor a character stands as in its file until the game
//! runs.
//!
//! # Network
//!
//! Nothing here is sent. See `ae-gem-animation`.

/// The code in the manual has to work.
#[cfg(doctest)]
#[doc = include_str!("../../../../docs/manual/animation.md")]
mod manual {}

mod crowd;

use astra_engine_client::prelude::*;
use astra_engine_client::render::{RenderSet, SceneStartup};

pub use ae_gem_animation::*;

/// Lets characters move, and shows it. It brings [`AnimationGem`] along.
#[derive(Clone, Copy, Debug, Default)]
pub struct AnimationClientGem;

/// How many characters have bones on the GPU.
pub fn count(world: &World) -> usize {
    world
        .get_resource::<crowd::Crowd>()
        .map_or(0, |c| c.count())
}

impl Gem for AnimationClientGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        AnimationGem.build(app);
        app.init_resource::<crowd::Crowd>()
            .add_systems(RenderStartup, crowd::start.after(SceneStartup))
            .add_systems(Render, crowd::enter.before(RenderSet::Prepare))
            .add_systems(
                Render,
                (
                    crowd::tell,
                    crowd::show_faces,
                    crowd::send,
                    crowd::watch,
                    crowd::watch_faces,
                )
                    .chain()
                    .after(RenderSet::Prepare)
                    .before(RenderSet::Draw)
                    .run_if(resource_exists::<crowd::OnGpu>),
            );
        app.world_mut().add_observer(crowd::leave);
        app.world_mut().add_observer(crowd::come_down);
        app.world_mut().add_observer(crowd::lose_shape);
    }
}
