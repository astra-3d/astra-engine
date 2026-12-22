//! A network that is only pretended.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::Bytes;
use tokio::sync::mpsc::{Receiver, Sender, channel};

use crate::client::{ClientEvent, ClientLink};
use crate::host::{Event, Outbox, ServerEvent, ServerLink};
use crate::{ClientId, PlayerId};

/// How bad a [`Rehearsal`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Conditions {
    /// Steps from one side to the other. It takes at least one, so 0 is the same as 1.
    pub delay: u32,
    /// Up to so many more steps, by chance. Datagrams overtake each other.
    pub jitter: u32,
    /// The part of all packets that gets lost, from 0 to 1. A message is sent again, so it
    /// and those after it arrive later.
    pub loss: f32,
}

/// Connects worlds without a network, for tests. Time goes on with each
/// [`step`](Self::step), and the same steps always have the same result.
pub struct Rehearsal {
    conditions: Conditions,
    events: Sender<Event>,
    lines: Vec<Line>,
    now: u32,
    dice: u64,
    next: u64,
    step: Duration,
    to_clients: Traffic,
}

/// How much has been sent or has arrived.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Traffic {
    /// Messages and datagrams, or packets on a real network.
    pub count: u64,
    /// Bytes in them, without what the network adds.
    pub bytes: u64,
}

/// The state both ends of a pretended connection share.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pretended {
    closed: Arc<Mutex<Option<String>>>,
    /// In nanoseconds.
    round_trip: Arc<AtomicU64>,
}

impl Pretended {
    pub const MAX_DATAGRAM: usize = 1_162;

    pub fn round_trip(&self) -> Duration {
        Duration::from_nanos(self.round_trip.load(Ordering::Relaxed))
    }

    pub fn close(&self, reason: &str) {
        let mut closed = self.closed.lock().expect("no panic while held");
        closed.get_or_insert_with(|| reason.into());
    }
}

struct Line {
    client: ClientId,
    state: Pretended,
    to_client: Way,
    to_server: Way,
    events: Sender<ClientEvent>,
}

/// One direction.
struct Way {
    messages: Receiver<Bytes>,
    datagrams: Receiver<Bytes>,
    messages_under_way: VecDeque<(u32, Bytes)>,
    datagrams_under_way: Vec<(u32, Bytes)>,
}

impl Way {
    fn new(messages: Receiver<Bytes>, datagrams: Receiver<Bytes>) -> Self {
        Self {
            messages,
            datagrams,
            messages_under_way: VecDeque::new(),
            datagrams_under_way: Vec::new(),
        }
    }
}

const WAITING: usize = 16 * 1024;

impl Rehearsal {
    /// A server without clients.
    pub fn new(conditions: Conditions) -> (Self, ServerLink) {
        let (sender, events) = channel(WAITING);
        let rehearsal = Self {
            conditions,
            events: sender,
            lines: Vec::new(),
            now: 0,
            dice: 1,
            next: 1,
            step: Duration::from_millis(50),
            to_clients: Traffic::default(),
        };
        (rehearsal, ServerLink::new(events))
    }

    /// Lets a player in. Both sides know at once.
    pub fn connect(&mut self, player: PlayerId) -> ClientLink {
        let client = ClientId(self.next);
        self.next += 1;
        let state = Pretended::default();
        let (events, client_events) = channel(WAITING);
        let [(down, down_queue), (down_fast, down_fast_queue)] = [(); 2].map(|()| channel(1_024));
        let [(up, up_queue), (up_fast, up_fast_queue)] = [(); 2].map(|()| channel(1_024));
        let outbox = Outbox {
            messages: down,
            datagrams: down_fast,
            connection: state.clone().into(),
            epoch: 0,
        };
        let _ = self
            .events
            .try_send(Event::Joined(client, player, outbox, Bytes::new()));
        let _ = events.try_send(ClientEvent::Joined(player));
        self.lines.push(Line {
            client,
            state: state.clone(),
            to_client: Way::new(down_queue, down_fast_queue),
            to_server: Way::new(up_queue, up_fast_queue),
            events,
        });
        ClientLink::pretended(client_events, up, up_fast, state)
    }

