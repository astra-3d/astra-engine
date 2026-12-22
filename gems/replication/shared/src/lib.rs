//! Shows the entities of a server to its clients.
//!
//! The game names the components that travel, in code that server and client share:
//!
//! ```
//! use ae_gem_replication::{Replicate, Replicated, ReplicationGem};
//! use astra_engine::prelude::*;
//! use serde::{Deserialize, Serialize};
//!
//! #[derive(Component, Serialize, Deserialize)]
//! struct Health(u32);
//!
//! let mut app = App::new();
//! app.add_gem(ReplicationGem);
//! app.replicate::<Health>("game/health", 1);
//! // What server and client have to agree on.
//! let protocol = app.protocol(1);
//!
//! // On a server, clients see the entities that have this.
//! app.world_mut().spawn((Replicated, Transform::IDENTITY, Health(100)));
//! ```
//!
//! A world with a [`ServerLink`](ae_gem_net::ServerLink) sends, and one with a
//! [`ClientLink`](ae_gem_net::ClientLink) receives.
//!
//! # Network
//!
//! This gem replicates [`Transform`] with [`Sector`], and what the game names. It persists
//! nothing.
//!
//! Entities appear and disappear by message. What changes about them goes by datagram, with
//! the newest values, until the client says that it has them. So a lost datagram delays
//! something and never breaks anything, and a value that changes again is not sent twice.

mod client;
mod registry;
mod server;
mod wire;

use ae_gem_net::{ClientLink, ServerLink};
use astra_engine::prelude::*;
pub use client::Known;
pub use registry::Replicate;
pub use server::ServerSettings;

/// Shows entities with [`Replicated`] to clients.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReplicationGem;

/// The parts of a tick in which this gem works.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ReplicationSet {
    /// In [`FixedUpdate`]: takes in what has arrived. Rules run after it.
    Receive,
    /// In [`FixedLast`]: sends what has changed. It sees what ran before it.
    Send,
}

impl Gem for ReplicationGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn requires(&self, needs: &mut Requirements) {
        needs.gem::<WorldGem>();
    }

    fn build(&self, app: &mut App) {
        registry::set_up(app.world_mut());
        app.init_resource::<server::Server>()
            .init_resource::<ServerSettings>()
            .init_resource::<client::Client>()
            .init_resource::<Known>()
            .add_systems(
                FixedUpdate,
                (
                    server::receive.run_if(resource_exists::<ServerLink>),
                    client::receive.run_if(resource_exists::<ClientLink>),
                )
                    .in_set(ReplicationSet::Receive),
            )
            .add_systems(
                FixedLast,
                server::send
                    .run_if(resource_exists::<ServerLink>)
                    .after(astra_engine::world::Settle)
                    .in_set(ReplicationSet::Send),
            );
    }
}

/// On a server, clients see this entity. On a client, the entity comes from the server.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Replicated;

/// Names an entity in the same way on the server and on its clients. It is never used again.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NetId(pub(crate) u32);
