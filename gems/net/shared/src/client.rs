//! The side of a client.

use std::io::{Error, Result};
use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use astra_engine::prelude::*;
use bytes::Bytes;
use quinn::{Endpoint, VarInt};
use tokio::runtime::Runtime;
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::mpsc::{Receiver, Sender, channel};
use tokio::time::timeout;

use crate::frame::{self, Hello, MAX_TOKEN};
use crate::host::{MAX_FROM_SERVER, send_datagrams, send_messages, stamped};
use crate::line::Line;
use crate::rehearsal::Pretended;
use crate::transport::{config, reason};
use crate::{Congestion, PlayerId, Protocol, SendError, Traffic};

/// How a [`ClientLink`] finds its server.
#[derive(Clone, Debug)]
pub struct ClientConfig {
    /// Where the server is.
    pub address: SocketAddr,
    /// The name in the certificate of the server.
    pub name: String,
    /// The certificate of the server in DER. No other server is trusted.
    pub certificate: Vec<u8>,
    /// What the server has to agree on.
    pub protocol: Protocol,
    /// Says who the player is. The server decides what it looks like.
    pub token: Vec<u8>,
    /// How it sends when packets get lost.
    pub congestion: Congestion,
}

/// What happens to a connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClientEvent {
    /// The server has let the player in.
    Joined(PlayerId),
    /// The player is in another world of the server now. Everything that follows is about
    /// that one, and what was known about the last one does not count any more.
    Moved,
    /// The connection has ended or never began, and why. Nothing follows.
    Closed(String),
    /// A message, in the order in which the server sent them.
    Message(Bytes),
    /// A datagram.
    Datagram(Bytes),
}

/// How long to wait for the reason after the server has ended the stream.
const REASON: Duration = Duration::from_millis(250);

const GREETING: Duration = Duration::from_secs(10);
const WAITING: usize = 1024;

/// The connection to a server, as the world of a client sees it. Dropping it leaves the
/// server.
#[derive(Resource)]
pub struct ClientLink {
    events: Receiver<ClientEvent>,
    messages: Sender<Bytes>,
    datagrams: Sender<Bytes>,
    connection: Arc<OnceLock<Line>>,
    /// Counts the worlds, so that datagrams from the last one are recognised.
    epoch: u8,
}

/// One for all connections of a program, so that a load test does not start hundreds of
/// threads.
fn runtime() -> Result<&'static Runtime> {
    static RUNTIME: OnceLock<std::result::Result<Runtime, String>> = OnceLock::new();
    let start = || {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("network")
            .enable_all()
            .build()
            .map_err(|error| error.to_string())
    };
    RUNTIME
        .get_or_init(start)
        .as_ref()
        .map_err(|error| Error::other(error.clone()))
}

impl ClientLink {
    pub(crate) fn pretended(
        events: Receiver<ClientEvent>,
        messages: Sender<Bytes>,
        datagrams: Sender<Bytes>,
        line: Pretended,
    ) -> Self {
        Self {
            events,
            messages,
            datagrams,
            connection: Arc::new(OnceLock::from(Line::from(line))),
            epoch: 0,
        }
    }

    /// Begins to connect. [`receive`](Self::receive) says how it goes.
    ///
    /// # Errors
    ///
    /// If the certificate or the token cannot be used, or the system has no socket left.
    pub fn connect(settings: ClientConfig) -> Result<Self> {
        if settings.token.len() > MAX_TOKEN {
            return Err(Error::other("the token is too long"));
        }
        let mut roots = rustls::RootCertStore::empty();
        let certificate = settings.certificate.clone().into();
        roots.add(certificate).map_err(Error::other)?;
        let client = quinn::ClientConfig::with_root_certificates(Arc::new(roots));
        let mut client = client.map_err(Error::other)?;
        client.transport_config(config(settings.congestion));

        let runtime = runtime()?;
        let _inside = runtime.enter();
        let any: SocketAddr = if settings.address.is_ipv4() {
            ([0, 0, 0, 0], 0).into()
        } else {
            ([0; 16], 0).into()
        };
        let mut endpoint = Endpoint::client(any)?;
        endpoint.set_default_client_config(client);

        let (sender, events) = channel(WAITING);
        let (messages, message_queue) = channel(WAITING);
        let (datagrams, datagram_queue) = channel(16);
        let connection = Arc::new(OnceLock::new());
        let known = connection.clone();
        runtime.spawn(async move {
            let run = run(
                &endpoint,
                settings,
                &sender,
                &known,
                message_queue,
                datagram_queue,
            );
            let ended = match run.await {
                // What the server said about it is more use than what broke because of it.
                Err(error) => match known.get() {
                    Some(Line::Quic(connection)) if connection.close_reason().is_some() => {
                        reason(connection)
                    }
                    _ => error.to_string(),
                },
                Ok(()) => "closed".into(),
            };
            endpoint.close(VarInt::from_u32(0), b"");
            let _ = sender.send(ClientEvent::Closed(ended)).await;
            let _ = timeout(Duration::from_secs(1), endpoint.wait_idle()).await;
        });
        Ok(Self {
            events,
            messages,
            datagrams,
            connection,
            epoch: 0,
        })
    }

