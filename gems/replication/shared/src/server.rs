//! What a server knows about its entities and its clients.

use std::time::Duration;

use ae_gem_net::{ClientId, PlayerId, ServerEvent, ServerLink, WorldId};
use astra_engine::app::TickAge;
use astra_engine::ecs::change_detection::Tick;
use astra_engine::ecs::system::SystemParam;
use astra_engine::ecs::tasks::{ComputeTaskPool, TaskPool};
use astra_engine::ecs::world::EntityRef;
use astra_engine::prelude::*;
use astra_engine::world::Position;

use crate::crossing::{Crossed, Crossing, Traveller, pack_entity, unpack_entity};
use crate::drive::DrivenBy;
use crate::grid::{Grid, Point, Spot};
use crate::luggage::{self, Leaving, Luggage, Refused};
use crate::message::{Outgoing, ToPlayers};
use crate::region::{Picture, Places, Record, Region, Roams};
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
    /// How often it has gone over a border.
    moves: u32,
    /// If it belongs to a neighbour: the last tick here in which that has shown it.
    seen: u32,
    /// It was given away, and is shown until this tick even if nobody has it yet.
    until: u32,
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
    /// Where each name is in `shown`.
    places: Places,
    /// Places of entities that belong to neighbours.
    foreign: Vec<u32>,
    /// For each neighbour, the tick of its last picture.
    pictures: Vec<(u64, u32)>,
    last_id: u32,
    /// Sorted by their connection.
    viewers: Vec<Viewer>,
    last_run: Option<Tick>,
    fresh: Vec<Entity>,
    /// Places of entities that are new in this tick.
    born: Vec<u32>,
    /// Spreads the work of the viewers over the ticks.
    next_phase: u32,
    /// They go to another world at the end of this tick, and whether it is over a border.
    leaving: Vec<(ClientId, bool)>,
    /// What waits for the next tick, for clients whose next tick has not come yet.
    early: Vec<ServerEvent>,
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
            if let Some(region) = world.get_resource::<Region>() {
                for traveller in region.arrivals() {
                    server.arrive(world, &registry, &traveller, 0, None);
                }
            }
            for event in std::mem::take(&mut server.early) {
                server.take(world, &registry, event);
            }
            while let Some(event) = world.resource_mut::<ServerLink>().receive() {
                if let Some(event) = server.wait(world, &registry, event) {
                    server.take(world, &registry, event);
                }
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

/// Whom it is about.
fn about(event: &ServerEvent) -> ClientId {
    match *event {
        ServerEvent::Joined(client, ..)
        | ServerEvent::Left(client, _)
        | ServerEvent::Leaving(client, _)
        | ServerEvent::Refused(client, _)
        | ServerEvent::Message(client, _)
        | ServerEvent::Datagram(client, _) => client,
    }
}

/// When this tick was due, in the time that all worlds share.
fn due(world: &World) -> Duration {
    let age = world.resource::<TickAge>().0;
    world.resource::<ServerLink>().time().saturating_sub(age)
}

fn period(world: &World) -> Duration {
    world.resource::<TickTime>().delta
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
            while let Some((client, crosses)) = server.leaving.pop() {
                server.let_go(world, &registry, client, crosses);
            }
            server.let_roam(world, &registry);
        });
    });
}

/// Players whose character is behind the border go to the next region.
pub fn cross_borders(
    region: Res<Region>,
    link: Res<ServerLink>,
    time: Res<TickTime>,
    driven: Query<(&DrivenBy, &Sector, &Transform)>,
    players: Query<(&Player, &Crossed)>,
) {
    let second = (1.0 / time.delta.as_secs_f32()) as u32;
    for (by, sector, transform) in &driven {
        let Some(to) = region.next(Position::new(*sector, transform.translation)) else {
            continue;
        };
        // Not back at once, so that nobody keeps the server busy with it.
        let has_just_come = |(player, crossed): (&Player, &Crossed)| {
            player.client == by.0 && (time.tick as u32) < crossed.at + second
        };
        if !players.iter().any(has_just_come) {
            link.cross(by.0, to);
        }
    }
}

