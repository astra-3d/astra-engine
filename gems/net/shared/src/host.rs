//! The side of the server.

use std::collections::HashMap;
use std::io::{Error, Result};
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use astra_engine::prelude::*;
use bytes::Bytes;
use quinn::{Connection, Endpoint, Incoming, VarInt};
use tokio::runtime::Runtime;
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::mpsc::{Receiver, Sender, channel};
use tokio::time::{Instant, timeout};

use crate::frame::{self, Answer, Hello};
use crate::line::Line;
use crate::transport::{config, reason};
use crate::worlds::{Hub, Request};
use crate::{
    Certificate, ClientId, Congestion, PlayerId, Protocol, SendError, WorldId, WorldStatus,
};

/// What a client may do before it is disconnected.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// How many can be connected at once. Others are refused.
    pub clients: usize,
    /// Bytes in one message from a client.
    pub message_bytes: usize,
    /// Messages from one client per second, on average over a few seconds.
    pub messages_per_second: u32,
    /// Datagrams from one client per second. Any more are ignored, so it has to be more than
    /// the ticks per second, for each of which replication sends one.
    pub datagrams_per_second: u32,
    /// The time to say who they are.
    pub greeting: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            clients: 1_000,
            message_bytes: 16 * 1024,
            messages_per_second: 100,
            datagrams_per_second: 250,
            greeting: Duration::from_secs(10),
        }
    }
}

/// Decides from its token who a client is, or says why it cannot play. Runs on a thread of
/// the network and may take its time, for example to ask a database.
pub type Check = Box<dyn Fn(&[u8]) -> std::result::Result<PlayerId, String> + Send + Sync>;

/// How a [`Host`] is set up.
pub struct HostConfig {
    /// Where it listens. Port 0 takes any that is free.
    pub address: SocketAddr,
    /// What clients recognise it by.
    pub certificate: Certificate,
    /// What clients have to agree on.
    pub protocol: Protocol,
    /// Who is let in. Nobody, unless this is changed.
    pub check: Check,
    /// What clients may do.
    pub limits: Limits,
    /// How it sends when packets get lost.
    pub congestion: Congestion,
}

impl HostConfig {
    /// The usual limits, and nobody is let in: set [`check`](Self::check).
    pub fn new(address: SocketAddr, certificate: Certificate, protocol: Protocol) -> Self {
        Self {
            address,
            certificate,
            protocol,
            check: Box::new(|_| Err("this server lets nobody in".into())),
            limits: Limits::default(),
            congestion: Congestion::default(),
        }
    }
}

/// Accepts clients, on threads of its own. Dropping it disconnects everyone.
#[derive(Debug)]
pub struct Host {
    endpoint: Endpoint,
    address: SocketAddr,
    /// Taken when it is dropped.
    runtime: Option<Runtime>,
}

/// What happens to the clients of a server.
#[derive(Debug)]
pub enum ServerEvent {
    /// A client is connected, or comes from another world. The bytes are what the player
    /// brings along: see [`ServerLink::hand_over`]. Newcomers have none.
    Joined(ClientId, PlayerId, Bytes),
    /// A client is gone, and why. A world of [`Worlds`](crate::Worlds) gives what the player
    /// has to [`ServerLink::hand_over`], and gets it back if they return in time.
    Left(ClientId, String),
    /// There is a place for the client in the world that it was sent to. When all that it has
    /// said until now is dealt with, [`ServerLink::hand_over`] lets it go. True if it goes
    /// with [`ServerLink::cross`].
    Leaving(ClientId, bool),
    /// The client cannot go to this world, which is full or closed, and stays.
    Refused(ClientId, WorldId),
    /// A message, in the order in which the client sent them.
    Message(ClientId, Bytes),
    /// A datagram.
    Datagram(ClientId, Bytes),
}

pub(crate) enum Event {
    Joined(ClientId, PlayerId, Outbox, Bytes),
    Other(ServerEvent),
}

/// Messages that wait for a client. When there are more, it does not keep up.
const WAITING_MESSAGES: usize = 1024;
const WAITING_DATAGRAMS: usize = 16;
/// Events that wait for the next tick.
pub(crate) const WAITING_EVENTS: usize = 16 * 1024;