    /// Sets how long a step is, which is 50 ms otherwise. Links tell their round trip with it.
    pub fn set_step(&mut self, step: Duration) {
        self.step = step;
    }

    /// Changes how bad the network is.
    pub fn set_conditions(&mut self, conditions: Conditions) {
        self.conditions = conditions;
    }

    /// Everything that the server has sent to its clients.
    pub fn traffic_to_clients(&self) -> Traffic {
        self.to_clients
    }

    /// Goes on by one step, which is usually one tick.
    pub fn step(&mut self) {
        self.now += 1;
        let (now, conditions, dice) = (self.now, self.conditions, &mut self.dice);
        let events = &self.events;
        let trip = self.step * (2 * conditions.delay.max(1) + conditions.jitter);
        let mut from_client = Traffic::default();
        let to_clients = &mut self.to_clients;
        self.lines.retain_mut(|line| {
            let client = line.client;
            let nanos = trip.as_nanos() as u64;
            line.state.round_trip.store(nanos, Ordering::Relaxed);
            let is_left = go(
                &mut line.to_server,
                now,
                conditions,
                dice,
                &mut from_client,
                |bytes, is_message| {
                    let event = if is_message {
                        ServerEvent::Message(client, bytes)
                    } else {
                        ServerEvent::Datagram(client, bytes)
                    };
                    let _ = events.try_send(Event::Other(event));
                },
            );
            go(
                &mut line.to_client,
                now,
                conditions,
                dice,
                to_clients,
                |bytes, is_message| {
                    let event = if is_message {
                        ClientEvent::Message(bytes)
                    } else {
                        ClientEvent::Datagram(bytes)
                    };
                    let _ = line.events.try_send(event);
                },
            );
            if is_left {
                line.state.close("closed");
            }
            let closed = line.state.closed.lock().expect("no panic while held");
            if let Some(reason) = &*closed {
                let left = ServerEvent::Left(client, reason.clone());
                let _ = events.try_send(Event::Other(left));
                let _ = line.events.try_send(ClientEvent::Closed(reason.clone()));
            }
            closed.is_none()
        });
    }
}

/// A number from 0 to 1.
fn roll(dice: &mut u64) -> f32 {
    *dice = dice.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut n = *dice;
    n = (n ^ (n >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((n ^ (n >> 31)) >> 40) as f32 / (1_u32 << 24) as f32
}

/// Moves everything on by a step. Returns whether the sender is gone.
fn go(
    way: &mut Way,
    now: u32,
    conditions: Conditions,
    dice: &mut u64,
    traffic: &mut Traffic,
    mut arrive: impl FnMut(Bytes, bool),
) -> bool {
    let Conditions {
        delay,
        jitter,
        loss,
    } = conditions;
    // What is sent in a step is found in the next, so one step has passed already.
    let (delay, trip) = (delay.max(1) - 1, 2 * delay.max(1));
    let late = |dice: &mut u64| (roll(dice) * (jitter + 1) as f32) as u32;
    let mut count = |bytes: &Bytes| {
        traffic.count += 1;
        traffic.bytes += bytes.len() as u64;
    };
    while let Ok(message) = way.messages.try_recv() {
        count(&message);
        let mut at = now + delay + late(dice);
        // Each time it is lost, noticing that and sending it again takes a round trip.
        while roll(dice) < loss {
            at += trip;
        }
        let before = way.messages_under_way.back().map_or(0, |(at, _)| *at);
        way.messages_under_way.push_back((at.max(before), message));
    }
    while let Ok(datagram) = way.datagrams.try_recv() {
        count(&datagram);
        let at = now + delay + late(dice);
        if roll(dice) >= loss {
            way.datagrams_under_way.push((at, datagram));
        }
    }
    while way
        .messages_under_way
        .front()
        .is_some_and(|(at, _)| *at <= now)
    {
        let (_, message) = way.messages_under_way.pop_front().expect("there is one");
        arrive(message, true);
    }
    way.datagrams_under_way.retain(|(at, datagram)| {
        let is_there = *at <= now;
        if is_there {
            arrive(datagram.clone(), false);
        }
        !is_there
    });
    way.messages.is_closed() && way.messages.is_empty()
}
