//! What a server knows about its entities and its clients.

use ae_gem_net::{ClientId, PlayerId, ServerEvent, ServerLink};
use astra_engine::ecs::change_detection::Tick;
use astra_engine::ecs::system::SystemParam;
use astra_engine::ecs::tasks::{ComputeTaskPool, TaskPool};
use astra_engine::prelude::*;
use astra_engine::world::Position;

use crate::grid::{Grid, Spot};
use crate::message::{Outgoing, ToPlayers};
use crate::registry::Registry;
use crate::viewer::{Scene, Viewer};
use crate::wire::write_number;
use crate::{NetId, Replicated};

/// What a server may send.
#[derive(Resource, Clone, Copy, Debug)]
pub struct ServerSettings {
    /// Bytes to one client per second, on average, with what the network adds to each
    /// datagram. What has to wait is sent later, with the values that it has then.
    pub bytes_per_second: u32,
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            bytes_per_second: 32 * 1024,
        }
    }
}

/// A client, as an entity of the server. It is there while the client is connected.
///
/// Give it a [`Viewpoint`], or the client only sees entities without a place.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[component(immutable)]
pub struct Player {
    /// The connection.
    pub client: ClientId,
    /// Who it is.
    pub id: PlayerId,
}

/// From where a [`Player`] sees the world. The game moves it.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Viewpoint {
    /// What is near this is updated more often.
    pub position: Position,
    /// Entities appear within this distance, and disappear a tenth further away. Height does
    /// not count.
    pub radius: f32,
}

/// The groups that a [`Player`] belongs to, with one bit for each. For example teams.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Groups(pub u64);

/// Only players with one of these [`Groups`] get to know about this entity. Without it,
/// everyone does. To the others nothing is sent, so a modified client cannot show it.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Audience(pub u64);

/// An entity as clients see it.
#[derive(Debug, Default)]
pub struct Shown {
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
    pub fn write_record(&self, since: u32, record: &mut Vec<u8>) {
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

/// Everything the server remembers from tick to tick.
#[derive(Resource, Debug, Default)]
pub struct Server {
    shown: Vec<Shown>,
    /// For each of `shown`.
    spots: Vec<Spot>,
    grid: Grid,
    free: Vec<u32>,
    last_id: u32,
    /// Sorted by their connection.
    viewers: Vec<Viewer>,
    last_run: Option<Tick>,
    fresh: Vec<Entity>,
    /// Not replicated any more.
    hidden: Vec<Entity>,
    /// The components of one entity, before they are compared.
    bytes: Vec<u8>,
    ends: Vec<u32>,
}

pub fn receive(world: &mut World) {
    let delta = world.resource::<TickTime>().delta.as_secs_f32();
    world.resource_scope(|world, registry: Mut<Registry>| {
        for channel in &registry.commands {
            (channel.update)(world);
        }
        world.resource_scope(|world, mut server: Mut<Server>| {
            for viewer in &mut server.viewers {
                viewer.allow_commands(&registry, delta);
            }
            while let Some(event) = world.resource_mut::<ServerLink>().receive() {
                server.take(world, &registry, event);
            }
        });
    });
}

/// Finds entities that players name in their commands.
#[derive(SystemParam)]
pub struct Sight<'w> {
    server: Res<'w, Server>,
}

impl Sight<'_> {
    /// The entity with this name, if this client sees it. Others can only be guessed, and a
    /// rule that takes them would tell players about what is hidden.
    ///
    /// It can have been despawned since the end of the last tick.
    pub fn entity(&self, client: ClientId, id: NetId) -> Option<Entity> {
        let i = self.server.find(client).ok()?;
        let place = self.server.viewers[i].place_of(id.0)?;
        self.server.shown[place as usize].entity
    }
}

fn disconnect(world: &World, client: ClientId) {
    let link = world.resource::<ServerLink>();
    link.disconnect(client, "it sent something damaged");
}

/// Clients that one thread takes at a time. Fewer are not worth waking one.
const TOGETHER: usize = 8;

pub fn send(world: &mut World) {
    world.resource_scope(|world, registry: Mut<Registry>| {
        world.resource_scope(|world, mut events: Mut<ToPlayers>| {
            events.sort(&registry);
            send_all(world, &registry, &events.waiting);
            events.waiting.clear();
        });
    });
}