#[derive(Clone, Debug)]
pub(crate) struct Outbox {
    pub messages: Sender<Bytes>,
    pub datagrams: Sender<Bytes>,
    pub connection: Line,
    /// Counts the worlds in which the client was.
    pub epoch: u8,
}

/// Marks a datagram with the world that it is about.
pub(crate) fn stamped(epoch: u8, datagram: &[u8]) -> Bytes {
    let mut bytes = Vec::with_capacity(datagram.len() + 1);
    bytes.push(epoch);
    bytes.extend_from_slice(datagram);
    bytes.into()
}

/// The clients of a server, as its world sees them.
#[derive(Resource)]
pub struct ServerLink {
    events: Receiver<Event>,
    clients: HashMap<ClientId, (PlayerId, Outbox)>,
    players: HashMap<PlayerId, ClientId>,
    /// Joined, but the player's old connection had to leave first.
    next: Option<ServerEvent>,
    hub: Option<Hub>,
    /// The same for all worlds of a hub.
    pub(crate) time: Duration,
}

struct Shared {
    protocol: Protocol,
    check: Check,
    limits: Limits,
    events: Sender<Event>,
    count: AtomicUsize,
    next: AtomicU64,
}

impl Host {
    /// Starts to accept clients.
    ///
    /// # Errors
    ///
    /// If the address is taken, or the certificate and its key do not fit.
    pub fn start(settings: HostConfig) -> Result<(Self, ServerLink)> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("network")
            .enable_all()
            .build()?;
        let mut server = settings.certificate.into_server()?;
        server.transport_config(config(settings.congestion));
        let endpoint = {
            let _inside = runtime.enter();
            Endpoint::server(server, settings.address)?
        };
        let (sender, events) = channel(WAITING_EVENTS);
        let shared = Arc::new(Shared {
            protocol: settings.protocol,
            check: settings.check,
            limits: settings.limits,
            events: sender,
            count: AtomicUsize::new(0),
            next: AtomicU64::new(1),
        });
        runtime.spawn(accept(endpoint.clone(), shared));
        let host = Self {
            address: endpoint.local_addr()?,
            endpoint,
            runtime: Some(runtime),
        };
        Ok((host, ServerLink::new(events)))
    }

    /// Where it listens.
    pub fn address(&self) -> SocketAddr {
        self.address
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.endpoint
            .close(VarInt::from_u32(0), b"the server has stopped");
        if let Some(runtime) = self.runtime.take() {
            // The time to tell the clients.
            let told =
                async { timeout(Duration::from_millis(500), self.endpoint.wait_idle()).await };
            // Not inside of another runtime, where blocking would panic.
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    let _ = runtime.block_on(told);
                });
            });
            runtime.shutdown_background();
        }
    }
}

async fn accept(endpoint: Endpoint, shared: Arc<Shared>) {
    while let Some(incoming) = endpoint.accept().await {
        // Those who only pretend to be at their address cost nothing yet.
        if !incoming.remote_address_validated() && incoming.may_retry() {
            let _ = incoming.retry();
            continue;
        }
        tokio::spawn(serve(incoming, shared.clone()));
    }
}

/// Counts a client for as long as it exists.
struct Place(Arc<Shared>);

impl Drop for Place {
    fn drop(&mut self) {
        self.0.count.fetch_sub(1, Ordering::Relaxed);
    }
}

async fn serve(incoming: Incoming, shared: Arc<Shared>) {
    let _place = Place(shared.clone());
    let is_full = shared.count.fetch_add(1, Ordering::Relaxed) >= shared.limits.clients;
    let Ok(Ok(connection)) = timeout(shared.limits.greeting, incoming).await else {
        return;
    };
    let greeted = timeout(shared.limits.greeting, greet(&connection, &shared, is_full)).await;
    let (player, streams) = match greeted {
        Ok(Ok(greeted)) => greeted,
        Ok(Err(error)) => {
            return connection.close(VarInt::from_u32(1), error.to_string().as_bytes());
        }
        Err(_) => return connection.close(VarInt::from_u32(1), b"no greeting arrived"),
    };
    let client = ClientId(shared.next.fetch_add(1, Ordering::Relaxed));
    let (messages, message_queue) = channel(WAITING_MESSAGES);
    let (datagrams, datagram_queue) = channel(WAITING_DATAGRAMS);
    let outbox = Outbox {
        messages,
        datagrams,
        connection: connection.clone().into(),
        epoch: 0,
    };
    if shared
        .events
        .send(Event::Joined(client, player, outbox, Bytes::new()))
        .await
        .is_err()
    {
        return connection.close(VarInt::from_u32(0), b"the server has stopped");
    }
    let (send, receive) = streams;
    // Whichever ends first, ends the others.
    let ended = tokio::select! {
        ended = receive_messages(receive, client, &shared) => ended,
        ended = receive_datagrams(&connection, client, &shared) => ended,
        ended = send_messages(send, message_queue) => ended,
        () = send_datagrams(&connection, datagram_queue) => Ok(()),
    };
    // Closed by now, unless it ended because of what this side found.
    let reason = match (connection.close_reason(), ended) {
        (None, Err(error)) => error.to_string(),
        _ => reason(&connection),
    };
    connection.close(VarInt::from_u32(1), reason.as_bytes());
    let left = ServerEvent::Left(client, reason);
    let _ = shared.events.send(Event::Other(left)).await;
}

