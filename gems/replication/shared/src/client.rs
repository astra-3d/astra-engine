//! What a client makes of it.

use std::collections::HashMap;

use ae_gem_net::{ClientEvent, ClientLink};
use astra_engine::prelude::*;

use crate::drive::write_all_inputs;
use crate::message::ToServer;
use crate::registry::{Registry, check_kinds};
use crate::viewer::{DESPAWN, EVENT, SPAWN, UPDATE};
use crate::wire::{Damaged, Read, Reader, write_number};
use crate::{NetId, Replicated};

/// The entities of the server that this client knows.
#[derive(Resource, Debug, Default)]
pub struct Known {
    entities: HashMap<u32, Remote>,
    tick: u32,
}

#[derive(Debug)]
struct Remote {
    entity: Entity,
    /// For each kind of component, the tick of the server that it is from. One for the whole
    /// entity is not enough: a message with one component can arrive after a datagram that is
    /// newer and has only another.
    ticks: Box<[u32]>,
}

impl Known {
    /// The entity with this name.
    pub fn entity(&self, id: NetId) -> Option<Entity> {
        self.entities.get(&id.0).map(|remote| remote.entity)
    }

    /// The newest tick of the server that has arrived.
    pub fn server_tick(&self) -> u32 {
        self.tick
    }
}

#[derive(Resource, Debug, Default)]
pub struct Client {
    /// Messages that have been taken in.
    messages: u32,
    /// The highest number of a datagram, and a bit for each of the 64 before it.
    newest: u32,
    before: u64,
    confirmation: Vec<u8>,
}

impl Client {
    /// Remembers a datagram. False if it came before, or too late to say so.
    fn note(&mut self, number: u32) -> bool {
        if number > self.newest {
            let steps = number - self.newest;
            let before = self.before.checked_shl(steps).unwrap_or(0);
            let last = 1_u64.checked_shl(steps - 1).unwrap_or(0);
            self.before = before | if self.newest > 0 { last } else { 0 };
            self.newest = number;
            return true;
        }
        let back = self.newest - number;
        if back == 0 || back > 64 {
            return false;
        }
        let bit = 1 << (back - 1);
        let is_new = self.before & bit == 0;
        self.before |= bit;
        is_new
    }
}

pub fn receive(world: &mut World) {
    world.resource_scope(|world, registry: Mut<Registry>| receive_all(world, &registry));
}

fn receive_all(world: &mut World, registry: &Registry) {
    for channel in &registry.events {
        (channel.update)(world);
    }
    world.resource_scope(|world, mut client: Mut<Client>| {
        world.resource_scope(|world, mut known: Mut<Known>| {
            while let Some(event) = world.resource_mut::<ClientLink>().receive() {
                let taken = match event {
                    ClientEvent::Joined(_) | ClientEvent::Moved => {
                        *client = Client::default();
                        // They name things of the last world.
                        world.resource_mut::<ToServer>().forget();
                        // Those of another connection or world. This one has names of its own.
                        for (_, remote) in std::mem::take(&mut *known).entities {
                            remove(world, remote.entity);
                        }
                        Ok(())
                    }
                    ClientEvent::Closed(reason) => {
                        log::info!(reason, "disconnected from the server");
                        Ok(())
                    }
                    ClientEvent::Message(bytes) => {
                        client.messages += 1;
                        message(world, registry, &mut known, &bytes)
                    }
                    ClientEvent::Datagram(bytes) => {
                        datagram(world, registry, &mut client, &mut known, &bytes)
                    }
                };
                if taken.is_err() {
                    log::error!("the server sent something damaged");
                }
            }
        });
    });
}

/// Tells the server what has arrived, and what the player does.
pub fn confirm(world: &mut World) {
    world.resource_scope(|world, mut client: Mut<Client>| {
        let Client {
            messages,
            newest,
            before,
            ref mut confirmation,
        } = *client;
        confirmation.clear();
        write_number(confirmation, u64::from(messages));
        write_number(confirmation, u64::from(newest));
        confirmation.extend(before.to_le_bytes());
        let drives = &world.resource::<Registry>().drives;
        write_all_inputs(drives, world, confirmation);
        // Every tick, so that it does not matter when one gets lost.
        let _ = world.resource::<ClientLink>().send_datagram(confirmation);
    });
}

