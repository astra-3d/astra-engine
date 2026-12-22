//! What one client gets to know.

use ae_gem_net::{Bytes, ClientId, PlayerId, SendError, ServerLink};
use astra_engine::prelude::*;

use crate::grid::{Grid, Spot};
use crate::message::{Outgoing, Sender};
use crate::registry::Registry;
use crate::server::{Shown, Viewpoint};
use crate::wire::{Damaged, Read, Reader, write_number};

pub const SPAWN: u8 = 0;
pub const DESPAWN: u8 = 1;
pub const UPDATE: u8 = 2;
pub const EVENT: u8 = 3;

/// Before the records of a datagram: its number and the tick.
const HEADER: usize = 8;

/// What IP, UDP and QUIC add to a datagram.
const OVERHEAD: usize = 60;

/// The smallest record: a name, two sets of bits and one byte.
const SMALLEST: f32 = 4.0;

/// Datagrams that a client can still confirm. At two per tick that is over three seconds.
const REMEMBERED: usize = 128;

/// Messages on their way after which no more entities appear, so that a slow client gets
/// fewer of them instead of being disconnected.
const UNCONFIRMED: u32 = 64;

/// How long a client that gets little can save its budget.
const SAVED_SECONDS: f32 = 0.25;

/// How much further away things disappear than they appear. Otherwise one that walks along
/// the edge would come and go all the time.
const STAY: f32 = 1.1;

/// What all clients share in a tick.
pub struct Scene<'a> {
    pub shown: &'a [Shown],
    pub spots: &'a [Spot],
    pub grid: &'a Grid,
    pub link: &'a ServerLink,
    /// Sorted by client.
    pub events: &'a [Outgoing],
    pub tick: u32,
    pub delta: f32,
    pub bytes_per_second: f32,
}

/// What a client knows about an entity.
#[derive(Clone, Copy, Debug, Default)]
struct Seen {
    /// The name for which this holds. 0 is none.
    id: u32,
    /// Which message showed it to the client.
    spawned_by: u32,
    /// The client has all that changed up to this tick.
    confirmed: u32,
    /// The last tick in which it was sent.
    sent: u32,
}

#[derive(Debug, Default)]
struct Sent {
    number: u32,
    tick: u32,
    /// Places in the list of entities, and their names.
    entities: Vec<(u32, u32)>,
}

#[derive(Debug)]
pub struct Viewer {
    pub client: ClientId,
    id: PlayerId,
    /// The one with its `Player`.
    pub entity: Entity,
    pub eye: Option<Viewpoint>,
    pub groups: u64,
    /// How many more it may send of each command.
    allowed: Vec<f32>,
    /// By the place in the list of entities.
    seen: Vec<Seen>,
    /// The places of those that it knows.
    known: Vec<u32>,
    /// Messages sent to it, and those that it has confirmed.
    messages: u32,
    messages_confirmed: u32,
    /// The number of the last datagram. The first is 1.
    datagrams: u32,
    remembered: Vec<Sent>,
    /// Bytes that it may still get. Below 0 it has got more than its share.
    budget: f32,
    /// Entities that could appear, by distance, and that could be updated, by urgency.
    fresh: Vec<(f32, u32)>,
    due: Vec<(f32, u32)>,
    record: Vec<u8>,
    message: Vec<u8>,
    datagram: Vec<u8>,
}

impl Viewer {
    pub fn new(client: ClientId, id: PlayerId, entity: Entity) -> Self {
        Self {
            client,
            id,
            entity,
            eye: None,
            groups: 0,
            allowed: Vec::new(),
            seen: Vec::new(),
            known: Vec::new(),
            messages: 0,
            messages_confirmed: 0,
            datagrams: 0,
            remembered: (0..REMEMBERED).map(|_| Sent::default()).collect(),
            budget: 0.0,
            fresh: Vec::new(),
            due: Vec::new(),
            record: Vec::new(),
            message: Vec::new(),
            datagram: Vec::new(),
        }
    }

    /// Lets it send as many commands as it may in so many seconds.
    pub fn allow_commands(&mut self, registry: &Registry, seconds: f32) {
        self.allowed.resize(registry.commands.len(), 0.0);
        for (allowed, channel) in self.allowed.iter_mut().zip(&registry.commands) {
            let per_second = channel.per_second as f32;
            *allowed = (*allowed + per_second * seconds).min(per_second.max(1.0));
        }
    }

