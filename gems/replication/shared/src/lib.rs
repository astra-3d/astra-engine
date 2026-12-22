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
//! // On a server, clients see the entities that have this, if they are near their viewpoint.
//! app.world_mut().spawn((Replicated, Transform::IDENTITY, Health(100)));
//! ```
//!
//! A world with a [`ServerLink`](ae_gem_net::ServerLink) sends, and one with a
//! [`ClientLink`](ae_gem_net::ClientLink) receives.
//!
//! Each client is an entity with a [`Player`] on the server. The game gives it a
//! [`Viewpoint`], and moves that with the camera or the character:
//!
//! ```
//! # use ae_gem_replication::{Player, Viewpoint};
//! # use astra_engine::prelude::*;
//! # use astra_engine::world::Position;
//! fn welcome(new: Query<Entity, Added<Player>>, mut commands: Commands) {
//!     for player in &new {
//!         commands.entity(player).insert(Viewpoint {
//!             position: Position::new(Sector::ORIGIN, Vec3::ZERO),
//!             radius: 500.0,
//!         });
//!     }
//! }
//! ```
//!
//! [`Audience`] hides an entity from players who may not know of it. [`Rules`] do the same for
//! a single component: what a character carries is only for its [`Owner`].
//!
//! Players send commands, and rules on the server decide what becomes of them:
//!
//! ```
//! # use ae_gem_replication::{FromPlayer, NetId, Player, Replicate, ReplicationGem};
//! # use ae_gem_replication::{ReplicationSet, Sight, ToServer};
//! # use astra_engine::prelude::*;
//! # use serde::{Deserialize, Serialize};
//! #[derive(Serialize, Deserialize)]
//! struct Stop(NetId);
//!
//! #[derive(Component)]
//! struct Owner(ae_gem_net::PlayerId);
//!
//! fn stop(mut orders: MessageReader<FromPlayer<Stop>>, sight: Sight, owners: Query<&Owner>) {
//!     for order in orders.read() {
//!         let Some(unit) = sight.entity(order.client, order.command.0) else {
//!             continue;
//!         };
//!         if owners.get(unit).is_ok_and(|owner| owner.0 == order.id) {
//!             // It is theirs, so it stops.
//!         }
//!     }
//! }
//!
//! # let mut app = App::new();
//! # app.add_gem(WorldGem).add_gem(ReplicationGem);
//! // At most ten per second from each player.
//! app.command::<Stop>("game/stop", 1, 10);
//! app.add_systems(FixedUpdate, stop.after(ReplicationSet::Receive));
//! # app.run_ticks(1)?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A player moves a character directly with a [`Drive`]: it reacts at once, and the server
//! still decides.
//!
//! A [`Preset`] sets the tick rate and the budget for a type of game.
//!
//! # Network
//!
//! This gem replicates [`Transform`] with [`Sector`], and what the game names. It persists
//! nothing.
//!
//! Entities appear and disappear by message. What changes about them goes by datagram, with
//! the newest values, until the client says that it has them. So a lost datagram delays
//! something and never breaks anything, and a value that changes again is not sent twice.
//!
//! Each client gets a budget of bytes. When there is more to say, what is near and what has
//! waited long goes first.

mod client;
mod drive;
mod grid;
mod message;
mod preset;
mod registry;
mod server;
mod track;
mod viewer;
mod wire;

use ae_gem_net::{ClientLink, ServerLink};
use astra_engine::prelude::*;
pub use client::Known;
pub use drive::{Body, Drive, Driven, DrivenBy, Pilot};
pub use message::{FromPlayer, FromServer, ToPlayers, ToServer};
pub use preset::{Preset, Presets};
pub use registry::{Replicate, Rules, To};
use serde::{Deserialize, Serialize};
pub use server::{
    Allies, Audience, Groups, Importance, Owner, Player, ServerSettings, Sight, Viewpoint,
};
pub use track::ClientSettings;

/// Shows entities with [`Replicated`] to clients.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReplicationGem;

/// The parts of a tick in which this gem works.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ReplicationSet {
    /// In [`FixedUpdate`]: takes in what has arrived. Rules run after it.
    Receive,
    /// In [`FixedUpdate`], after it: moves what players [`Drive`].
    Drive,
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
            .init_resource::<ClientSettings>()
            .init_resource::<ToServer>()
            .init_resource::<ToPlayers>()
            .add_systems(
                FixedUpdate,
                (
                    server::receive.run_if(resource_exists::<ServerLink>),
                    (client::receive, track::follow)
                        .chain()
                        .run_if(resource_exists::<ClientLink>),
                )
                    .in_set(ReplicationSet::Receive),
            )
            .add_systems(
                FixedLast,
                (
                    server::send
                        .run_if(resource_exists::<ServerLink>)
                        .after(astra_engine::world::Settle),
                    message::send_commands,
                    client::confirm.run_if(resource_exists::<ClientLink>),
                )
                    .in_set(ReplicationSet::Send),
            );
    }
}

/// On a server, clients see this entity. On a client, the entity comes from the server.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Replicated;

/// Names an entity in the same way on the server and on its clients. It is never used again.
/// Commands and events can contain it: use [`Sight`] on the server and [`Known`] on a client.
#[derive(
    Component, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
pub struct NetId(pub(crate) u32);