type Streams = (quinn::SendStream, quinn::RecvStream);

async fn greet(
    connection: &Connection,
    shared: &Arc<Shared>,
    is_full: bool,
) -> Result<(PlayerId, Streams)> {
    let (mut send, mut receive) = connection.accept_bi().await?;
    let Hello { protocol, token } = Hello::read(&mut receive).await?;
    let answer: Answer = if protocol.version != shared.protocol.version {
        Err(format!(
            "the server has version {} and this client has version {}",
            shared.protocol.version, protocol.version
        ))
    } else if protocol.types != shared.protocol.types {
        Err("the server and this client were built from different types".into())
    } else if is_full {
        Err("the server is full".into())
    } else {
        // It may block, and the other clients should not wait for it.
        let shared = shared.clone();
        let check = tokio::task::spawn_blocking(move || (shared.check)(&token));
        check
            .await
            .unwrap_or_else(|_| Err("the server could not check the token".into()))
    };
    frame::write(&mut send, frame::encode_answer(&answer)).await?;
    match answer {
        Ok(player) => Ok((player, (send, receive))),
        Err(reason) => {
            // The client closes when it has read the answer.
            let _ = timeout(Duration::from_secs(1), connection.closed()).await;
            Err(Error::other(reason))
        }
    }
}

/// Allows so many per second, and a few seconds' worth at once.
struct Rate {
    per_second: f32,
    left: f32,
    last: Instant,
}

impl Rate {
    const SECONDS: f32 = 3.0;

    fn new(per_second: u32) -> Self {
        let per_second = per_second as f32;
        Self {
            per_second,
            left: per_second * Self::SECONDS,
            last: Instant::now(),
        }
    }

    fn take(&mut self) -> bool {
        let now = Instant::now();
        let more = (now - self.last).as_secs_f32() * self.per_second;
        self.left = (self.left + more).min(self.per_second * Self::SECONDS);
        self.last = now;
        let is_allowed = self.left >= 1.0;
        self.left -= f32::from(u8::from(is_allowed));
        is_allowed
    }
}

fn stopped() -> Error {
    Error::other("the server has stopped")
}

async fn receive_messages(
    mut stream: quinn::RecvStream,
    client: ClientId,
    shared: &Shared,
) -> Result<()> {
    let mut rate = Rate::new(shared.limits.messages_per_second);
    loop {
        let message = frame::read(&mut stream, shared.limits.message_bytes).await?;
        if !rate.take() {
            return Err(Error::other("too many messages"));
        }
        let event = Event::Other(ServerEvent::Message(client, message));
        // When the world is behind, this waits, and QUIC lets the client wait in turn.
        shared.events.send(event).await.map_err(|_| stopped())?;
    }
}

async fn receive_datagrams(
    connection: &Connection,
    client: ClientId,
    shared: &Shared,
) -> Result<()> {
    let mut rate = Rate::new(shared.limits.datagrams_per_second);
    loop {
        let datagram = connection.read_datagram().await?;
        if rate.take() {
            let event = Event::Other(ServerEvent::Datagram(client, datagram));
            if let Err(TrySendError::Closed(_)) = shared.events.try_send(event) {
                return Err(stopped());
            }
        }
    }
}