    /// Takes in a message with commands.
    pub fn command(&mut self, world: &mut World, registry: &Registry, bytes: &[u8]) -> Read<()> {
        let mut from = Reader(bytes);
        while !from.is_empty() {
            let index = from.number()? as usize;
            let channel = registry.commands.get(index).ok_or(Damaged)?;
            let sender = Sender {
                player: self.entity,
                client: self.client,
                id: self.id,
            };
            let is_allowed = self.allowed[index] >= 1.0;
            if is_allowed {
                self.allowed[index] -= 1.0;
            }
            (channel.read)(world, is_allowed.then_some(sender), &mut from)?;
        }
        Ok(())
    }

    /// Where an entity with this name is in the list of entities, if this client knows it.
    pub fn place_of(&self, id: u32) -> Option<u32> {
        let mut known = self.known.iter().copied();
        known.find(|&place| self.seen[place as usize].id == id)
    }

    /// Takes in which messages and datagrams have arrived.
    pub fn confirm(&mut self, bytes: &[u8]) -> Read<()> {
        let mut from = Reader(bytes);
        let messages = from.small()?;
        let newest = from.small()?;
        let before = u64::from_le_bytes(from.bytes()?);
        // A client cannot have more than it was sent, whatever it says.
        self.messages_confirmed = self.messages_confirmed.max(messages.min(self.messages));
        let numbers = (0..64).filter(|i| before >> i & 1 == 1).map(|i| i + 1);
        for back in std::iter::once(0).chain(numbers) {
            let Some(number) = newest.checked_sub(back).filter(|&number| number > 0) else {
                break;
            };
            let sent = &mut self.remembered[number as usize % REMEMBERED];
            if sent.number != number {
                continue;
            }
            for (place, id) in sent.entities.drain(..) {
                let seen = &mut self.seen[place as usize];
                if seen.id == id {
                    seen.confirmed = seen.confirmed.max(sent.tick);
                }
            }
        }
        Ok(())
    }

    /// Sends what this client gets in this tick.
    pub fn serve(&mut self, scene: &Scene) {
        let income = scene.bytes_per_second * scene.delta;
        let most = (scene.bytes_per_second * SAVED_SECONDS).max(income);
        self.budget = (self.budget + income).min(most);
        self.seen.resize(scene.spots.len(), Seen::default());
        self.message.clear();
        self.message.extend(scene.tick.to_le_bytes());
        self.look_at_known(scene);
        self.look_for_fresh(scene);
        self.tell_events(scene);
        self.send_datagrams(scene);
        if self.message.len() > 4 {
            self.messages += 1;
            // The tick, the length of the message, and a packet of its own.
            self.budget -= (4 + 4 + OVERHEAD) as f32;
            let message = Bytes::copy_from_slice(&self.message);
            if scene.link.send(self.client, message) == Err(SendError::TooLarge) {
                log::error!("an entity is too large to be sent");
                scene
                    .link
                    .disconnect(self.client, "an entity is too large to be sent");
            }
        }
    }

    /// How far away an entity is, if the client may see it within that many radii.
    fn distance(&self, spot: &Spot, radii: f32) -> Option<f32> {
        if spot.id == 0
            || spot
                .audience
                .is_some_and(|audience| audience & self.groups == 0)
        {
            return None;
        }
        let Some(at) = spot.at else { return Some(0.0) };
        let eye = self.eye?;
        let way = at - eye.position;
        let distance = way.x.hypot(way.z);
        (distance <= eye.radius * radii).then_some(distance)
    }

    /// Writes into the message, and pays for it.
    fn add_to_message(&mut self, what: u8, write: impl FnOnce(&mut Vec<u8>)) -> f32 {
        let start = self.message.len();
        self.message.push(what);
        write(&mut self.message);
        let cost = (self.message.len() - start) as f32;
        self.budget -= cost;
        cost
    }

    /// Lets go of what it no longer sees, and finds what has changed about the others.
    fn look_at_known(&mut self, scene: &Scene) {
        let trip = scene.link.round_trip(self.client).unwrap_or_default();
        // A confirmation needs so long, and one tick on each side.
        let patience = (trip.as_secs_f32() / scene.delta).ceil() as u32 + 2;
        let radius = self.eye.map_or(1.0, |eye| eye.radius.max(1.0));
        self.due.clear();
        let mut i = 0;
        while let Some(&place) = self.known.get(i) {
            let (spot, seen) = (&scene.spots[place as usize], self.seen[place as usize]);
            // Another entity can have its place by now.
            let distance = self.distance(spot, STAY).filter(|_| spot.id == seen.id);
            let Some(distance) = distance else {
                self.add_to_message(DESPAWN, |message| write_number(message, seen.id.into()));
                self.seen[place as usize] = Seen::default();
                self.known.swap_remove(i);
                continue;
            };
            i += 1;
            let is_there = seen.spawned_by <= self.messages_confirmed;
            // All of it is under way, and may only not have been confirmed yet.
            let is_sent = seen.sent >= spot.newest && scene.tick - seen.sent < patience;
            if is_there && spot.newest > seen.confirmed && !is_sent {
                // Grows until it is sent, so that nothing waits forever.
                let waited = (scene.tick - seen.sent) as f32;
                self.due.push((waited / (0.1 + distance / radius), place));
            }
        }
    }

