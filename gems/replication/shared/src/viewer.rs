//! What one client gets to know.

use std::time::Duration;

use ae_gem_net::{Bytes, ClientId, PlayerId, SendError, ServerLink};
use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::drive::{MOST_LATE, shifted};
use crate::grid::{Grid, Point, Spot};
use crate::message::{Outgoing, Sender};
use crate::region::Places;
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
const OVERHEAD: usize = 61;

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
    /// Places of entities that are new in this tick.
    pub born: &'a [u32],
    /// For each [`Circle`], bits of the kinds of components that it gets.
    pub circles: [u64; 3],
    /// The bit of the place.
    pub place: u64,
    pub link: &'a ServerLink,
    /// Sorted by client.
    pub events: &'a [Outgoing],
    pub tick: u32,
    pub delta: f32,
    pub bytes_per_second: f32,
    /// Added to the distance in radii. The smaller, the more the nearest are preferred.
    pub nearest: f32,
}

/// How close a client is to an entity. Each gets what the ones before it get, and more.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Circle {
    #[default]
    Everyone,
    Ally,
    Owner,
}

/// What a client knows about an entity.
#[derive(Clone, Copy, Debug, Default)]
struct Known {
    /// The place in the list of entities, and the name for which this holds.
    place: u32,
    id: u32,
    /// Which message showed it to the client.
    spawned_by: u32,
    /// The client has all that changed up to this tick.
    confirmed: u32,
    /// The last tick in which it was sent.
    sent: u32,
    circle: Circle,
    /// The client moves it, and gets its state in another way.
    is_driven: bool,
}

impl Known {
    /// The kinds of components that travel as usual.
    fn kinds(&self, scene: &Scene) -> u64 {
        let kinds = scene.circles[self.circle as usize];
        if self.is_driven {
            kinds & !scene.place
        } else {
            kinds
        }
    }
}

/// The entity that a client moves.
#[derive(Clone, Copy, Debug)]
pub struct Moved {
    pub entity: Entity,
    pub id: u32,
    /// Which of the types that drive it has.
    pub kind: usize,
}

/// Ticks from one look for entities that have come near to the next. New ones are found at
/// once.
const LOOK: u32 = 4;

/// With more new entities than this, looking around is quicker than asking for each.
const MANY: usize = 64;

#[derive(Debug, Default)]
struct Sent {
    number: u32,
    tick: u32,
    /// Places in the list of entities, and their names.
    entities: Vec<(u32, u32)>,
}

/// What goes over a border, so that the next world can go on. All ticks are those that the
/// client counts.
#[derive(Serialize, Deserialize)]
pub struct Memory {
    pub offset: i64,
    /// The last one that the client was told.
    pub tick: u32,
    /// When that was due, in the time that all worlds share.
    at: Duration,
    /// How many ticks its count is ahead of the time that has passed.
    ahead: f32,
    messages: u32,
    messages_confirmed: u32,
    datagrams: u32,
    budget: f32,
    /// For each neighbour of the last world, its tick of which this client can know.
    pub seen: Vec<(u64, u32)>,
    known: Vec<Remembered>,
}

#[derive(Serialize, Deserialize)]
struct Remembered {
    id: u32,
    spawned_by: u32,
    confirmed: u32,
    circle: u8,
    is_driven: bool,
}

/// The first tick of a client in the next world, as the client counts.
#[derive(Clone, Copy, Debug)]
pub struct Next {
    pub tick: u32,
    ahead: f32,
    /// The client has had it already. One tick later, it has not.
    pub is_early: bool,
}

impl Memory {
    /// Which tick it is for the client, in one that is due `at` this time.
    pub fn next(&self, at: Duration, period: Duration) -> Next {
        let passed = at.as_secs_f64() - self.at.as_secs_f64();
        let passed = (passed / period.as_secs_f64()) as f32 - self.ahead;
        let steps = passed.round().clamp(1.0, MOST_LATE as f32);
        Next {
            tick: self.tick + steps as u32,
            ahead: (steps - passed).clamp(-2.0, 2.0),
            is_early: passed.round() < 1.0,
        }
    }
}

/// What a region knows about its neighbour is older than what the neighbour knows. A client
/// can have learnt something in this many ticks that the next region counts as told. It is
/// told again.
const LAG: i64 = 4;

