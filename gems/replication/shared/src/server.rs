//! What a server knows about its entities and its clients.

use ae_gem_net::{ClientId, PlayerId, ServerEvent, ServerLink};
use astra_engine::ecs::change_detection::Tick;
use astra_engine::ecs::system::SystemParam;
use astra_engine::ecs::tasks::{ComputeTaskPool, TaskPool};
use astra_engine::ecs::world::EntityRef;
use astra_engine::prelude::*;
use astra_engine::world::Position;

use crate::drive::DrivenBy;
use crate::grid::{Grid, Point, Spot};
use crate::luggage::{self, Leaving, Refused};
use crate::message::{Outgoing, ToPlayers};
use crate::registry::Registry;
use crate::viewer::{Moved, Scene, Viewer};
use crate::wire::write_number;
use crate::{NetId, Replicated};

/// What a server may send.
#[derive(Resource, Clone, Copy, Debug)]
pub struct ServerSettings {
    /// Bytes to one client per second, on average, with what the network adds to each
    /// datagram. What has to wait is sent later, with the values that it has then.
    pub bytes_per_second: u32,
    /// How much more often there is news about what is right at the [`Viewpoint`] than about
    /// what is at the edge of its radius, about. At 1 the distance does not count.
    pub focus: f32,
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            bytes_per_second: 32 * 1024,
            focus: 10.0,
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

/// To whom an entity belongs. They get the components that are for its owner.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner(pub PlayerId);

/// Players with one of these [`Groups`] get the components of this entity that are for
/// allies. It does not decide who sees the entity: that is [`Audience`].
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Allies(pub u64);

/// How much more urgent news about this entity are than about others at the same distance.
/// Without it, 1. For example 10 for the boss that everyone fights.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Importance(pub f32);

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
    pub owner: Option<PlayerId>,
    pub allies: u64,
    /// Something has changed that may only be told later.
    is_pending: bool,
}

impl Shown {
    fn part(&self, kind: usize) -> &[u8] {
        let start = kind.checked_sub(1).map_or(0, |before| self.ends[before]);
        &self.bytes[start as usize..self.ends[kind] as usize]
    }

    /// The last tick in which one of these kinds changed.
    pub fn newest_of(&self, kinds: u64) -> u32 {
        let changed = self.changed.iter().enumerate();
        let changed = changed.filter(|(kind, _)| kinds >> kind & 1 == 1);
        changed.map(|(_, tick)| *tick).max().unwrap_or(0).max(1)
    }

    /// Writes what has changed since a tick, of the kinds that may be named: the name of the
    /// entity, which kinds, which of these it still has, and their values. It seems not to
    /// have those that are not `visible`.
    pub fn write_record(&self, since: u32, named: u64, visible: u64, record: &mut Vec<u8>) {
        write_number(record, u64::from(self.id));
        let kinds = || {
            let changed = self.changed.iter().enumerate();
            let changed = changed.filter(|(kind, _)| named >> kind & 1 == 1);
            changed.filter(|(_, tick)| **tick > since)
        };
        let included = kinds().fold(0, |bits, (kind, _)| bits | 1 << kind);
        write_number(record, included);
        // One bit for each of those included, so that it stays short.
        let present = self.present & visible;
        let mut has = 0_u64;
        for (i, (kind, _)) in kinds().enumerate() {
            has |= (present >> kind & 1) << i;
        }
        write_number(record, has);
        for (kind, _) in kinds().filter(|(kind, _)| present >> kind & 1 == 1) {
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
    /// Places of entities that are new in this tick.
    born: Vec<u32>,
    /// Spreads the work of the viewers over the ticks.
    next_phase: u32,
    /// They go to another world at the end of this tick.
    leaving: Vec<ClientId>,
    /// Not replicated any more.
    hidden: Vec<Entity>,
    /// The components of one entity, before they are compared.
    bytes: Vec<u8>,
    ends: Vec<u32>,
}

pub fn receive(world: &mut World) {
    let delta = world.resource::<TickTime>().delta.as_secs_f32();
    world.resource_mut::<Messages<Refused>>().update();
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
        world.resource_scope(|world, mut server: Mut<Server>| {
            while let Some(client) = server.leaving.pop() {
                server.let_go(world, &registry, client);
            }
        });
    });
}

