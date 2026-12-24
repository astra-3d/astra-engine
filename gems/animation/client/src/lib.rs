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
//! Each character does one movement at a time. The body does not know about the ground yet, and
//! nothing can be held in a hand. In the editor a character stands as in its file until the game
//! runs. Shapes far away have as many triangles as near ones.
//!
//! # Network
//!
//! Nothing here is sent. See `ae-gem-animation`.

/// The code in the manual has to work.
#[cfg(doctest)]
#[doc = include_str!("../../../../docs/manual/animation.md")]
mod manual {}

mod crowd;
mod part;

use astra_engine_client::prelude::*;
use astra_engine_client::render::{RenderSet, SceneStartup};
use astra_engine_client::script::Scripts;

pub use ae_gem_animation::*;
pub use part::{ANIMATION, Act, Animated, Happened};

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
        part::add(app);
        let begin = || part::begin.run_if(part::is_needed).before(Scripts);
        app.init_resource::<crowd::Crowd>()
            .add_systems(FixedUpdate, begin())
            .add_systems(Update, begin())
            .add_systems(FixedLast, part::after.after(Animate))
            .add_systems(RenderStartup, crowd::start.after(SceneStartup))
            .add_systems(Render, crowd::enter.before(RenderSet::Prepare))
            .add_systems(
                Render,
                (crowd::tell, crowd::send, crowd::watch)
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