#[derive(Debug)]
pub struct Viewer {
    pub client: ClientId,
    id: PlayerId,
    /// The one with its `Player`.
    pub entity: Entity,
    pub eye: Option<Viewpoint>,
    pub groups: u64,
    pub driven: Option<Moved>,
    /// The state of that, as it is sent.
    pub own_state: Vec<u8>,
    /// How many more it may send of each command.
    allowed: Vec<f32>,
    /// Entities that it knows, close together, because all are looked at in every tick.
    known: Vec<Known>,
    /// From the ticks of this world to those that the client counts.
    offset: i64,
    /// How many ticks the client's count is ahead of the time that has passed.
    ahead: f32,
    /// Entities that the client got in another world, and that are not here.
    strangers: Vec<u32>,
    /// By the place in the list of entities, where in `known` it is, counted from 1.
    slots: Vec<u32>,
    /// In which ticks it looks around.
    phase: u32,
    /// Something was near that did not fit into the budget.
    has_more: bool,
    /// Messages sent to it, and those that it has confirmed.
    messages: u32,
    messages_confirmed: u32,
    /// The number of the last datagram. The first is 1.
    datagrams: u32,
    remembered: Vec<Sent>,
    /// Bytes that it may still get. Below 0 it has got more than its share.
    budget: f32,
    /// Entities that could appear, by distance, with their place in the list of entities.
    fresh: Vec<(f32, u32)>,
    /// Those that could be updated, by urgency, with their place in `known`.
    due: Vec<(f32, u32)>,
    record: Vec<u8>,
    message: Vec<u8>,
    datagram: Vec<u8>,
}