pub(crate) async fn send_messages(
    mut stream: quinn::SendStream,
    mut queue: Receiver<Bytes>,
) -> Result<()> {
    while let Some(message) = queue.recv().await {
        frame::write(&mut stream, message).await?;
    }
    // Nobody can send any more. What is under way still arrives.
    let _ = stream.finish();
    let _ = timeout(Duration::from_secs(1), stream.stopped()).await;
    Ok(())
}

pub(crate) async fn send_datagrams(connection: &Connection, mut queue: Receiver<Bytes>) {
    while let Some(datagram) = queue.recv().await {
        // Full or too large for the path of today: the next one replaces it.
        let _ = connection.send_datagram(datagram);
    }
    // The messages decide when the connection ends.
    std::future::pending::<()>().await;
}

/// Messages from a server can be larger than those of clients, which are not trusted.
pub(crate) const MAX_FROM_SERVER: usize = 1 << 20;

impl ServerLink {
    pub(crate) fn new(events: Receiver<Event>) -> Self {
        Self {
            events,
            clients: HashMap::new(),
            players: HashMap::new(),
            next: None,
            hub: None,
            time: Duration::ZERO,
        }
    }

    /// The next thing that happened, or none until the next tick.
    ///
    /// A player has one connection at a time. A second one ends the first, and
    /// [`ServerEvent::Left`] for that comes before [`ServerEvent::Joined`] for the new one.
    pub fn receive(&mut self) -> Option<ServerEvent> {
        loop {
            match self.receive_marked()? {
                // The mark between two worlds, of which there is only one here.
                ServerEvent::Message(_, bytes) if bytes.is_empty() => {}
                ServerEvent::Datagram(client, bytes) => {
                    let epoch = self.outbox(client).map(|outbox| outbox.epoch);
                    // About another world.
                    if epoch.is_some() && bytes.first().copied() == epoch {
                        return Some(ServerEvent::Datagram(client, bytes.slice(1..)));
                    }
                }
                event => {
                    if let (Some(hub), ServerEvent::Joined(client, ..)) = (&self.hub, &event) {
                        hub.ask(Request::Accepted(*client));
                    }
                    return Some(event);
                }
            }
        }
    }

    /// Like [`receive`](Self::receive), with all marks.
    pub(crate) fn receive_marked(&mut self) -> Option<ServerEvent> {
        if let Some(event) = self.next.take() {
            return Some(event);
        }
        loop {
            match self.events.try_recv().ok()? {
                Event::Joined(client, player, outbox, luggage) => {
                    self.clients.insert(client, (player, outbox));
                    let joined = ServerEvent::Joined(client, player, luggage);
                    let Some(old) = self.players.insert(player, client) else {
                        return Some(joined);
                    };
                    let reason = "the player has connected again";
                    self.disconnect(old, reason);
                    self.clients.remove(&old);
                    self.next = Some(joined);
                    return Some(ServerEvent::Left(old, reason.into()));
                }
                Event::Other(event) => {
                    let (ServerEvent::Joined(client, ..)
                    | ServerEvent::Left(client, _)
                    | ServerEvent::Leaving(client, _)
                    | ServerEvent::Refused(client, _)
                    | ServerEvent::Message(client, _)
                    | ServerEvent::Datagram(client, _)) = event;
                    // What is left of a connection that is not here any more does not count.
                    if !self.clients.contains_key(&client) {
                        continue;
                    }
                    if let ServerEvent::Left(..) = event {
                        self.forget(client);
                    }
                    return Some(event);
                }
            }
        }
    }

    fn forget(&mut self, client: ClientId) {
        if let Some((player, _)) = self.clients.remove(&client) {
            self.players.remove(&player);
        }
    }

    pub(crate) fn in_hub(events: Receiver<Event>, hub: Hub) -> Self {
        Self {
            hub: Some(hub),
            ..Self::new(events)
        }
    }

    /// The time until which this world goes on now. All worlds of the same
    /// [`Worlds`](crate::Worlds) have the same time, while each has ticks of its own.
    pub fn time(&self) -> Duration {
        self.time
    }

    /// Sends a client to another world of the same [`Worlds`](crate::Worlds). In a later
    /// tick, [`ServerEvent::Leaving`] or [`ServerEvent::Refused`] says what becomes of it.
    pub fn travel(&self, client: ClientId, to: WorldId) {
        match &self.hub {
            Some(hub) => hub.ask(Request::Travel(client, to, false)),
            None => log::error!("there is no other world to go to"),
        }
    }

