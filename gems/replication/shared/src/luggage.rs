//! What a player takes along to another world.

use ae_gem_net::WorldId;
use astra_engine::ecs::world::EntityRef;
use astra_engine::prelude::*;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::crossing::Crossing;
use crate::registry::Registry;
use crate::wire::{Read, Reader};

/// A [`Player`](crate::Player) with this goes to another world at the end of this tick. The
/// last moment to write into its components what should go along, such as the health of its
/// character, and to clear away what stays behind: when the other world has closed, the player
/// is back in the next tick. Over a border nobody gets this, because the character comes along.
#[derive(Component, Clone, Copy, Debug)]
pub struct Leaving;

/// A player was sent to a world that is full or closed, and stays.
#[derive(Message, Clone, Copy, Debug)]
pub struct Refused {
    /// The entity with the [`Player`](crate::Player).
    pub player: Entity,
    /// Where they could not go.
    pub to: WorldId,
}

/// One type that travels.
pub struct LuggageKind {
    pub name: &'static str,
    pub version: u32,
    pub write: fn(EntityRef) -> Option<Vec<u8>>,
    pub read: fn(&mut EntityWorldMut, &[u8]) -> Read<()>,
}

pub fn kind<C>(name: &'static str, version: u32) -> LuggageKind
where
    C: Component + Serialize + DeserializeOwned,
{
    LuggageKind {
        name,
        version,
        write: |entity| {
            let bytes = postcard::to_stdvec(entity.get::<C>()?);
            Some(bytes.expect("this type can be written"))
        },
        read: |entity, bytes| {
            entity.insert(Reader(bytes).value::<C>()?);
            Ok(())
        },
    }
}

pub type Piece = (String, u32, Vec<u8>);

/// What this world does not know. It goes along when the player leaves, so that a bag is not
/// lost in a dungeon that has no bags.
#[derive(Component)]
struct Unknown(Vec<Piece>);

/// Everything that goes to the next world.
#[derive(Serialize, Deserialize)]
pub struct Luggage {
    /// How many more commands of each type the player may send.
    pub allowed: Vec<f32>,
    pub pieces: Vec<Piece>,
    pub crossing: Option<Crossing>,
}

pub fn pack(
    player: EntityRef,
    registry: &Registry,
    allowed: &[f32],
    crossing: Option<Crossing>,
) -> Vec<u8> {
    let kinds = registry.luggage.iter();
    let pieces = kinds.filter_map(|kind| {
        let piece = (kind.write)(player)?;
        Some((kind.name.to_owned(), kind.version, piece))
    });
    let mut pieces: Vec<Piece> = pieces.collect();
    if let Some(unknown) = player.get::<Unknown>() {
        pieces.extend(unknown.0.iter().cloned());
    }
    let allowed = allowed.to_vec();
    let luggage = Luggage {
        allowed,
        pieces,
        crossing,
    };
    postcard::to_stdvec(&luggage).expect("writing to memory does not fail")
}

/// None for a newcomer.
pub fn read(bytes: &[u8]) -> Option<Luggage> {
    if bytes.is_empty() {
        return None;
    }
    let luggage = Reader(bytes).value().ok();
    if luggage.is_none() {
        log::error!("what a player brings along is damaged");
    }
    luggage
}

pub fn unpack(player: &mut EntityWorldMut, registry: &Registry, pieces: Vec<Piece>) {
    let mut unknown = Vec::new();
    for (name, version, piece) in pieces {
        let mut kinds = registry.luggage.iter();
        let kind = kinds.find(|kind| kind.name == name && kind.version == version);
        if kind.is_none_or(|kind| (kind.read)(player, &piece).is_err()) {
            log::debug!(
                name,
                version,
                "this world does not know what a player carries"
            );
            unknown.push((name, version, piece));
        }
    }
    if !unknown.is_empty() {
        player.insert(Unknown(unknown));
    }
}
