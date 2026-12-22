//! What links need from a connection, real or pretended.

use std::time::Duration;

use quinn::{Connection, VarInt};

use crate::rehearsal::{Pretended, Traffic};

#[derive(Clone, Debug)]
pub enum Line {
    Quic(Connection),
    Pretended(Pretended),
}

impl From<Connection> for Line {
    fn from(connection: Connection) -> Self {
        Self::Quic(connection)
    }
}

impl From<Pretended> for Line {
    fn from(connection: Pretended) -> Self {
        Self::Pretended(connection)
    }
}

impl Line {
    /// Ends it at once. The other side gets to know why.
    pub fn close(&self, reason: &str) {
        match self {
            Self::Quic(connection) => connection.close(VarInt::from_u32(1), reason.as_bytes()),
            Self::Pretended(connection) => connection.close(reason),
        }
    }

    pub fn max_datagram(&self) -> Option<usize> {
        match self {
            Self::Quic(connection) => connection.max_datagram_size(),
            Self::Pretended(_) => Some(Pretended::MAX_DATAGRAM),
        }
    }

    pub fn received(&self) -> Traffic {
        match self {
            Self::Quic(connection) => {
                let received = connection.stats().udp_rx;
                Traffic {
                    count: received.datagrams,
                    bytes: received.bytes,
                }
            }
            // `Rehearsal` counts for all of them.
            Self::Pretended(_) => Traffic::default(),
        }
    }

    pub fn round_trip(&self) -> Duration {
        match self {
            Self::Quic(connection) => connection.rtt(),
            Self::Pretended(connection) => connection.round_trip(),
        }
    }
}