    /// Shows entities that have come near, the nearest first.
    fn look_for_fresh(&mut self, scene: &Scene) {
        if self.messages - self.messages_confirmed > UNCONFIRMED {
            return;
        }
        let mut fresh = std::mem::take(&mut self.fresh);
        fresh.clear();
        let mut look = |place: u32| {
            if self.seen[place as usize].id == 0
                && let Some(distance) = self.distance(&scene.spots[place as usize], 1.0)
            {
                fresh.push((distance, place));
            }
        };
        scene.grid.placeless().iter().for_each(|&place| look(place));
        if let Some(eye) = self.eye {
            scene.grid.near(eye.position, eye.radius, look);
        }
        fresh.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        // What is there already must not stand still while others appear.
        let share = if self.due.is_empty() { 1.0 } else { 0.5 };
        let mut left = self.budget * share;
        for &(_, place) in &fresh {
            if left <= 0.0 {
                break;
            }
            let shown = &scene.shown[place as usize];
            left -= self.add_to_message(SPAWN, |message| shown.write_record(0, message));
            self.seen[place as usize] = Seen {
                id: scene.spots[place as usize].id,
                spawned_by: self.messages + 1,
                confirmed: scene.tick,
                sent: scene.tick,
            };
            self.known.push(place);
        }
        self.fresh = fresh;
    }

    /// After the entities, because events can be about them.
    fn tell_events(&mut self, scene: &Scene) {
        let start = scene
            .events
            .partition_point(|event| event.client < self.client);
        for event in &scene.events[start..] {
            if event.client != self.client {
                break;
            }
            self.add_to_message(EVENT, |message| {
                write_number(message, event.index);
                message.extend_from_slice(&event.bytes);
            });
        }
    }

    /// Sends what has changed, the most urgent first, until the budget is used up.
    fn send_datagrams(&mut self, scene: &Scene) {
        let Some(room) = scene.link.max_datagram(self.client) else {
            return;
        };
        let mut due = std::mem::take(&mut self.due);
        let most = (self.budget / SMALLEST).max(0.0) as usize;
        let by_urgency = |a: &(f32, u32), b: &(f32, u32)| b.0.total_cmp(&a.0);
        if most < due.len() {
            due.select_nth_unstable_by(most, by_urgency);
            due.truncate(most);
        }
        due.sort_unstable_by(by_urgency);
        self.begin(scene.tick);
        for &(_, place) in &due {
            if self.budget <= 0.0 {
                break;
            }
            let shown = &scene.shown[place as usize];
            let seen = self.seen[place as usize];
            self.record.clear();
            shown.write_record(seen.confirmed, &mut self.record);
            self.seen[place as usize].sent = scene.tick;
            if HEADER + self.record.len() > room {
                // It fits into no datagram. A message is slower, but arrives.
                let record = std::mem::take(&mut self.record);
                self.add_to_message(UPDATE, |message| message.extend_from_slice(&record));
                self.record = record;
                self.seen[place as usize].confirmed = scene.tick;
                continue;
            }
            if self.datagram.len() + self.record.len() > room {
                self.finish(scene);
                self.begin(scene.tick);
            }
            self.budget -= self.record.len() as f32;
            self.datagram.extend_from_slice(&self.record);
            let sent = &mut self.remembered[self.datagrams as usize % REMEMBERED];
            sent.entities.push((place, seen.id));
        }
        self.due = due;
        // Also without records: the client learns the tick.
        self.finish(scene);
    }

    fn begin(&mut self, tick: u32) {
        self.budget -= (HEADER + OVERHEAD) as f32;
        self.datagrams += 1;
        let sent = &mut self.remembered[self.datagrams as usize % REMEMBERED];
        sent.number = self.datagrams;
        sent.tick = tick;
        sent.entities.clear();
        self.datagram.clear();
        self.datagram.extend(self.datagrams.to_le_bytes());
        self.datagram.extend(tick.to_le_bytes());
    }

    fn finish(&mut self, scene: &Scene) {
        // If it is lost here or on the way, it is not confirmed and sent again.
        let datagram = Bytes::copy_from_slice(&self.datagram);
        let _ = scene.link.send_datagram(self.client, datagram);
    }
}
