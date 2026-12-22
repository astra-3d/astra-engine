//! Over a border between two regions of a map, without the client noticing.
//!
//! What the server knows about the client goes along with the player: which entities it has,
//! and the numbers of messages and datagrams. So the next world goes on where the last one
//! stopped, in the same stream and with the same names, and the client is told nothing.
//!
//! Each world counts its own ticks. The client sees one count that goes on evenly, and the
//! [`Viewer`](crate::viewer::Viewer) knows the difference. It follows the real time, because
//! two worlds do not tick at the same moment: if the next tick simply had the next number,
//! someone who goes back and forth would get ticks for which no time has passed.

use ae_gem_net::{ClientId, PlayerId};
use astra_engine::ecs::world::EntityRef;
use astra_engine::prelude::*;
use astra_engine::world::Position;
use serde::{Deserialize, Serialize};

use crate::luggage::{LuggageKind, Piece};
use crate::region::Roams;
use crate::registry::Registry;
use crate::server::{Allies, Audience, Groups, Importance, Owner, Viewpoint};
use crate::viewer::Memory;
use crate::wire::Reader;
use crate::{DrivenBy, Replicated};

/// This [`Player`](crate::Player) came over a border, together with the character. A rule
/// that makes a character for new players has to leave these out, with `Without<Crossed>`.
#[derive(Component, Clone, Copy, Debug)]
pub struct Crossed {
    /// The tick of this world in which it came.
    pub(crate) at: u32,
}

#[derive(Serialize, Deserialize)]
struct Place {
    sector: (i32, i32),
    translation: [f32; 3],
    rotation: [f32; 4],
    scale: [f32; 3],
}

impl Place {
    fn of(sector: Sector, transform: &Transform) -> Self {
        Self {
            sector: (sector.x, sector.z),
            translation: transform.translation.into(),
            rotation: transform.rotation.into(),
            scale: transform.scale.into(),
        }
    }

    fn split(&self) -> (Sector, Transform) {
        let transform = Transform {
            translation: self.translation.into(),
            rotation: Quat::from_array(self.rotation),
            scale: self.scale.into(),
        };
        (Sector::new(self.sector.0, self.sector.1), transform)
    }
}

/// An entity on its way.
#[derive(Serialize, Deserialize)]
pub struct Traveller {
    pub id: u32,
    /// How often it has gone over a border. The highest number is right.
    pub moves: u32,
    roams: bool,
    place: Option<Place>,
    audience: Option<u64>,
    owner: Option<u64>,
    allies: Option<u64>,
    importance: Option<f32>,
    /// By name, because the other world can have been built differently.
    replicated: Vec<Piece>,
    others: Vec<Piece>,
    driven: Vec<Piece>,
}

/// What goes over a border besides the luggage.
#[derive(Serialize, Deserialize)]
pub struct Crossing {
    /// Only this connection can go on. After a new one, the client knows nothing.
    pub client: u64,
    pub memory: Memory,
    groups: Option<u64>,
    /// Sector, place in it, and radius.
    eye: Option<((i32, i32), [f32; 3], f32)>,
    pub travellers: Vec<Traveller>,
}

fn piece(kind: &LuggageKind, entity: EntityRef) -> Option<Piece> {
    Some((kind.name.to_owned(), kind.version, (kind.write)(entity)?))
}

/// Writes down an entity. `offset` leads from the ticks here to those of the client.
pub fn pack_entity(entity: EntityRef, id: u32, registry: &Registry, offset: i64) -> Traveller {
    let place = entity.get::<Transform>().map(|transform| {
        let sector = entity.get::<Sector>().copied().unwrap_or_default();
        Place::of(sector, transform)
    });
    let kinds = registry.kinds.iter().enumerate();
    let kinds = kinds.filter(|(i, _)| *i != registry.place());
    let replicated = kinds.filter_map(|(_, kind)| {
        let mut bytes = Vec::new();
        let is_there = (kind.write)(entity, &mut bytes);
        is_there.then(|| (kind.name.to_owned(), kind.version, bytes))
    });
    let drives = registry.drives.iter();
    let driven = drives.filter_map(|kind| {
        let bytes = (kind.pack)(entity, offset)?;
        Some((kind.name.to_owned(), kind.version, bytes))
    });
    let others = registry.crossing.iter();
    Traveller {
        id,
        moves: 0,
        roams: entity.contains::<Roams>(),
        place,
        audience: entity.get::<Audience>().map(|it| it.0),
        owner: entity.get::<Owner>().map(|it| it.0.0),
        allies: entity.get::<Allies>().map(|it| it.0),
        importance: entity.get::<Importance>().map(|it| it.0),
        replicated: replicated.collect(),
        others: others.filter_map(|kind| piece(kind, entity)).collect(),
        driven: driven.collect(),
    }
}