impl Viewer {
    pub fn new(client: ClientId, id: PlayerId, entity: Entity, phase: u32) -> Self {
        Self {
            client,
            id,
            entity,
            eye: None,
            groups: 0,
            driven: None,
            own_state: Vec::new(),
            allowed: Vec::new(),
            known: Vec::new(),
            offset: 0,
            ahead: 0.0,
            strangers: Vec::new(),
            slots: Vec::new(),
            phase,
            // It sees nothing yet, so it looks at once.
            has_more: true,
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

    /// What the next world has to know. `tick` is the last one that ran here.
    pub fn remember(&self, tick: u32, at: Duration) -> Memory {
        let known = self.known.iter().map(|known| Remembered {
            id: known.id,
            spawned_by: known.spawned_by,
            confirmed: shifted(known.confirmed, self.offset),
            circle: known.circle as u8,
            is_driven: known.is_driven,
        });
        // Nobody has to see them, but they have to go.
        let strangers = self.strangers.iter().map(|&id| Remembered {
            id,
            spawned_by: 0,
            confirmed: 0,
            circle: 0,
            is_driven: false,
        });
        Memory {
            offset: self.offset,
            tick: shifted(tick, self.offset),
            at,
            ahead: self.ahead,
            messages: self.messages,
            messages_confirmed: self.messages_confirmed,
            datagrams: self.datagrams,
            budget: self.budget,
            seen: Vec::new(),
            known: known.chain(strangers).collect(),
        }
    }

    /// Goes on where another world has stopped.
    /// `own` says for the entities of this world up to which tick the client can know them,
    /// because it learnt them from the other world.
    pub fn go_on(
        &mut self,
        memory: Memory,
        tick: u32,
        next: Next,
        places: &Places,
        own: impl Fn(u32) -> u32,
    ) {
        self.offset = i64::from(next.tick) - i64::from(tick);
        self.ahead = next.ahead;
        self.messages = memory.messages;
        self.messages_confirmed = memory.messages_confirmed;
        self.datagrams = memory.datagrams;
        self.budget = memory.budget;
        self.slots.resize(places.len(), 0);
        for old in memory.known {
            let Some(&place) = places.get(&old.id) else {
                self.strangers.push(old.id);
                continue;
            };
            self.known.push(Known {
                place,
                id: old.id,
                spawned_by: old.spawned_by,
                confirmed: shifted(old.confirmed, -self.offset - LAG).min(own(place)),
                sent: tick.saturating_sub(1),
                circle: match old.circle {
                    0 => Circle::Everyone,
                    1 => Circle::Ally,
                    _ => Circle::Owner,
                },
                is_driven: old.is_driven,
            });
            let place = place as usize;
            self.slots.resize(self.slots.len().max(place + 1), 0);
            self.slots[place] = self.known.len() as u32;
        }
    }

    /// How many more commands of each type it may send. Goes along to other worlds, or going
    /// back and forth would allow more.
    pub fn allowed(&self) -> &[f32] {
        &self.allowed
    }

    pub fn set_allowed(&mut self, allowed: Vec<f32>) {
        self.allowed = allowed;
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
        let known = self.known.iter().find(|known| known.id == id)?;
        Some(known.place)
    }

    /// Takes in what has arrived at the client, and what its player does.
    pub fn take_datagram(
        &mut self,
        world: &mut World,
        registry: &Registry,
        bytes: &[u8],
    ) -> Read<()> {
        let mut from = Reader(bytes);
        self.confirm(&mut from)?;
        if from.is_empty() {
            return Ok(());
        }
        let kind = (from.number()? as usize).checked_sub(1).ok_or(Damaged)?;
        let reads = registry.drives.get(kind).ok_or(Damaged)?.read_inputs;
        match self.driven.filter(|driven| driven.kind == kind) {
            Some(driven) => reads(world, driven.entity, self.client, self.offset, &mut from),
            // It moved this until a moment ago.
            None => Ok(()),
        }
    }

    /// Takes in which messages and datagrams have arrived.
    fn confirm(&mut self, from: &mut Reader) -> Read<()> {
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
                let slot = self.slots[place as usize] as usize;
                let known = slot.checked_sub(1).map(|i| &mut self.known[i]);
                if let Some(known) = known.filter(|known| known.id == id) {
                    known.confirmed = known.confirmed.max(sent.tick);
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
        self.slots.resize(scene.spots.len(), 0);
        self.message.clear();
        self.message
            .extend(shifted(scene.tick, self.offset).to_le_bytes());
        while let Some(id) = self.strangers.pop() {
            self.add_to_message(DESPAWN, |message| write_number(message, id.into()));
        }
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

    /// Whether the client may see an entity within a distance, and how far away it is, both
    /// squared.
    fn distance(&self, eye: Option<Point>, spot: &Spot, reach: f32) -> Option<f32> {
        if spot.id == 0 || !(spot.is_for_everyone || spot.audience & self.groups != 0) {
            return None;
        }
        if !spot.has_place {
            return Some(0.0);
        }
        let distance = spot.at.squared_distance(eye?);
        (distance <= reach).then_some(distance)
    }

    /// What this client is to an entity.
    fn circle(&self, spot: &Spot, shown: &Shown) -> Circle {
        if !spot.has_circle {
            Circle::Everyone
        } else if shown.owner == Some(self.id) {
            Circle::Owner
        } else if shown.allies & self.groups != 0 {
            Circle::Ally
        } else {
            Circle::Everyone
        }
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
        let reach = (radius * STAY) * (radius * STAY);
        let eye = self.eye.map(|eye| Point::from(eye.position));
        self.due.clear();
        let mut i = 0;
        while let Some(&known) = self.known.get(i) {
            let place = known.place as usize;
            let spot = &scene.spots[place];
            // Another entity can have its place by now.
            let distance = self.distance(eye, spot, reach);
            let Some(distance) = distance.filter(|_| spot.id == known.id) else {
                self.add_to_message(DESPAWN, |message| write_number(message, known.id.into()));
                self.slots[place] = 0;
                self.known.swap_remove(i);
                if let Some(moved) = self.known.get(i) {
                    self.slots[moved.place as usize] = i as u32 + 1;
                }
                continue;
            };
            let mut newest = spot.newest;
            if spot.has_circle || known.is_driven || known.circle != Circle::Everyone {
                let shown = &scene.shown[place];
                let now = Known {
                    circle: self.circle(spot, shown),
                    is_driven: self.driven.is_some_and(|driven| driven.id == spot.id),
                    ..known
                };
                if (now.circle, now.is_driven) != (known.circle, known.is_driven) {
                    self.change_circle(scene, i, now);
                }
                newest = shown.newest_of(now.kinds(scene));
            }
            let known = self.known[i];
            let is_there = known.spawned_by <= self.messages_confirmed;
            // All of it is under way, and may only not have been confirmed yet.
            let is_sent = known.sent >= newest && scene.tick - known.sent < patience;
            if is_there && newest > known.confirmed && !is_sent {
                // Grows until it is sent, so that nothing waits forever.
                let waited = (scene.tick - known.sent) as f32 * spot.importance;
                let urgency = waited / (scene.nearest + distance.sqrt() / radius);
                self.due.push((urgency, i as u32));
            }
            i += 1;
        }
    }

    /// Tells the client what it may know now, and takes away what it may not know any more.
    fn change_circle(&mut self, scene: &Scene, i: usize, now: Known) {
        let known = self.known[i];
        let shown = &scene.shown[known.place as usize];
        let kinds = now.kinds(scene);
        let mut named = known.kinds(scene) | kinds;
        if now.is_driven {
            // Without a word about its place, or it would seem to have none.
            named &= !scene.place;
        }
        self.add_to_message(UPDATE, |message| {
            shown.write_record(0, named, kinds, message);
        });
        self.known[i] = Known {
            confirmed: scene.tick,
            sent: scene.tick,
            ..now
        };
    }

    /// Shows entities that have come near, the nearest first.
    fn look_for_fresh(&mut self, scene: &Scene) {
        let is_turn = (scene.tick.wrapping_add(self.phase)).is_multiple_of(LOOK);
        let looks_around = is_turn || self.has_more || scene.born.len() > MANY;
        if !looks_around && scene.born.is_empty() {
            return;
        }
        if self.messages - self.messages_confirmed > UNCONFIRMED {
            self.has_more = true;
            return;
        }
        let radius = self.eye.map_or(1.0, |eye| eye.radius);
        let eye = self.eye.map(|eye| Point::from(eye.position));
        let mut fresh = std::mem::take(&mut self.fresh);
        fresh.clear();
        let mut look = |place: u32| {
            if self.slots[place as usize] == 0
                && let Some(distance) =
                    self.distance(eye, &scene.spots[place as usize], radius * radius)
            {
                fresh.push((distance, place));
            }
        };
        if looks_around {
            scene.grid.placeless().iter().for_each(|&place| look(place));
            if let Some(eye) = eye {
                scene.grid.near(eye, radius, look);
            }
        } else {
            scene.born.iter().for_each(|&place| look(place));
        }
        fresh.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        // What is there already must not stand still while others appear.
        let share = if self.due.is_empty() { 1.0 } else { 0.5 };
        let mut left = self.budget * share;
        let mut count = 0;
        for &(_, place) in &fresh {
            if left <= 0.0 {
                break;
            }
            count += 1;
            let (spot, shown) = (&scene.spots[place as usize], &scene.shown[place as usize]);
            let circle = self.circle(spot, shown);
            let kinds = scene.circles[circle as usize];
            left -= self.add_to_message(SPAWN, |message| {
                shown.write_record(0, kinds, kinds, message);
            });
            self.known.push(Known {
                place,
                id: spot.id,
                spawned_by: self.messages + 1,
                confirmed: scene.tick,
                sent: scene.tick,
                circle,
                // The next tick finds out. It appears with its place in any case.
                is_driven: false,
            });
            self.slots[place as usize] = self.known.len() as u32;
        }
        self.has_more = count < fresh.len() || self.has_more && !looks_around;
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
        self.add_own_state();
        for &(_, i) in &due {
            if self.budget <= 0.0 {
                break;
            }
            let known = self.known[i as usize];
            let shown = &scene.shown[known.place as usize];
            let kinds = known.kinds(scene);
            self.record.clear();
            shown.write_record(known.confirmed, kinds, kinds, &mut self.record);
            self.known[i as usize].sent = scene.tick;
            if HEADER + self.record.len() > room {
                // It fits into no datagram. A message is slower, but arrives.
                let record = std::mem::take(&mut self.record);
                self.add_to_message(UPDATE, |message| message.extend_from_slice(&record));
                self.record = record;
                self.known[i as usize].confirmed = scene.tick;
                continue;
            }
            if self.datagram.len() + self.record.len() > room {
                self.finish(scene);
                self.begin(scene.tick);
            }
            self.budget -= self.record.len() as f32;
            self.datagram.extend_from_slice(&self.record);
            let sent = &mut self.remembered[self.datagrams as usize % REMEMBERED];
            sent.entities.push((known.place, known.id));
        }
        self.due = due;
        // Also without records: the client learns the tick.
        self.finish(scene);
    }

    /// First of all and in every tick, because the client counts on it.
    fn add_own_state(&mut self) {
        let Some(driven) = self.driven else { return };
        let mut known = self.known.iter();
        // Not before the client knows the entity, and not when it may not see it.
        let known = known.find(|known| known.id == driven.id && known.is_driven);
        if known.is_some_and(|known| known.spawned_by <= self.messages_confirmed) {
            self.budget -= self.own_state.len() as f32;
            self.datagram.extend_from_slice(&self.own_state);
        }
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
        self.datagram
            .extend(shifted(tick, self.offset).to_le_bytes());
    }

    fn finish(&mut self, scene: &Scene) {
        // If it is lost here or on the way, it is not confirmed and sent again.
        let _ = scene.link.send_datagram(self.client, &self.datagram);
    }
}
