//! What a server sends.

use std::collections::HashMap;

use ae_gem_net::{Bytes, ClientId, ServerEvent, ServerLink};
use astra_engine::ecs::change_detection::Tick;
use astra_engine::prelude::*;

use crate::registry::Registry;
use crate::wire::{Read, Reader, write_number};
use crate::{NetId, Replicated};

pub const SPAWN: u8 = 0;
pub const DESPAWN: u8 = 1;
pub const UPDATE: u8 = 2;

/// Before the records of a datagram: its number and the tick.
const HEADER: usize = 8;

/// Datagrams that a client can still confirm. At two per tick that is over three seconds.
const REMEMBERED: usize = 128;

/// What a server may send.
#[derive(Resource, Clone, Copy, Debug)]
pub struct ServerSettings {
    /// Datagrams to one client in one tick, of about 1,100 bytes.
    pub datagrams_per_tick: u32,
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            datagrams_per_tick: 2,
        }
    }
}

/// An entity as clients see it.
#[derive(Debug, Default)]
struct Shown {
    entity: Option<Entity>,
    id: u32,
    /// Its components as they are sent.
    bytes: Vec<u8>,
    /// For each kind, the end of its part of `bytes`. An entity without it has no part.
    ends: Vec<u32>,
    /// Bits of the kinds that it has.
    present: u64,
    /// For each kind, the tick in which it last became something else.
    changed: Vec<u32>,
    /// The highest of those.
    newest: u32,
}

impl Shown {
    fn part(&self, kind: usize) -> &[u8] {
        let start = kind.checked_sub(1).map_or(0, |before| self.ends[before]);
        &self.bytes[start as usize..self.ends[kind] as usize]
    }

    /// Writes what has changed since a tick: the name, which kinds, which of these it still
    /// has, and their values.
    fn write_record(&self, since: u32, record: &mut Vec<u8>) {
        write_number(record, u64::from(self.id));
        let kinds = || {
            self.changed
                .iter()
                .enumerate()
                .filter(|(_, tick)| **tick > since)
        };
        let included = kinds().fold(0, |bits, (kind, _)| bits | 1 << kind);
        write_number(record, included);
        // One bit for each of those included, so that it stays short.
        let mut has = 0_u64;
        for (i, (kind, _)) in kinds().enumerate() {
            has |= (self.present >> kind & 1) << i;
        }
        write_number(record, has);
        for (kind, _) in kinds() {
            record.extend_from_slice(self.part(kind));
        }
    }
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
struct Viewer {
    /// By the place in the list of entities.
    seen: Vec<Seen>,
    /// Messages sent to it, and those that it has confirmed.
    messages: u32,
    messages_confirmed: u32,
    /// The number of the last datagram. The first is 1.
    datagrams: u32,
    remembered: Vec<Sent>,
    /// Where the next tick goes on, so that everyone gets a turn.
    turn: usize,
}

impl Viewer {
    fn new() -> Self {
        Self {
            seen: Vec::new(),
            messages: 0,
            messages_confirmed: 0,
            datagrams: 0,
            remembered: (0..REMEMBERED).map(|_| Sent::default()).collect(),
            turn: 0,
        }
    }