/// Makes the entity here. `driven` is by whom, and the last tick of the client for which it
/// was moved. What this world does not know is lost, and that is an error in how
/// the regions of the map were built.
pub fn unpack_entity(
    entity: &mut EntityWorldMut,
    from: &Traveller,
    registry: &Registry,
    offset: i64,
    driven: Option<(ClientId, u32)>,
) {
    entity.insert(Replicated);
    if let Some(place) = &from.place {
        entity.insert(place.split());
    }
    if from.roams {
        entity.insert(Roams);
    }
    if let Some(audience) = from.audience {
        entity.insert(Audience(audience));
    }
    if let Some(owner) = from.owner {
        entity.insert(Owner(PlayerId(owner)));
    }
    if let Some(allies) = from.allies {
        entity.insert(Allies(allies));
    }
    if let Some(importance) = from.importance {
        entity.insert(Importance(importance));
    }
    let unknown = |name: &str| log::error!(name, "this region does not know a component");
    for (name, version, bytes) in &from.replicated {
        let mut kinds = registry.kinds.iter();
        let kind = kinds.find(|kind| kind.name == name && kind.version == *version);
        if kind.is_none_or(|kind| (kind.apply)(entity, &mut Reader(bytes), 0).is_err()) {
            unknown(name);
        }
    }
    for (name, version, bytes) in &from.others {
        let mut kinds = registry.crossing.iter();
        let kind = kinds.find(|kind| kind.name == name && kind.version == *version);
        if kind.is_none_or(|kind| (kind.read)(entity, bytes).is_err()) {
            unknown(name);
        }
    }
    for (name, version, bytes) in &from.driven {
        let mut kinds = registry.drives.iter();
        let kind = kinds.find(|kind| kind.name == name && kind.version == *version);
        if kind.is_none_or(|kind| (kind.unpack)(entity, bytes, offset, driven).is_err()) {
            unknown(name);
        }
    }
    if let Some((client, _)) = driven {
        entity.insert(DrivenBy(client));
    }
}

impl Crossing {
    /// Takes the player's view and character out of the world, all in one step.
    pub fn pack(
        world: &mut World,
        registry: &Registry,
        client: ClientId,
        player: Entity,
        memory: Memory,
    ) -> Self {
        let offset = memory.offset;
        let mut driven = world.query::<(Entity, &DrivenBy, &crate::NetId)>();
        let driven: Vec<_> = driven
            .iter(world)
            .filter(|(_, by, _)| by.0 == client)
            .map(|(entity, _, id)| (entity, id.0))
            .collect();
        let travellers = driven.into_iter().map(|(entity, id)| {
            let traveller = pack_entity(world.entity(entity), id, registry, offset);
            world.despawn(entity);
            traveller
        });
        let travellers = travellers.collect();
        let eye = world.get::<Viewpoint>(player).map(|eye| {
            let Position { sector, local } = eye.position;
            ((sector.x, sector.z), local.into(), eye.radius)
        });
        Self {
            client: client.number(),
            memory,
            groups: world.get::<Groups>(player).map(|groups| groups.0),
            eye,
            travellers,
        }
    }

    pub fn unpack_player(&self, player: &mut EntityWorldMut, tick: u32) {
        player.insert(Crossed { at: tick });
        if let Some(groups) = self.groups {
            player.insert(Groups(groups));
        }
        if let Some(((x, z), local, radius)) = self.eye {
            player.insert(Viewpoint {
                position: Position::new(Sector::new(x, z), local.into()),
                radius,
            });
        }
    }
}
