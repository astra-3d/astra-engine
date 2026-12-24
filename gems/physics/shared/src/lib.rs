//! Rigid bodies: things that fall, roll, collide and push each other.
//!
//! [Rapier](https://rapier.rs) solves the contacts. Everything around it is the engine's own:
//! components, places in a world without an edge, and what games ask. No type of Rapier is
//! public, so it can be changed for something else.
//!
//! # Owns
//!
//! | | |
//! |---|---|
//! | [`Collider`] | A form that others cannot pass. Alone it never moves, like a floor |
//! | [`Body`] | Makes it move: [freely](Moves::Freely), or [by rules](Moves::ByRules) like a lift |
//! | [`Velocity`], [`Pushes`] | How a body moves now, and what acts on it |
//! | [`Character`] | Walks like a person, over steps and slopes |
//! | [`Joint`] | Holds a body to another one: hinges, sliders, ropes, springs |
//! | [`PartOf`] | A collider that belongs to the body of another entity |
//! | [`Physics`] | Gravity, rays, and who touches whom |
//!
//! ```
//! use ae_gem_physics::{Body, Collider, PhysicsGem, Shape};
//! use astra_engine::prelude::*;
//!
//! let mut app = App::new();
//! app.add_gem(PhysicsGem);
//! let floor = Shape::Box(Vec3::new(20.0, 1.0, 20.0));
//! app.world_mut().spawn((Collider::new(floor), Transform::at(Vec3::Y * -0.5)));
//! let ball = (Body::default(), Collider::new(Shape::Ball(0.5)));
//! let ball = app.world_mut().spawn((ball, Transform::at(Vec3::Y * 5.0))).id();
//! app.run_ticks(60).unwrap();
//! let place = app.world().get::<Transform>(ball).unwrap().translation;
//! assert!((place.y - 0.5).abs() < 0.02);
//! ```
//!
//! # In a scene
//!
//! The gem adds the parts `Body`, `Collider`, `Character` and `Joint`, and new shapes get a collider
//! by themselves. A collider or a joint belongs to the body of the nearest object above it that has
//! one. Scripts are told when their object touches another one, and [`Physical`] gives them speed,
//! pushes and rays. All of this is the same on a server.
//!
//! ```
//! use ae_gem_physics::{Physical, PhysicsGem};
//! use astra_engine::prelude::*;
//!
//! script! {
//!     /// Jumps, and dies in lava.
//!     pub struct Hero {
//!         #[unit("m")]
//!         jump: f32 = 1.2,
//!     }
//! }
//!
//! impl Script for Hero {
//!     fn update(&mut self, me: &mut Me) {
//!         let ahead = f32::from(u8::from(me.key(KeyCode::KeyW)));
//!         me.go(Vec3::NEG_Z * ahead * 4.0);
//!         if me.key_pressed(KeyCode::Space) {
//!             me.jump(self.jump);
//!         }
//!     }
//!
//!     fn on_trigger_enter(&mut self, me: &mut Me, other: Entity) {
//!         if me.other(other).name() == "Lava" {
//!             me.destroy();
//!         }
//!     }
//! }
//!
//! let mut app = App::new();
//! app.add_gem(PhysicsGem).add_script::<Hero>();
//! ```
//!
//! A game for one player is best with 60 ticks in a second
//! ([`App::set_tick_rate`]), because keys then reach bodies sooner.
//!
//! # Time
//!
//! Everything happens in [`FixedUpdate`], in the set [`Simulate`]. A tick is divided into steps
//! of at most 1/60 s, so a game with 20 ticks in a second is as stable as one with 60.
//!
//! # Moving things by hand
//!
//! Changing the [`Transform`] of a free body puts it there at once. One that moves by rules
//! goes there within the tick, and takes along what stands on it. A collider without a body can
//! be moved too, but pushes nothing on its way.
//!
//! # Far away
//!
//! Rapier has numbers that are exact to a millimetre within 8 km. The origin follows the
//! bodies that move, in whole sectors, so it does not matter where in the world they are. It
//! does matter how far they are from each other: one [`App`] should not simulate things that
//! are more than some 10 km apart.
//!
//! # Network
//!
//! Nothing replicates or persists by itself. The server decides, and a game replicates
//! [`Transform`] and, if clients need it, [`Velocity`]. Two machines do not promise the same
//! result to the last digit.

mod body;
mod character;
mod cook;
mod facet;
mod joint;
mod physics;
mod scene;
mod step;
#[cfg(test)]
mod tests;
mod triangles;

use astra_engine::prelude::*;

pub use body::{
    Body, Collider, Heights, Layers, Locks, Moves, PartOf, Pushes, Shape, Triangles, Velocity,
};
pub use character::{Character, Footing, Walk};
pub use joint::{Joint, Link, Motor};
pub use physics::{Hit, Look, Physics, Touch};
pub use scene::{BODY, CHARACTER, COLLIDER, Cast, Casts, JOINT, Physical, PhysicalOne};
pub use triangles::ModelError;

/// The part of [`FixedUpdate`] in which bodies move. What pushes them runs before it, and what
/// reacts to [touches](Physics::touches) after it.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Simulate;

/// Lets everything with a [`Body`] or a [`Collider`] move and collide, in scenes and for scripts
/// too.
#[derive(Clone, Copy, Debug, Default)]
pub struct PhysicsGem;

impl Gem for PhysicsGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        WorldGem.build(app);
        scene::add(app);
        app.init_resource::<Physics>().add_systems(
            FixedUpdate,
            (
                step::gather,
                joint::join,
                character::walk,
                step::advance,
                joint::tear,
            )
                .chain()
                .in_set(Simulate),
        );
    }
}

/// The code in the manual has to work.
#[cfg(doctest)]
mod manual {
    #[doc = include_str!("../../../../docs/manual/scripts.md")]
    struct Scripts;
    #[doc = include_str!("../../../../docs/manual/physics.md")]
    struct Physics;
}