    /// Takes in which messages and datagrams have arrived.
    fn confirm(&mut self, bytes: &[u8]) -> Read<()> {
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
}

/// Everything the server remembers from tick to tick.
#[derive(Resource, Debug, Default)]
pub struct Server {
    shown: Vec<Shown>,
    free: Vec<u32>,
    last_id: u32,
    viewers: HashMap<ClientId, Viewer>,
    last_run: Option<Tick>,
    fresh: Vec<Entity>,
    /// The components of one entity, before they are compared.
    bytes: Vec<u8>,
    ends: Vec<u32>,
    record: Vec<u8>,
    datagram: Vec<u8>,
}

pub fn receive(mut link: ResMut<ServerLink>, mut server: ResMut<Server>) {
    while let Some(event) = link.receive() {
        match event {
            ServerEvent::Joined(client, _) => {
                server.viewers.insert(client, Viewer::new());
            }
            ServerEvent::Left(client, _) => {
                server.viewers.remove(&client);
            }
            ServerEvent::Datagram(client, bytes) => {
                let viewer = server.viewers.get_mut(&client);
                if viewer.is_some_and(|viewer| viewer.confirm(&bytes).is_err()) {
                    link.disconnect(client, "it sent something damaged");
                }
            }
            // Commands come later.
            ServerEvent::Message(..) => {}
        }
    }
}

pub fn send(world: &mut World) {
    let registry = world.resource::<Registry>().clone();
    let settings = *world.resource::<ServerSettings>();
    let tick = world.resource::<TickTime>().tick as u32;
    let resend = world.resource::<TickTime>().delta;
    world.resource_scope(|world, mut server: Mut<Server>| {
        server.collect(world, &registry, tick);
        let link = world.resource::<ServerLink>();
        let server = &mut *server;
        for (&client, viewer) in &mut server.viewers {
            let trip = link.round_trip(client).unwrap_or_default();
            let mut out = Out {
                link,
                client,
                tick,
                // A confirmation needs so long, and one tick on each side.
                patience: (trip.as_secs_f32() / resend.as_secs_f32()).ceil() as u32 + 2,
                record: &mut server.record,
                datagram: &mut server.datagram,
            };
            out.messages(viewer, &server.shown);
            out.datagrams(viewer, &server.shown, settings.datagrams_per_tick);
        }
    });
}

impl Server {
    /// Brings `shown` up to date with the world.
    fn collect(&mut self, world: &mut World, registry: &Registry, tick: u32) {
        let mut fresh = std::mem::take(&mut self.fresh);
        let mut new = world.query_filtered::<Entity, (With<Replicated>, Without<NetId>)>();
        fresh.extend(new.iter(world));
        for entity in fresh.drain(..) {
            let place = self.free.pop().unwrap_or_else(|| {
                self.shown.push(Shown::default());
                self.shown.len() as u32 - 1
            });
            self.last_id += 1;
            world.entity_mut(entity).insert(NetId(self.last_id));
            let shown = &mut self.shown[place as usize];
            shown.entity = Some(entity);
            shown.id = self.last_id;
            shown.bytes.clear();
            shown.present = 0;
            shown.ends.clear();
            shown.ends.resize(registry.kinds.len(), 0);
            shown.changed.clear();
            shown.changed.resize(registry.kinds.len(), 0);
            shown.newest = 0;
        }
        self.fresh = fresh;

        let now = world.increment_change_tick();
        for (place, shown) in self.shown.iter_mut().enumerate() {
            let Some(entity) = shown.entity else { continue };
            let entity = world.get_entity(entity).ok();
            let Some(entity) = entity.filter(|e| e.contains::<Replicated>()) else {
                *shown = Shown {
                    bytes: std::mem::take(&mut shown.bytes),
                    ends: std::mem::take(&mut shown.ends),
                    changed: std::mem::take(&mut shown.changed),
                    ..Shown::default()
                };
                self.free.push(place as u32);
                continue;
            };
            let mut has = 0;
            let mut is_changed = shown.newest == 0;
            for (i, kind) in registry.kinds.iter().enumerate() {
                let mut count = 0;
                for &component in &kind.watched {
                    if let Some(ticks) = entity.get_change_ticks_by_id(component) {
                        count += 1;
                        is_changed |= self.last_run.is_none_or(|last| ticks.is_changed(last, now));
                    }
                }
                has |= u64::from(count == kind.watched.len()) << i;
            }
            if !is_changed && has == shown.present {
                continue;
            }
            self.bytes.clear();
            self.ends.clear();
            let mut present = 0;
            for (i, kind) in registry.kinds.iter().enumerate() {
                present |= u64::from((kind.write)(entity, &mut self.bytes)) << i;
                self.ends.push(self.bytes.len() as u32);
            }
            for i in 0..registry.kinds.len() {
                let start = i.checked_sub(1).map_or(0, |before| self.ends[before]);
                let part = &self.bytes[start as usize..self.ends[i] as usize];
                // Something can be written without becoming something else.
                if (present ^ shown.present) >> i & 1 == 1 || part != shown.part(i) {
                    shown.changed[i] = tick;
                    shown.newest = tick;
                }
            }
            // One without any components has to appear as well.
            shown.newest = shown.newest.max(1);
            shown.present = present;
            std::mem::swap(&mut shown.bytes, &mut self.bytes);
            std::mem::swap(&mut shown.ends, &mut self.ends);
        }
        self.last_run = Some(now);
    }
}

/// What goes to one client in one tick.
struct Out<'a> {
    link: &'a ServerLink,
    client: ClientId,
    tick: u32,
    patience: u32,
    record: &'a mut Vec<u8>,
    datagram: &'a mut Vec<u8>,
}

impl Out<'_> {
    fn message(&mut self, viewer: &mut Viewer) {
        viewer.messages += 1;
        // If it does not keep up, it is disconnected.
        let _ = self
            .link
            .send(self.client, Bytes::copy_from_slice(self.record));
    }