    /// The next thing that happened, or none until the next tick.
    pub fn receive(&mut self) -> Option<ClientEvent> {
        loop {
            match self.events.try_recv().ok()? {
                // The mark between two worlds.
                ClientEvent::Message(bytes) if bytes.is_empty() => {
                    self.epoch = self.epoch.wrapping_add(1);
                    // The server ignores messages for the last world until this arrives.
                    let _ = self.push(bytes);
                    return Some(ClientEvent::Moved);
                }
                ClientEvent::Datagram(bytes) => {
                    if bytes.first() == Some(&self.epoch) {
                        return Some(ClientEvent::Datagram(bytes.slice(1..)));
                    }
                }
                event => return Some(event),
            }
        }
    }

    /// Sends a message. Before the server has let the player in, it waits.
    ///
    /// # Errors
    ///
    /// If the message is empty, or the connection is closed or does not keep up.
    pub fn send(&self, message: Bytes) -> std::result::Result<(), SendError> {
        if message.is_empty() {
            return Err(SendError::Empty);
        }
        self.push(message)
    }

    fn push(&self, message: Bytes) -> std::result::Result<(), SendError> {
        self.messages
            .try_send(message)
            .map_err(|error| match error {
                TrySendError::Closed(_) => SendError::Closed,
                TrySendError::Full(_) => {
                    if let Some(connection) = self.connection.get() {
                        connection.close("the server does not keep up");
                    }
                    SendError::Full
                }
            })
    }

    /// Sends a datagram.
    ///
    /// # Errors
    ///
    /// If it is too large, or the connection is not open or does not keep up. It can get lost
    /// without an error.
    pub fn send_datagram(&self, datagram: &[u8]) -> std::result::Result<(), SendError> {
        let connection = self.connection.get().ok_or(SendError::Closed)?;
        if connection
            .max_datagram()
            .is_none_or(|max| datagram.len() + 1 > max)
        {
            return Err(SendError::TooLarge);
        }
        self.datagrams
            .try_send(stamped(self.epoch, datagram))
            .map_err(|error| match error {
                TrySendError::Closed(_) => SendError::Closed,
                TrySendError::Full(_) => SendError::Full,
            })
    }

    /// Everything that has arrived from the server, with what QUIC adds but without the
    /// headers of IP and UDP. None before it is connected.
    pub fn received(&self) -> Option<Traffic> {
        self.connection.get().map(Line::received)
    }

    /// The time for a packet to go to the server and back. None before it is connected.
    pub fn round_trip(&self) -> Option<Duration> {
        self.connection.get().map(Line::round_trip)
    }
}

async fn run(
    endpoint: &Endpoint,
    settings: ClientConfig,
    events: &Sender<ClientEvent>,
    known: &OnceLock<Line>,
    messages: Receiver<Bytes>,
    datagrams: Receiver<Bytes>,
) -> Result<()> {
    let late = |_| Error::other("the server does not answer");
    let connecting = endpoint.connect(settings.address, &settings.name);
    let connection = timeout(GREETING, connecting.map_err(Error::other)?);
    let connection = connection.await.map_err(late)??;
    let (mut send, mut receive) = connection.open_bi().await?;
    let hello = Hello {
        protocol: settings.protocol,
        token: settings.token,
    };
    frame::write(&mut send, hello.encode()).await?;
    let answer = timeout(GREETING, frame::read_answer(&mut receive)).await;
    let answer = match answer.map_err(late)? {
        Ok(answer) => answer,
        Err(error) => {
            // The server may have said why it closed.
            let closed = connection.close_reason().is_some();
            return Err(if closed {
                Error::other(reason(&connection))
            } else {
                error
            });
        }
    };
    let player = answer.map_err(Error::other)?;
    let _ = known.set(connection.clone().into());
    let gone = |_| Error::other("closed");
    events
        .send(ClientEvent::Joined(player))
        .await
        .map_err(gone)?;

    let receive_messages = async {
        loop {
            let message = frame::read(&mut receive, MAX_FROM_SERVER).await?;
            events
                .send(ClientEvent::Message(message))
                .await
                .map_err(gone)?;
        }
    };
    let receive_datagrams = async {
        loop {
            let datagram = connection.read_datagram().await?;
            // When the world is behind, newer ones will follow.
            let _ = events.try_send(ClientEvent::Datagram(datagram));
        }
    };
    let ended = tokio::select! {
        ended = receive_messages => ended,
        ended = receive_datagrams => ended,
        ended = send_messages(send, messages) => ended,
        () = send_datagrams(&connection, datagrams) => Ok(()),
    };
    // When the server closes, its stream may end just before the reason arrives.
    let is_stream = |error: &Error| {
        let inner = error.get_ref();
        inner.is_some_and(|inner| inner.is::<quinn::ReadExactError>())
    };
    if ended.as_ref().is_err_and(is_stream) {
        let _ = timeout(REASON, connection.closed()).await;
    }
    ended
}