fn send_all(world: &mut World, registry: &Registry, events: &[Outgoing]) {
    let time = *world.resource::<TickTime>();
    let settings = *world.resource::<ServerSettings>();
    world.resource_scope(|world, mut server: Mut<Server>| {
        server.collect(world, registry, time.tick as u32, time.delta.as_secs_f32());
        let server = &mut *server;
        server.grid.build(&server.spots);
        server.find_driven(world, registry);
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
            born: &server.born,
            circles: registry.circles(),
            place: 1 << registry.place(),
            link: world.resource::<ServerLink>(),
            events,
            tick: time.tick as u32,
            delta: time.delta.as_secs_f32(),
            bytes_per_second: settings.bytes_per_second as f32,
            nearest: 1.0 / (settings.focus - 1.0).max(0.001),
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

    /// Finds what each client moves, and writes down its state.
    fn find_driven(&mut self, world: &mut World, registry: &Registry) {
        for viewer in &mut self.viewers {
            viewer.driven = None;
        }
        if registry.drives.is_empty() {
            return;
        }
        let mut driven = world.query::<(EntityRef, &DrivenBy, &NetId)>();
        for (entity, by, id) in driven.iter(world) {
            let mut kinds = registry.drives.iter();
            let kind = kinds.position(|kind| entity.contains_id(kind.component));
            let (Some(kind), Ok(i)) = (kind, self.find(by.0)) else {
                continue;
            };
            let viewer = &mut self.viewers[i];
            // The oldest, if there are several, so that it does not alternate.
            if viewer.driven.is_some_and(|driven| driven.id < id.0) {
                continue;
            }
            viewer.driven = Some(Moved {
                entity: entity.id(),
                id: id.0,
                kind,
            });
            viewer.own_state.clear();
            // No entity has the name 0.
            viewer.own_state.push(0);
            write_number(&mut viewer.own_state, id.0.into());
            viewer.own_state.push(kind as u8);
            (registry.drives[kind].write_state)(entity, &mut viewer.own_state);
        }
    }

    /// Hands over a player with all that travels. In the same moment it is gone from here.
    fn let_go(&mut self, world: &mut World, registry: &Registry, client: ClientId) {
        let Ok(i) = self.find(client) else { return };
        let viewer = self.viewers.remove(i);
        let mut bytes = Vec::new();
        if let Ok(player) = world.get_entity_mut(viewer.entity) {
            bytes = luggage::pack(EntityRef::from(&player), registry, viewer.allowed());
            player.despawn();
        }
        let mut link = world.resource_mut::<ServerLink>();
        link.hand_over(client, bytes.into());
    }

    fn take(&mut self, world: &mut World, registry: &Registry, event: ServerEvent) {
        match event {
            ServerEvent::Joined(client, id, luggage) => {
                let mut player = world.spawn(Player { client, id });
                let luggage = luggage::read(&luggage);
                let allowed = luggage.map(|luggage| {
                    luggage::unpack(&mut player, registry, luggage.pieces);
                    luggage.allowed
                });
                let entity = player.id();
                let (Ok(i) | Err(i)) = self.find(client);
                let mut viewer = Viewer::new(client, id, entity, self.next_phase);
                self.next_phase = self.next_phase.wrapping_add(1);
                match allowed {
                    Some(allowed) => viewer.set_allowed(allowed),
                    // A second's worth, as for the others.
                    None => viewer.allow_commands(registry, 1.0),
                }
                viewer.allow_commands(registry, 0.0);
                self.viewers.insert(i, viewer);
            }
            ServerEvent::Left(client, _) => self.let_go(world, registry, client),
            ServerEvent::Leaving(client) => {
                if let Ok(i) = self.find(client) {
                    self.leaving.push(client);
                    if let Ok(mut player) = world.get_entity_mut(self.viewers[i].entity) {
                        player.insert(Leaving);
                    }
                }
            }
            ServerEvent::Refused(client, to) => {
                if let Ok(i) = self.find(client) {
                    let player = self.viewers[i].entity;
                    world.write_message(Refused { player, to });
                }
            }
            ServerEvent::Datagram(client, bytes) => {
                if let Ok(i) = self.find(client)
                    && self.viewers[i]
                        .take_datagram(world, registry, &bytes)
                        .is_err()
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
    fn collect(&mut self, world: &mut World, registry: &Registry, tick: u32, delta: f32) {
        self.born.clear();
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
            self.born.push(place);
        }
        self.fresh = fresh;

        let [everyone, ..] = registry.circles();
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
            let audience = entity.get::<Audience>();
            spot.is_for_everyone = audience.is_none();
            spot.audience = audience.map_or(0, |audience| audience.0);
            spot.importance = entity.get::<Importance>().map_or(1.0, |it| it.0.max(0.0));
            shown.owner = entity.get::<Owner>().map(|owner| owner.0);
            shown.allies = entity.get::<Allies>().map_or(0, |allies| allies.0);
            let is_driven = entity.contains::<DrivenBy>();
            spot.has_circle = is_driven || shown.owner.is_some() || shown.allies != 0;
            let mut has = 0;
            let mut is_changed = shown.newest == 0 || shown.is_pending;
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
            spot.has_place = at.is_some();
            if let Some((sector, transform)) = at {
                spot.at = Point::from(Position {
                    sector: *sector,
                    local: transform.translation,
                });
            }
            self.bytes.clear();
            self.ends.clear();
            shown.is_pending = false;
            let mut present = 0;
            for (i, kind) in registry.kinds.iter().enumerate() {
                let start = self.bytes.len();
                present |= u64::from((kind.write)(entity, &mut self.bytes)) << i;
                // Something can be written without becoming something else.
                let comes_or_goes = (present ^ shown.present) >> i & 1 == 1;
                if comes_or_goes || self.bytes[start..] != *shown.part(i) {
                    let pause = kind
                        .rules
                        .per_second
                        .map_or(0.0, |most| 1.0 / (most * delta));
                    let is_too_soon = ((tick - shown.changed[i]) as f32) < pause - 0.5;
                    if is_too_soon && !comes_or_goes {
                        self.bytes.truncate(start);
                        self.bytes.extend_from_slice(shown.part(i));
                        shown.is_pending = true;
                    } else {
                        shown.changed[i] = tick;
                        shown.newest = tick;
                    }
                }
                self.ends.push(self.bytes.len() as u32);
            }
            // One without any components has to appear as well.
            shown.newest = shown.newest.max(1);
            spot.newest = shown.newest_of(everyone);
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
