//! Lets scripts send characters somewhere, with [`ae_gem_navigation`].
//!
//! ```
//! use ae_gem_navigation_client::Travels;
//! use astra_engine_client::prelude::*;
//!
//! script! {
//!     /// Hunts the player, round every corner.
//!     pub struct Hunter {
//!         /// How fast it runs.
//!         speed: f32 = 3.5,
//!     }
//! }
//!
//! impl Script for Hunter {
//!     fn start(&mut self, me: &mut Me) {
//!         if let Some(player) = me.find("Player") {
//!             me.go_after(player, self.speed);
//!         }
//!     }
//! }
//! ```
//!
//! # Network
//!
//! Nothing replicates or persists. See [`ae_gem_navigation`].

pub use ae_gem_navigation::*;
use ae_gem_physics_client::PhysicsClientGem;
use astra_engine_client::prelude::*;
use astra_engine_client::script::Scripts;

/// [`NavigationGem`], for scripts. It takes its place.
#[derive(Clone, Copy, Debug, Default)]
pub struct NavigationClientGem;

impl Gem for NavigationClientGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn requires(&self, needs: &mut Requirements) {
        needs.gem::<PhysicsClientGem>();
    }

    fn build(&self, app: &mut App) {
        NavigationGem.build(app);
        app.configure_sets(FixedUpdate, Navigate.after(Scripts));
    }
}

/// Finding ways, for [`Me`]. It works on objects with a character.
pub trait Travels {
    /// Walks to a place, round everything that is in the way, at a speed in m/s. It goes on by
    /// itself, so once is enough.
    fn go_to(&mut self, place: Vec3, speed: f32);
    /// Walks after another object, wherever that goes, until it is 1 m away. When the other one
    /// goes on, so does this one.
    fn go_after(&mut self, other: Entity, speed: f32);
    /// Stops, and forgets where it wanted to go.
    fn stop_going(&mut self);
    /// Whether it is where it was sent. For somebody who hunts: whether it is near enough.
    fn has_arrived(&self) -> bool;
    /// How it goes on. Nothing if it was not sent anywhere.
    fn going(&self) -> Option<Going>;
}

fn send(me: &mut Me<'_>, trip: Trip) {
    match me.get_mut::<Trip>() {
        // Many scripts say it again in every tick.
        Some(mut now) => _ = now.set_if_neq(trip),
        None => me.insert(trip),
    }
}

impl Travels for Me<'_> {
    fn go_to(&mut self, place: Vec3, speed: f32) {
        send(self, Trip::to(Position::default() + place, speed));
    }

    fn go_after(&mut self, other: Entity, speed: f32) {
        send(self, Trip::after(other, speed));
    }

    fn stop_going(&mut self) {
        let entity = self.entity();
        if let Ok(mut entity) = self.world().get_entity_mut(entity) {
            entity.remove::<Trip>();
        }
    }

    fn has_arrived(&self) -> bool {
        self.going() == Some(Going::There)
    }

    fn going(&self) -> Option<Going> {
        let trip = self.get::<Trip>()?;
        // A new trip has not begun yet.
        let way = self.get::<Way>().filter(|way| way.is_for(trip));
        Some(way.map_or(Going::Looking, Way::going))
    }
}

/// The code in the manual has to work.
#[cfg(doctest)]
mod manual {
    #[doc = include_str!("../../../../docs/manual/navigation.md")]
    struct Navigation;
}
