//! Connections between clients and a server over QUIC.
//!
//! A [`Host`] accepts clients and runs on threads of its own. The world of a server has a
//! [`ServerLink`] to it, and the world of a client has a [`ClientLink`]. Both are queues:
//! nothing in a tick waits for the network.
//!
//! There are two ways to send:
//!
//! - **Messages** arrive once and in order. Use them for commands and events.
//! - **Datagrams** can get lost or overtake each other, but never wait for others. Use them
//!   for state that the next one replaces.
//!
//! ```no_run
//! use ae_gem_net::{Certificate, ClientConfig, ClientLink, Host, HostConfig, PlayerId, Protocol};
//!
//! let protocol = Protocol { version: 1, types: 0 };
//! let certificate = Certificate::self_signed("localhost")?;
//! let mut config = HostConfig::new("0.0.0.0:7777".parse()?, certificate.clone(), protocol);
//! config.check = Box::new(|token| match token {
//!     b"secret" => Ok(PlayerId(1)),
//!     _ => Err("unknown token".into()),
//! });
//! let (host, server_link) = Host::start(config)?;
//!
//! let client_link = ClientLink::connect(ClientConfig {
//!     address: "127.0.0.1:7777".parse()?,
//!     name: "localhost".into(),
//!     certificate: certificate.der().to_vec(),
//!     protocol,
//!     token: b"secret".to_vec(),
//!     congestion: Default::default(),
//! })?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`Worlds`] runs several worlds behind one [`Host`]: channels of a town, rooms, dungeons.
//!
//! A [`Rehearsal`] connects the same links without a network, for tests.
//!
//! # Network
//!
//! This is the network. It replicates nothing by itself and persists nothing.

mod client;
mod frame;
mod host;
mod line;
mod rehearsal;
mod steady;
mod stop;
mod transport;
mod worlds;

pub use bytes::Bytes;
pub use client::{ClientConfig, ClientEvent, ClientLink};
pub use host::{Host, HostConfig, Limits, ServerEvent, ServerLink};
pub use rehearsal::{Conditions, Rehearsal, Traffic};
pub use stop::{StopGem, StopSignal};
pub use transport::{Certificate, Congestion};
pub use worlds::{OpenError, WorldId, WorldStatus, Worlds};

/// What both sides have to agree on. Others are refused, and told why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Protocol {
    /// Raised by a game when old clients can no longer play.
    pub version: u32,
    /// A hash of the types that are sent.
    pub types: u64,
}

/// A player, as the game knows them. The same person has the same one in every session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlayerId(pub u64);

/// One connection. It is never used again after the client has left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ClientId(pub(crate) u64);

impl ClientId {
    /// For logs, and to recognise it later.
    pub fn number(self) -> u64 {
        self.0
    }
}

/// Why something was not sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendError {
    /// The connection is closed.
    Closed,
    /// It is larger than what can be sent in this way.
    TooLarge,
    /// A message needs at least one byte.
    Empty,
    /// The other side does not keep up. A datagram is gone, and after a message the
    /// connection is closed, because messages must not get lost.
    Full,
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Closed => "the connection is closed",
            Self::TooLarge => "too large to send",
            Self::Empty => "a message without bytes",
            Self::Full => "the other side does not keep up",
        })
    }
}

impl std::error::Error for SendError {}
