//! How QUIC is set up.

use std::io::{Error, Result};
use std::sync::Arc;
use std::time::Duration;

use quinn::congestion::{BbrConfig, CubicConfig};
use quinn::{IdleTimeout, TransportConfig, VarInt};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

use crate::steady::SteadyConfig;

/// How fast a connection sends when packets get lost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Congestion {
    /// Like [`Cubic`](Self::Cubic), but never slower than a game needs. The budget of the
    /// game says how much is sent.
    #[default]
    Steady,
    /// The usual way in the internet. It takes every loss for a full line and slows down, so
    /// state arrives late on lines that lose packets.
    Cubic,
    /// Goes by the measured speed of the line. It is steady when packets get lost, but quinn
    /// calls its version experimental.
    Bbr,
}

/// What a client recognises a server by.
#[derive(Debug)]
pub struct Certificate {
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
}

impl Clone for Certificate {
    fn clone(&self) -> Self {
        Self {
            chain: self.chain.clone(),
            key: self.key.clone_key(),
        }
    }
}

impl Certificate {
    /// Makes a new one, for development and for servers whose clients get a copy of it.
    ///
    /// # Errors
    ///
    /// If `name` cannot be the name of a server.
    pub fn self_signed(name: &str) -> Result<Self> {
        let made = rcgen::generate_simple_self_signed([name.to_owned()]).map_err(Error::other)?;
        let key = PrivatePkcs8KeyDer::from(made.signing_key.serialize_der());
        Ok(Self {
            chain: vec![made.cert.der().clone()],
            key: key.into(),
        })
    }

    /// Uses a certificate in DER, and its private key in PKCS 8.
    pub fn from_der(certificate: Vec<u8>, key: Vec<u8>) -> Self {
        Self {
            chain: vec![certificate.into()],
            key: PrivatePkcs8KeyDer::from(key).into(),
        }
    }

    /// The public part, which clients need.
    pub fn der(&self) -> &[u8] {
        &self.chain[0]
    }

    pub(crate) fn into_server(self) -> Result<quinn::ServerConfig> {
        quinn::ServerConfig::with_single_cert(self.chain, self.key).map_err(Error::other)
    }
}

/// Datagrams that wait in a connection. quinn would keep a megabyte, which is many seconds
/// of state that nobody needs any more.
const WAITING_DATAGRAMS: usize = 8 * 1024;

/// Bytes of messages under way. More are only sent when the other side has read some.
const WINDOW: u32 = 256 * 1024;

pub fn config(congestion: Congestion) -> Arc<TransportConfig> {
    let mut config = TransportConfig::default();
    config
        .datagram_send_buffer_size(WAITING_DATAGRAMS)
        .datagram_receive_buffer_size(Some(64 * 1024))
        .stream_receive_window(VarInt::from_u32(WINDOW))
        .receive_window(VarInt::from_u32(WINDOW))
        // One stream is all there is.
        .max_concurrent_bidi_streams(VarInt::from_u32(1))
        .max_concurrent_uni_streams(VarInt::from_u32(0))
        // Until it is measured. A packet that gets lost while connecting is sent again after
        // three times this, and not after a second as usual.
        .initial_rtt(Duration::from_millis(100))
        .max_idle_timeout(Some(IdleTimeout::from(VarInt::from_u32(10_000))))
        .keep_alive_interval(Some(Duration::from_secs(3)));
    match congestion {
        Congestion::Steady => {
            config.congestion_controller_factory(Arc::new(SteadyConfig::default()));
        }
        Congestion::Cubic => {
            config.congestion_controller_factory(Arc::new(CubicConfig::default()));
        }
        Congestion::Bbr => {
            config.congestion_controller_factory(Arc::new(BbrConfig::default()));
        }
    }
    Arc::new(config)
}

/// The reason a connection has ended, in words.
pub fn reason(connection: &quinn::Connection) -> String {
    use quinn::ConnectionError::{ApplicationClosed, LocallyClosed, TimedOut};
    match connection.close_reason() {
        Some(ApplicationClosed(close)) if !close.reason.is_empty() => {
            String::from_utf8_lossy(&close.reason).into_owned()
        }
        Some(ApplicationClosed(_) | LocallyClosed) | None => "closed".into(),
        Some(TimedOut) => "nothing arrived for too long".into(),
        Some(other) => other.to_string(),
    }
}