fn send_all(world: &mut World, registry: &Registry, events: &[Outgoing]) {
    let time = *world.resource::<TickTime>();
    let settings = *world.resource::<ServerSettings>();
    world.resource_scope(|world, mut server: Mut<Server>| {
        let mut region = world.remove_resource::<Region>();
        if let Some(region) = &mut region {
            region.join(*world.resource::<WorldId>(), registry);
        }
        let tick = time.tick as u32;
        let delta = time.delta.as_secs_f32();
        server.collect(world, registry, region.as_mut(), tick, delta);
        if let Some(region) = region {
            server.look_over(&region, registry, tick);
            region.publish(server.picture(&region, tick));
            world.insert_resource(region);
        }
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
    fn let_go(&mut self, world: &mut World, registry: &Registry, client: ClientId, crosses: bool) {
        let Ok(i) = self.find(client) else { return };
        let viewer = self.viewers.remove(i);
        let crossing = crosses.then(|| {
            let tick = world.resource::<TickTime>().tick as u32;
            let mut memory = viewer.remember(tick, due(world));
            memory.seen.clone_from(&self.pictures);
            let mut crossing = Crossing::pack(world, registry, client, viewer.entity, memory);
            if world.contains_resource::<Region>() {
                let give = |traveller| self.give_away(traveller, tick, period(world));
                crossing.travellers.iter_mut().for_each(give);
            }
            crossing
        });
        let mut bytes = Vec::new();
        if let Ok(player) = world.get_entity_mut(viewer.entity) {
            bytes = luggage::pack(
                EntityRef::from(&player),
                registry,
                viewer.allowed(),
                crossing,
            );
            player.despawn();
        }
        let mut link = world.resource_mut::<ServerLink>();
        link.hand_over(client, bytes.into());
    }

    fn take_in(
        &mut self,
        world: &mut World,
        registry: &Registry,
        client: ClientId,
        id: PlayerId,
        luggage: Option<Luggage>,
    ) {
        let tick = world.resource::<TickTime>().tick as u32;
        let mut player = world.spawn(Player { client, id });
        let entity = player.id();
        let mut viewer = Viewer::new(client, id, entity, self.next_phase);
        self.next_phase = self.next_phase.wrapping_add(1);
        match luggage {
            Some(luggage) => {
                viewer.set_allowed(luggage.allowed);
                luggage::unpack(&mut player, registry, luggage.pieces);
                let is_same = |crossing: &Crossing| crossing.client == client.number();
                if let Some(crossing) = luggage.crossing.filter(is_same) {
                    crossing.unpack_player(&mut player, tick);
                    self.go_on(world, registry, &mut viewer, crossing);
                }
            }
            // A second's worth, as for the others.
            None => viewer.allow_commands(registry, 1.0),
        }
        viewer.allow_commands(registry, 0.0);
        let (Ok(i) | Err(i)) = self.find(client);
        self.viewers.insert(i, viewer);
    }

    /// Two worlds do not tick at the same moment. Someone who comes over a border so soon that
    /// the client's next tick is still to come waits until then, with all that they say.
    /// Returns what does not have to wait.
    fn wait(
        &mut self,
        world: &mut World,
        registry: &Registry,
        event: ServerEvent,
    ) -> Option<ServerEvent> {
        let client = about(&event);
        let is_early = match &event {
            ServerEvent::Joined(_, _, luggage) => luggage::read(luggage)
                .and_then(|luggage| luggage.crossing)
                .is_some_and(|it| it.memory.next(due(world), period(world)).is_early),
            _ => self.early.iter().any(|early| about(early) == client),
        };
        if !is_early {
            return Some(event);
        }
        if let ServerEvent::Left(..) = event {
            // What they have must be handed over in this tick.
            let (theirs, others): (Vec<_>, _) = std::mem::take(&mut self.early)
                .into_iter()
                .partition(|early| about(early) == client);
            self.early = others;
            for event in theirs {
                self.take(world, registry, event);
            }
            return Some(event);
        }
        self.early.push(event);
        None
    }

    /// Takes in what comes over a border.
    fn go_on(
        &mut self,
        world: &mut World,
        registry: &Registry,
        viewer: &mut Viewer,
        crossing: Crossing,
    ) {
        let tick = world.resource::<TickTime>().tick as u32;
        let next = crossing.memory.next(due(world), period(world));
        let offset = i64::from(next.tick) - i64::from(tick);
        let here = world.get_resource::<WorldId>().map(|id| id.number());
        let mut seen = crossing.memory.seen.iter();
        let seen = seen.find(|(world, _)| Some(*world) == here);
        let seen = seen.map_or(u32::MAX, |(_, tick)| *tick);
        let driven = Some((viewer.client, crossing.memory.tick));
        let mut new = Vec::new();
        for traveller in &crossing.travellers {
            new.extend(self.arrive(world, registry, traveller, offset, driven));
        }
        let shown = &self.shown;
        viewer.go_on(crossing.memory, tick, next, &self.places, |place| {
            let is_own = shown[place as usize].entity.is_some() && !new.contains(&place);
            if is_own { seen } else { u32::MAX }
        });
    }

    /// Takes in an entity from another region, in the place where it was seen until now.
    /// Returns that place.
    fn arrive(
        &mut self,
        world: &mut World,
        registry: &Registry,
        traveller: &Traveller,
        offset: i64,
        driven: Option<(ClientId, u32)>,
    ) -> Option<u32> {
        let mut entity = world.spawn_empty();
        unpack_entity(&mut entity, traveller, registry, offset, driven);
        let place = self.places.get(&traveller.id).copied();
        if place.is_some_and(|place| self.shown[place as usize].entity.is_some()) {
            // It gets a new name, and clients see it go and come.
            log::error!(id = traveller.id, "two entities have the same name");
            return None;
        }
        entity.insert(NetId(traveller.id));
        let entity = entity.id();
        let place = match place {
            Some(place) => {
                self.foreign.retain(|&foreign| foreign != place);
                place
            }
            None => self.place_for(traveller.id, registry),
        };
        let shown = &mut self.shown[place as usize];
        shown.entity = Some(entity);
        shown.moves = traveller.moves;
        shown.until = 0;
        // Its values can be newer than what was seen.
        shown.is_pending = true;
        if !world.contains_resource::<Region>() {
            self.last_id = self.last_id.max(traveller.id);
        }
        Some(place)
    }

    /// An entity is about to be in another region, and stays visible here.
    fn give_away(&mut self, traveller: &mut Traveller, tick: u32, period: Duration) {
        let Some(&place) = self.places.get(&traveller.id) else {
            return;
        };
        let shown = &mut self.shown[place as usize];
        traveller.moves = shown.moves + 1;
        shown.entity = None;
        shown.is_pending = false;
        // Longer than it takes the other to show it.
        shown.until = tick + (1.0 / period.as_secs_f32()).ceil() as u32;
        self.foreign.push(place);
    }

    /// Gives entities that go by themselves to the region in which they are.
    fn let_roam(&mut self, world: &mut World, registry: &Registry) {
        let Some(region) = world.remove_resource::<Region>() else {
            return;
        };
        let tick = world.resource::<TickTime>().tick as u32;
        let mut roaming = world.query_filtered::<(Entity, &NetId, &Sector, &Transform), (With<Roams>, With<Replicated>, Without<DrivenBy>)>();
        let mut leaving = Vec::new();
        for (entity, id, sector, transform) in roaming.iter(world) {
            if let Some(to) = region.next(Position::new(*sector, transform.translation)) {
                leaving.push((entity, id.0, to));
            }
        }
        for (entity, id, to) in leaving {
            let mut traveller = pack_entity(world.entity(entity), id, registry, 0);
            world.despawn(entity);
            self.give_away(&mut traveller, tick, period(world));
            region.post(to, traveller);
        }
        world.insert_resource(region);
    }

    /// Brings what neighbours have near the border up to date.
    fn look_over(&mut self, region: &Region, registry: &Registry, tick: u32) {
        let [everyone, ..] = registry.circles();
        let count = registry.kinds.len();
        self.pictures.clear();
        for (world, picture) in region.pictures() {
            self.pictures.push((world.number(), picture.tick));
            for (record, ends) in picture.records.iter().zip(picture.ends.chunks(count)) {
                if !region.sees(&record.spot) {
                    continue;
                }
                let place = match self.places.get(&record.spot.id) {
                    Some(&place) => {
                        let shown = &self.shown[place as usize];
                        // It is here, or this picture is from before it went on.
                        if shown.entity.is_some() || record.moves < shown.moves {
                            continue;
                        }
                        place
                    }
                    None => {
                        let place = self.place_for(record.spot.id, registry);
                        self.foreign.push(place);
                        self.born.push(place);
                        place
                    }
                };
                let shown = &mut self.shown[place as usize];
                if record.moves > shown.moves {
                    shown.until = 0;
                }
                shown.moves = record.moves;
                shown.seen = tick;
                shown.owner = record.owner;
                shown.allies = record.allies;
                let new = &picture.bytes[record.start as usize..];
                let new = &new[..ends.last().map_or(0, |end| *end as usize)];
                if shown.bytes != new || shown.ends != ends || shown.present != record.present {
                    let mut start = 0;
                    for (i, &end) in ends.iter().enumerate() {
                        let is_other = (record.present ^ shown.present) >> i & 1 == 1;
                        if is_other || shown.part(i) != &new[start..end as usize] {
                            shown.changed[i] = tick;
                            shown.newest = tick;
                        }
                        start = end as usize;
                    }
                    shown.present = record.present;
                    shown.bytes.clear();
                    shown.bytes.extend_from_slice(new);
                    shown.ends.copy_from_slice(ends);
                }
                shown.newest = shown.newest.max(1);
                self.spots[place as usize] = Spot {
                    newest: shown.newest_of(everyone),
                    ..record.spot
                };
            }
        }
        let mut foreign = std::mem::take(&mut self.foreign);
        foreign.retain(|&place| {
            let shown = &self.shown[place as usize];
            let stays = shown.seen == tick || shown.until > tick;
            if !stays {
                self.free_place(place);
            }
            stays
        });
        self.foreign = foreign;
    }

    /// What neighbours have to know.
    fn picture(&self, region: &Region, tick: u32) -> Picture {
        let areas = region.neighbours();
        let mut picture = Picture {
            tick,
            ..Picture::default()
        };
        for (shown, spot) in self.shown.iter().zip(&self.spots) {
            // What was given away is shown until the other shows it.
            let is_own = shown.entity.is_some() || shown.until > tick;
            if is_own && spot.id != 0 && region.is_near(&areas, spot) {
                picture.records.push(Record {
                    spot: *spot,
                    moves: shown.moves,
                    owner: shown.owner,
                    allies: shown.allies,
                    present: shown.present,
                    start: picture.bytes.len() as u32,
                });
                picture.bytes.extend_from_slice(&shown.bytes);
                picture.ends.extend_from_slice(&shown.ends);
            }
        }
        picture
    }

    fn free_place(&mut self, place: u32) {
        let shown = &mut self.shown[place as usize];
        self.places.remove(&shown.id);
        self.spots[place as usize] = Spot::default();
        *shown = Shown {
            bytes: std::mem::take(&mut shown.bytes),
            ends: std::mem::take(&mut shown.ends),
            changed: std::mem::take(&mut shown.changed),
            ..Shown::default()
        };
        self.free.push(place);
    }

    /// A free place in the list of entities, for one with this name.
    fn place_for(&mut self, id: u32, registry: &Registry) -> u32 {
        let place = self.free.pop().unwrap_or_else(|| {
            self.shown.push(Shown::default());
            self.spots.push(Spot::default());
            self.shown.len() as u32 - 1
        });
        let shown = &mut self.shown[place as usize];
        shown.id = id;
        self.places.insert(id, place);
        shown.bytes.clear();
        shown.present = 0;
        shown.ends.clear();
        shown.ends.resize(registry.kinds.len(), 0);
        shown.changed.clear();
        shown.changed.resize(registry.kinds.len(), 0);
        shown.newest = 0;
        shown.moves = 0;
        shown.until = 0;
        place
    }

    fn take(&mut self, world: &mut World, registry: &Registry, event: ServerEvent) {
        match event {
            ServerEvent::Joined(client, id, luggage) => {
                self.take_in(world, registry, client, id, luggage::read(&luggage));
            }
            ServerEvent::Left(client, _) => self.let_go(world, registry, client, false),
            ServerEvent::Leaving(client, crosses) => {
                if let Ok(i) = self.find(client) {
                    self.leaving.push((client, crosses));
                    if !crosses && let Ok(mut player) = world.get_entity_mut(self.viewers[i].entity)
                    {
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
    fn collect(
        &mut self,
        world: &mut World,
        registry: &Registry,
        mut region: Option<&mut Region>,
        tick: u32,
        delta: f32,
    ) {
        self.born.clear();
        let mut fresh = std::mem::take(&mut self.fresh);
        let mut new = world.query_filtered::<Entity, (With<Replicated>, Without<NetId>)>();
        fresh.extend(new.iter(world));
        for entity in fresh.drain(..) {
            let id = match &mut region {
                Some(region) => region.name(),
                None => {
                    self.last_id += 1;
                    self.last_id
                }
            };
            world.entity_mut(entity).insert(NetId(id));
            let place = self.place_for(id, registry);
            self.shown[place as usize].entity = Some(entity);
            self.born.push(place);
        }
        self.fresh = fresh;

        let [everyone, ..] = registry.circles();
        let now = world.increment_change_tick();
        for place in 0..self.shown.len() {
            let shown = &mut self.shown[place];
            let Some(entity) = shown.entity else { continue };
            let there = world.get_entity(entity).ok();
            let Some(entity) = there.filter(|e| e.contains::<Replicated>()) else {
                self.hidden.push(entity);
                self.free_place(place as u32);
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

#[cfg(test)]
mod tests {
    use ae_gem_net::{Conditions, Rehearsal, Worlds};

    use super::*;
    use crate::region::{Area, Map};

    /// A region that is too slow goes on to show what it has already given away.
    #[test]
    fn an_old_picture_does_not_count() {
        let mut app = App::new();
        app.add_gem(WorldGem).add_gem(crate::ReplicationGem);
        app.run_ticks(0).unwrap();
        let registry = app.world_mut().remove_resource::<Registry>().unwrap();
        let mut worlds = Worlds::new(Rehearsal::new(Conditions::default()).1);
        worlds.kind("any", 1, App::new);
        for is_first in [true, false] {
            let map = Map::new(100.0);
            let mut regions = [0; 3].map(|_| {
                let mut region = Region::new(&map, Area::EVERYWHERE);
                region.join(worlds.open("any").unwrap(), &registry);
                region
            });
            if is_first {
                regions.swap(0, 1);
            }
            let [old, new, here] = regions;
            let picture = |moves: u32, x: f32| {
                let at = Vec3::new(x, 0.0, 0.0);
                let spot = Spot {
                    id: 5,
                    has_place: true,
                    at: Point::from(Position::new(Sector::default(), at)),
                    ..Spot::default()
                };
                let record = Record {
                    spot,
                    moves,
                    owner: None,
                    allies: 0,
                    present: 0,
                    start: 0,
                };
                Picture {
                    tick: 1,
                    records: vec![record],
                    bytes: Vec::new(),
                    ends: vec![0; registry.kinds.len()],
                }
            };
            old.publish(picture(1, 10.0));
            new.publish(picture(2, 20.0));
            let mut server = Server::default();
            for tick in 1..4 {
                server.look_over(&here, &registry, tick);
                let place = server.places[&5] as usize;
                let expected = picture(2, 20.0).records[0].spot.at;
                assert_eq!(server.spots[place].at, expected);
                assert_eq!(server.foreign.len(), 1);
            }
            // Nothing is left of regions that have stopped.
            drop((old, new));
            (4..6).for_each(|tick| server.look_over(&here, &registry, tick));
            assert!(server.places.is_empty() && server.free.len() == 1);
        }
    }
}
