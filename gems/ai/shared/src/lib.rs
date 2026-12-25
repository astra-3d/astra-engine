//! Characters that notice, remember, decide and work together.
//!
//! Give somebody [`Senses`] and a [`Side`], and [`Memory`] fills with what they see and hear of
//! others. Scripts ask with [`Aware`], or [`AwareOne`] in a crowd. With a [`plan`] they decide what
//! to do, or they follow a file with states, see [`mind`]. A [`Squad`] works together, and [`Tactics`] finds cover and good places to stand. A
//! [`Director`] decides how many enemies there are, by how the players are doing.
//!
//! # Network
//!
//! Nothing replicates or persists. The server decides, and clients see what characters do.

mod aloud;
mod aware;
mod danger;
mod director;
#[cfg(test)]
mod director_tests;
pub mod mind;
mod parts;
mod places;
#[cfg(test)]
mod plan_tests;
mod plans;
mod relations;
mod sense;
mod squad;
mod tactics;
#[cfg(test)]
mod tactics_tests;
#[cfg(test)]
mod tests;
mod uses;

use ae_gem_navigation::NavigationGem;
use ae_gem_physics::{PhysicsGem, Simulate};
use astra_engine::prelude::*;
use astra_engine::script::Scripts;

pub use aware::{Aware, AwareOne};
pub use danger::{Danger, Threat};
pub use director::{Director, Directs, Phase, Stress};
pub use parts::{DANGER, DIRECTOR, RELATIONS, SENSES, SIDE, SQUAD, STRESS, USABLE};
pub use places::{Asks, Places};
pub use plans::{Does, plan, plan_one, rise};
pub use relations::{Relation, Relations, Sides};
pub use sense::{Forgotten, How, Known, Memory, Noise, Noises, Noticed, Senses, Side};
pub use squad::{Formation, Squad};
pub use tactics::{Tactics, TacticsOne};
pub use uses::{Spot, Usable, Used, UsesThings};

/// The part of [`FixedUpdate`] in which everybody looks around. It runs before scripts.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Sense;

/// Lets characters notice each other and decide what to do.
#[derive(Clone, Copy, Debug, Default)]
pub struct AiGem;

impl Gem for AiGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn requires(&self, needs: &mut Requirements) {
        needs.gem::<PhysicsGem>();
        needs.gem::<NavigationGem>();
    }

    fn build(&self, app: &mut App) {
        parts::add(app);
        app.init_resource::<Noises>()
            .init_resource::<sense::News>()
            .init_resource::<danger::Dangers>()
            .init_resource::<plans::Plans>()
            .init_resource::<squad::Squads>()
            .init_resource::<uses::Uses>()
            .init_resource::<Sides>()
            .configure_sets(FixedUpdate, Sense.before(Scripts))
            .add_systems(
                FixedUpdate,
                (
                    danger::gather,
                    relations::gather,
                    sense::sense,
                    squad::gather,
                    squad::share,
                    (squad::turns, squad::rings, squad::ranks),
                    sense::spread,
                    director::strain,
                    director::direct,
                    uses::settle,
                )
                    .chain()
                    .in_set(Sense),
            )
            .add_systems(FixedUpdate, tactics::duck.after(Scripts).before(Simulate))
            .add_systems(FixedUpdate, aloud::think_aloud.after(Scripts))
            .add_systems(FixedUpdate, mind::think_aloud.after(Scripts));
        mind::add(app);
    }
}

/// The code in the manual has to work.
#[cfg(doctest)]
mod manual {
    #[doc = include_str!("../../../../docs/manual/behaviour.md")]
    struct Behaviour;
}
