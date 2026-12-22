//! Commands of players and events for them.

use std::any::{TypeId, type_name};

use ae_gem_net::{Bytes, ClientId, ClientLink, PlayerId};
use astra_engine::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::registry::Registry;
use crate::wire::{Read, Reader, write_number};

/// What a player wants to do, on the server. Read them with a `MessageReader`, after
/// [`ReplicationSet::Receive`](crate::ReplicationSet::Receive).
///
/// A client can be modified and send anything, at any time. Check that the player may do
/// this, and find entities with [`Sight`](crate::Sight).
#[derive(Message, Clone, Debug)]
pub struct FromPlayer<T: Send + Sync + 'static> {
    /// The entity with the [`Player`](crate::Player).
    pub player: Entity,
    /// The connection.
    pub client: ClientId,
    /// Who it is.
    pub id: PlayerId,
    /// What they want.
    pub command: T,
}

/// Something that the server tells this client.
#[derive(Message, Clone, Debug)]
pub struct FromServer<T: Send + Sync + 'static>(pub T);

#[derive(Clone, Copy)]
pub struct Sender {
    pub player: Entity,
    pub client: ClientId,
    pub id: PlayerId,
}

/// One type of command or event.
pub struct Channel {
    pub name: &'static str,
    pub version: u32,
    pub kind: TypeId,
    pub per_second: u32,
    /// Reads one and gives it to the rules, or without a sender forgets it.
    pub read: fn(&mut World, Option<Sender>, &mut Reader) -> Read<()>,
    /// Forgets those of earlier ticks.
    pub update: fn(&mut World),
}

fn update<M: Message>(world: &mut World) {
    world.resource_mut::<Messages<M>>().update();
}

pub fn command<T>(name: &'static str, version: u32, per_second: u32) -> Channel
where
    T: Serialize + DeserializeOwned + Send + Sync + 'static,
{
    Channel {
        name,
        version,
        kind: TypeId::of::<T>(),
        per_second,
        read: |world, sender, from| {
            let command = from.value::<T>()?;
            if let Some(Sender { player, client, id }) = sender {
                world.write_message(FromPlayer {
                    player,
                    client,
                    id,
                    command,
                });
            }
            Ok(())
        },
        update: update::<FromPlayer<T>>,
    }
}

pub fn event<T>(name: &'static str, version: u32) -> Channel
where
    T: Serialize + DeserializeOwned + Send + Sync + 'static,
{
    Channel {
        name,
        version,
        kind: TypeId::of::<T>(),
        per_second: 0,
        read: |world, _, from| {
            let event = from.value::<T>()?;
            world.write_message(FromServer(event));
            Ok(())
        },
        update: update::<FromServer<T>>,
    }
}

fn encode<T: Serialize>(value: &T) -> Vec<u8> {
    postcard::to_stdvec(value).expect("this type can be written")
}

/// Bytes in one message to the server, which takes 16 KB at most.
const TOGETHER: usize = 8 * 1024;
const MAX_COMMAND: usize = 15 * 1024;

/// Sends commands to the server, at the end of the tick. They arrive once and in the order
/// in which they are sent. Without a connection, nothing happens.
#[derive(Resource, Debug, Default)]
pub struct ToServer {
    pub(crate) known: Vec<TypeId>,
    waiting: Vec<(TypeId, Vec<u8>)>,
}

impl ToServer {
    /// Sends a command.
    ///
    /// # Panics
    ///
    /// If the type was not named with [`Replicate::command`](crate::Replicate::command).
    pub fn send<T: Serialize + 'static>(&mut self, command: &T) {
        let kind = TypeId::of::<T>();
        let name = type_name::<T>();
        assert!(self.known.contains(&kind), "`{name}` is not a command");
        let bytes = encode(command);
        if bytes.len() > MAX_COMMAND {
            log::error!(
                name,
                size = bytes.len(),
                "a command is too large and is not sent"
            );
            return;
        }
        self.waiting.push((kind, bytes));
    }
}

impl ToServer {
    pub(crate) fn forget(&mut self) {
        self.waiting.clear();
    }
}

fn index(channels: &[Channel], kind: TypeId) -> u64 {
    let index = channels.iter().position(|channel| channel.kind == kind);
    index.expect("it was named before it was sent") as u64
}

pub fn send_commands(
    link: Option<Res<ClientLink>>,
    registry: Res<Registry>,
    mut commands: ResMut<ToServer>,
    mut message: Local<Vec<u8>>,
) {
    let Some(link) = link else {
        return commands.waiting.clear();
    };
    let flush = |message: &mut Vec<u8>| {
        // If this fails, the connection ends, and the client is told why.
        let _ = link.send(Bytes::copy_from_slice(message));
        message.clear();
    };
    for (kind, bytes) in commands.waiting.drain(..) {
        if !message.is_empty() && message.len() + bytes.len() > TOGETHER {
            flush(&mut message);
        }
        write_number(&mut message, index(&registry.commands, kind));
        message.extend(bytes);
    }
    if !message.is_empty() {
        flush(&mut message);
    }
}

#[derive(Debug)]
pub struct Outgoing {
    pub client: ClientId,
    kind: TypeId,
    pub index: u64,
    pub bytes: Vec<u8>,
}

/// Sends events to players, at the end of the tick. They arrive once and in order, together
/// with entities that appear in the same tick.
#[derive(Resource, Debug, Default)]
pub struct ToPlayers {
    pub(crate) known: Vec<TypeId>,
    pub(crate) waiting: Vec<Outgoing>,
}

impl ToPlayers {
    /// Tells a player something. If they have left, nothing happens.
    ///
    /// # Panics
    ///
    /// If the type was not named with [`Replicate::event`](crate::Replicate::event).
    pub fn send<T: Serialize + 'static>(&mut self, client: ClientId, event: &T) {
        let kind = TypeId::of::<T>();
        let name = type_name::<T>();
        assert!(self.known.contains(&kind), "`{name}` is not an event");
        self.waiting.push(Outgoing {
            client,
            kind,
            index: 0,
            bytes: encode(event),
        });
    }

    /// So that each client finds its own next to each other.
    pub(crate) fn sort(&mut self, registry: &Registry) {
        for event in &mut self.waiting {
            event.index = index(&registry.events, event.kind);
        }
        // Stable, so that they stay in order.
        self.waiting.sort_by_key(|event| event.client);
    }
}