    /// Like [`travel`](Self::travel), over a border between two regions of one map. The
    /// client is not told: what is said to it goes on without a mark, and nothing that it
    /// says is ignored. So the other world has to go on where this one stops, which the
    /// replication gem does. A region is never full.
    pub fn cross(&self, client: ClientId, to: WorldId) {
        match &self.hub {
            Some(hub) => hub.ask(Request::Travel(client, to, true)),
            None => log::error!("there is no other world to go to"),
        }
    }

    /// Opens another world of this kind. Clients can be sent there at once. If it cannot be
    /// opened, they are refused. None if this world is not part of [`Worlds`](crate::Worlds).
    pub fn open(&self, kind: &'static str) -> Option<WorldId> {
        self.hub.as_ref().map(|hub| hub.open(kind))
    }

    /// The worlds that are open, for example to choose a channel. Players can come and go
    /// before anyone gets there.
    pub fn worlds(&self) -> Arc<[WorldStatus]> {
        let hub = self.hub.as_ref();
        hub.map_or_else(|| Arc::new([]), Hub::worlds)
    }

    /// Lets a client go that is leaving or has left, with everything that the player has.
    /// From now on that does not belong to this world: forget it in the same moment, or it
    /// exists twice. The next world gets it with [`ServerEvent::Joined`].
    pub fn hand_over(&mut self, client: ClientId, luggage: Bytes) {
        if let Some(hub) = &self.hub {
            hub.ask(Request::Luggage(client, luggage));
            self.forget(client);
        }
    }

    pub(crate) fn outbox(&self, client: ClientId) -> Option<&Outbox> {
        self.clients.get(&client).map(|(_, outbox)| outbox)
    }

    /// Sends a message.
    ///
    /// # Errors
    ///
    /// If it is empty or larger than a megabyte, or the client is gone or does not keep up.
    pub fn send(&self, client: ClientId, message: Bytes) -> std::result::Result<(), SendError> {
        if message.is_empty() {
            return Err(SendError::Empty);
        }
        if message.len() > MAX_FROM_SERVER {
            return Err(SendError::TooLarge);
        }
        let outbox = self.outbox(client).ok_or(SendError::Closed)?;
        outbox
            .messages
            .try_send(message)
            .map_err(|error| match error {
                TrySendError::Closed(_) => SendError::Closed,
                TrySendError::Full(_) => {
                    outbox.connection.close("the client does not keep up");
                    SendError::Full
                }
            })
    }

    /// Sends a datagram.
    ///
    /// # Errors
    ///
    /// If it is larger than [`max_datagram`](Self::max_datagram), or the client is gone or
    /// does not keep up. It can get lost without an error.
    pub fn send_datagram(
        &self,
        client: ClientId,
        datagram: &[u8],
    ) -> std::result::Result<(), SendError> {
        let outbox = self.outbox(client).ok_or(SendError::Closed)?;
        if self
            .max_datagram(client)
            .is_none_or(|max| datagram.len() > max)
        {
            return Err(SendError::TooLarge);
        }
        outbox
            .datagrams
            .try_send(stamped(outbox.epoch, datagram))
            .map_err(|error| match error {
                TrySendError::Closed(_) => SendError::Closed,
                TrySendError::Full(_) => SendError::Full,
            })
    }

    /// The largest datagram that a client can get now. It can change while connected.
    pub fn max_datagram(&self, client: ClientId) -> Option<usize> {
        let max = self.outbox(client)?.connection.max_datagram()?;
        max.checked_sub(1)
    }

    /// The time for a packet to go to a client and back.
    pub fn round_trip(&self, client: ClientId) -> Option<Duration> {
        Some(self.outbox(client)?.connection.round_trip())
    }

    /// Disconnects a client at once and tells it why. Messages that are still under way may
    /// not arrive. [`ServerEvent::Left`] follows.
    pub fn disconnect(&self, client: ClientId, reason: &str) {
        if let Some(outbox) = self.outbox(client) {
            outbox.connection.close(reason);
        }
    }

    /// Everyone who is connected.
    pub fn clients(&self) -> impl Iterator<Item = ClientId> {
        self.clients.keys().copied()
    }
}