fn send_all(world: &mut World, registry: &Registry, events: &[Outgoing]) {
    let time = *world.resource::<TickTime>();
    let settings = *world.resource::<ServerSettings>();
    world.resource_scope(|world, mut server: Mut<Server>| {
        server.collect(world, registry, time.tick as u32);
        let server = &mut *server;
        server.grid.build(&server.spots);
        for viewer in &mut server.viewers {
            viewer.eye = world.get::<Viewpoint>(viewer.entity).copied();
            viewer.groups = world
                .get::<Groups>(viewer.entity)
                .map_or(0, |groups| groups.0);
        }
        let scene = Scene {
            shown: &server.shown,
            spots: &server.spots,
            grid: &server.grid,
            link: world.resource::<ServerLink>(),
            events,
            tick: time.tick as u32,
            delta: time.delta.as_secs_f32(),
            bytes_per_second: settings.bytes_per_second as f32,
        };
        if server.viewers.len() <= TOGETHER {
            return server
                .viewers
                .iter_mut()
                .for_each(|viewer| viewer.serve(&scene));
        }
        ComputeTaskPool::get_or_init(TaskPool::default).scope(|scope| {
            for viewers in server.viewers.chunks_mut(TOGETHER) {
                let scene = &scene;
                scope.spawn(
                    async move { viewers.iter_mut().for_each(|viewer| viewer.serve(scene)) },
                );
            }
        });
    });
}

impl Server {
    /// Where a client is among the viewers, or would be.
    fn find(&self, client: ClientId) -> Result<usize, usize> {
        self.viewers.binary_search_by_key(&client, |v| v.client)
    }

    fn take(&mut self, world: &mut World, registry: &Registry, event: ServerEvent) {
        match event {
            ServerEvent::Joined(client, id) => {
                let entity = world.spawn(Player { client, id }).id();
                let (Ok(i) | Err(i)) = self.find(client);
                let mut viewer = Viewer::new(client, id, entity);
                // A second's worth, as for the others.
                viewer.allow_commands(registry, 1.0);
                self.viewers.insert(i, viewer);
            }
            ServerEvent::Left(client, _) => {
                if let Ok(i) = self.find(client) {
                    let viewer = self.viewers.remove(i);
                    if let Ok(player) = world.get_entity_mut(viewer.entity) {
                        player.despawn();
                    }
                }
            }
            ServerEvent::Datagram(client, bytes) => {
                if let Ok(i) = self.find(client)
                    && self.viewers[i].confirm(&bytes).is_err()
                {
                    disconnect(world, client);
                }
            }
            ServerEvent::Message(client, bytes) => {
                if let Ok(i) = self.find(client)
                    && self.viewers[i].command(world, registry, &bytes).is_err()
                {
                    disconnect(world, client);
                }
            }
        }
    }

    /// Brings `shown` up to date with the world.
    fn collect(&mut self, world: &mut World, registry: &Registry, tick: u32) {
        let mut fresh = std::mem::take(&mut self.fresh);
        let mut new = world.query_filtered::<Entity, (With<Replicated>, Without<NetId>)>();
        fresh.extend(new.iter(world));
        for entity in fresh.drain(..) {
            let place = self.free.pop().unwrap_or_else(|| {
                self.shown.push(Shown::default());
                self.spots.push(Spot::default());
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
            let there = world.get_entity(entity).ok();
            let Some(entity) = there.filter(|e| e.contains::<Replicated>()) else {
                self.hidden.push(entity);
                self.spots[place] = Spot::default();
                *shown = Shown {
                    bytes: std::mem::take(&mut shown.bytes),
                    ends: std::mem::take(&mut shown.ends),
                    changed: std::mem::take(&mut shown.changed),
                    ..Shown::default()
                };
                self.free.push(place as u32);
                continue;
            };
            let spot = &mut self.spots[place];
            spot.id = shown.id;
            spot.audience = entity.get::<Audience>().map(|audience| audience.0);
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
            let at = entity.get::<Sector>().zip(entity.get::<Transform>());
            spot.at = at.map(|(sector, transform)| Position {
                sector: *sector,
                local: transform.translation,
            });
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
            spot.newest = shown.newest;
            shown.present = present;
            std::mem::swap(&mut shown.bytes, &mut self.bytes);
            std::mem::swap(&mut shown.ends, &mut self.ends);
        }
        for entity in self.hidden.drain(..) {
            // So that it is new when it is marked again.
            if let Ok(mut entity) = world.get_entity_mut(entity) {
                entity.remove::<NetId>();
            }
        }
        self.last_run = Some(now);
    }
}