    /// Entities that appear and disappear.
    fn messages(&mut self, viewer: &mut Viewer, all: &[Shown]) {
        viewer.seen.resize(all.len(), Seen::default());
        for (place, shown) in all.iter().enumerate() {
            let seen = viewer.seen[place];
            if seen.id == shown.id {
                continue;
            }
            if seen.id != 0 {
                self.record.clear();
                self.record.push(DESPAWN);
                write_number(self.record, u64::from(seen.id));
                self.message(viewer);
            }
            if shown.id != 0 {
                self.record.clear();
                self.record.push(SPAWN);
                self.record.extend(self.tick.to_le_bytes());
                shown.write_record(0, self.record);
                self.message(viewer);
            }
            viewer.seen[place] = Seen {
                id: shown.id,
                spawned_by: viewer.messages,
                confirmed: self.tick,
                sent: self.tick,
            };
        }
    }

    /// What has changed about the others.
    fn datagrams(&mut self, viewer: &mut Viewer, all: &[Shown], mut left: u32) {
        let Some(room) = self.link.max_datagram(self.client) else {
            return;
        };
        self.begin(viewer);
        let start = viewer.turn;
        for i in 0..all.len() {
            let place = (start + i) % all.len();
            let (shown, seen) = (&all[place], viewer.seen[place]);
            let is_known = seen.id != 0 && seen.spawned_by <= viewer.messages_confirmed;
            // All of it is under way, and may only not have been confirmed yet.
            let is_sent = seen.sent >= shown.newest && self.tick - seen.sent < self.patience;
            if !is_known || shown.newest <= seen.confirmed || is_sent {
                continue;
            }
            self.record.clear();
            shown.write_record(seen.confirmed, self.record);
            if HEADER + self.record.len() > room {
                // It fits into no datagram. A message is slower, but arrives.
                self.record.insert(0, UPDATE);
                self.record.splice(1..1, self.tick.to_le_bytes());
                self.message(viewer);
                viewer.seen[place].confirmed = self.tick;
                viewer.seen[place].sent = self.tick;
                continue;
            }
            if self.datagram.len() + self.record.len() > room {
                self.finish(viewer);
                left -= 1;
                if left == 0 {
                    viewer.turn = place;
                    return;
                }
                self.begin(viewer);
            }
            self.datagram.extend_from_slice(self.record);
            viewer.seen[place].sent = self.tick;
            let number = viewer.datagrams as usize;
            viewer.remembered[number % REMEMBERED]
                .entities
                .push((place as u32, shown.id));
        }
        // Also without records: the client learns the tick.
        self.finish(viewer);
    }

    fn begin(&mut self, viewer: &mut Viewer) {
        viewer.datagrams += 1;
        let number = viewer.datagrams;
        let sent = &mut viewer.remembered[number as usize % REMEMBERED];
        sent.number = number;
        sent.tick = self.tick;
        sent.entities.clear();
        self.datagram.clear();
        self.datagram.extend(number.to_le_bytes());
        self.datagram.extend(self.tick.to_le_bytes());
    }

    fn finish(&mut self, _viewer: &Viewer) {
        // If it is lost here or on the way, it is not confirmed and sent again.
        let datagram = Bytes::copy_from_slice(self.datagram);
        let _ = self.link.send_datagram(self.client, datagram);
    }
}