/// The highest tick that counts. After it there is room, so that nobody who calculates with
/// ticks has to think of the end. At 60 ticks per second it comes after two years.
const LAST_TICK: u32 = u32::MAX - (1 << 24);

fn read_tick(from: &mut Reader) -> Read<u32> {
    let tick = u32::from_le_bytes(from.bytes()?);
    if tick > LAST_TICK {
        return Err(Damaged);
    }
    Ok(tick)
}

fn message(world: &mut World, registry: &Registry, known: &mut Known, bytes: &[u8]) -> Read<()> {
    let mut from = Reader(bytes);
    let tick = read_tick(&mut from)?;
    while !from.is_empty() {
        entry(world, registry, known, &mut from, tick)?;
    }
    Ok(())
}

fn entry(
    world: &mut World,
    registry: &Registry,
    known: &mut Known,
    from: &mut Reader,
    tick: u32,
) -> Read<()> {
    match from.byte()? {
        SPAWN => {
            let id = Reader(from.0).small()?;
            let remote = Remote {
                entity: world.spawn((Replicated, NetId(id))).id(),
                ticks: vec![0; registry.kinds.len()].into(),
            };
            if let Some(old) = known.entities.insert(id, remote) {
                remove(world, old.entity);
            }
            record(world, registry, known, from, tick)
        }
        DESPAWN => {
            if let Some(remote) = known.entities.remove(&from.small()?) {
                remove(world, remote.entity);
            }
            Ok(())
        }
        UPDATE => record(world, registry, known, from, tick),
        EVENT => {
            let index = from.number()? as usize;
            let channel = registry.events.get(index).ok_or(Damaged)?;
            (channel.read)(world, None, from)
        }
        _ => Err(Damaged),
    }
}

fn datagram(
    world: &mut World,
    registry: &Registry,
    client: &mut Client,
    known: &mut Known,
    bytes: &[u8],
) -> Read<()> {
    let mut from = Reader(bytes);
    let number = u32::from_le_bytes(from.bytes()?);
    let tick = read_tick(&mut from)?;
    if !client.note(number) {
        return Ok(());
    }
    known.tick = known.tick.max(tick);
    while !from.is_empty() {
        record(world, registry, known, &mut from, tick)?;
    }
    Ok(())
}

/// The game may have been faster.
fn remove(world: &mut World, entity: Entity) {
    if let Ok(entity) = world.get_entity_mut(entity) {
        entity.despawn();
    }
}

/// Reads what has changed about an entity. Components that are there from a newer tick stay.
fn record(
    world: &mut World,
    registry: &Registry,
    known: &mut Known,
    from: &mut Reader,
    tick: u32,
) -> Read<()> {
    let id = from.small()?;
    if id == 0 {
        return own_state(world, registry, known, from, tick);
    }
    let kinds = from.number()?;
    let mut has = from.number()?;
    check_kinds(registry, kinds)?;
    // It can be gone, by a message that was faster or because the game removed it.
    let mut target = known.entities.get_mut(&id).and_then(|remote| {
        let entity = world.get_entity_mut(remote.entity).ok()?;
        Some((entity, &mut remote.ticks))
    });
    for (i, kind) in registry.kinds.iter().enumerate() {
        if kinds >> i & 1 == 0 {
            continue;
        }
        let is_there = has & 1 == 1;
        has >>= 1;
        match &mut target {
            Some((entity, ticks)) if tick > ticks[i] => {
                ticks[i] = tick;
                if is_there {
                    (kind.apply)(entity, from, tick)?;
                } else {
                    (kind.remove)(entity);
                }
            }
            _ if is_there => (kind.skip)(from)?,
            _ => {}
        }
    }
    Ok(())
}

/// Reads the exact state of the entity that this client moves.
fn own_state(
    world: &mut World,
    registry: &Registry,
    known: &mut Known,
    from: &mut Reader,
    tick: u32,
) -> Read<()> {
    let id = from.small()?;
    let kind = registry.drives.get(from.byte()? as usize).ok_or(Damaged)?;
    let place = registry.place();
    let remote = known.entities.get_mut(&id);
    let remote = remote.filter(|remote| tick > remote.ticks[place]);
    let entity = remote.and_then(|remote| {
        world.get_entity(remote.entity).ok()?;
        // Older places of it do not count any more.
        remote.ticks[place] = tick;
        Some(remote.entity)
    });
    (kind.read_state)(world, entity, tick, from)
}
