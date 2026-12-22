//! Which components travel, and how.

use ae_gem_net::Protocol;
use astra_engine::ecs::component::ComponentId;
use astra_engine::ecs::world::EntityRef;
use astra_engine::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::wire::{Damaged, Read, Reader, read_place, write_place};

/// The most kinds of components, so that a number with a bit for each is enough.
const MAX_KINDS: usize = 64;

/// Raised when this gem writes something in another way.
const FORMAT: u32 = 1;

#[derive(Clone)]
pub struct Kind {
    name: &'static str,
    version: u32,
    /// A change of any of them is a change of this.
    pub watched: Vec<ComponentId>,
    /// Returns false for an entity without it.
    pub write: fn(EntityRef, &mut Vec<u8>) -> bool,
    /// Reads it, and gives it to the entity.
    pub apply: fn(&mut EntityWorldMut, &mut Reader) -> Read<()>,
    /// Reads it and forgets it.
    pub skip: fn(&mut Reader) -> Read<()>,
    pub remove: fn(&mut EntityWorldMut),
}

/// Sorted by name, so that the order in which gems are added does not matter.
#[derive(Resource, Default, Clone)]
pub struct Registry {
    pub kinds: Vec<Kind>,
}

impl Registry {
    fn add(&mut self, kind: Kind) {
        let place = self.kinds.binary_search_by(|k| k.name.cmp(kind.name));
        let Err(place) = place else {
            panic!("two components are replicated as `{}`", kind.name);
        };
        assert!(
            self.kinds.len() < MAX_KINDS,
            "at most {MAX_KINDS} components can be replicated"
        );
        self.kinds.insert(place, kind);
    }

    /// The same for the same names and versions, on every machine and in every build.
    fn hash(&self) -> u64 {
        // FNV-1a.
        let mut hash = 0xCBF2_9CE4_8422_2325_u64;
        let mut add = |bytes: &[u8]| {
            for &byte in bytes {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3);
            }
        };
        add(&FORMAT.to_le_bytes());
        for kind in &self.kinds {
            add(&(kind.name.len() as u32).to_le_bytes());
            add(kind.name.as_bytes());
            add(&kind.version.to_le_bytes());
        }
        hash
    }
}

pub fn set_up(world: &mut World) {
    let watched = vec![
        world.register_component::<Transform>(),
        world.register_component::<Sector>(),
    ];
    let mut registry = world.get_resource_or_init::<Registry>();
    registry.add(Kind {
        name: "astra/place",
        version: 1,
        watched,
        write: |entity, bytes| {
            let (Some(&sector), Some(transform)) = (entity.get(), entity.get()) else {
                return false;
            };
            write_place(bytes, sector, transform);
            true
        },
        apply: |entity, from| {
            entity.insert(read_place(from)?);
            Ok(())
        },
        skip: |from| read_place(from).map(drop),
        remove: |entity| {
            entity.remove::<(Sector, Transform)>();
        },
    });
}

/// Names what travels between a server and its clients.
pub trait Replicate {
    /// Shows a component to clients. `name` is what both sides know it by, like
    /// `"game/health"`. Raise `version` when its fields change, so that clients with the old
    /// ones are refused.
    ///
    /// # Panics
    ///
    /// If the name is taken, or 64 components are replicated already.
    fn replicate<C>(&mut self, name: &'static str, version: u32) -> &mut Self
    where
        C: Component + Serialize + DeserializeOwned;

    /// What both sides have to agree on. Call it when the gems are built and all components
    /// are named. `version` is that of the game.
    fn protocol(&self, version: u32) -> Protocol;
}

impl Replicate for App {
    fn replicate<C>(&mut self, name: &'static str, version: u32) -> &mut Self
    where
        C: Component + Serialize + DeserializeOwned,
    {
        let world = self.world_mut();
        let watched = vec![world.register_component::<C>()];
        world.get_resource_or_init::<Registry>().add(Kind {
            name,
            version,
            watched,
            write: |entity, bytes| {
                let Some(component) = entity.get::<C>() else {
                    return false;
                };
                postcard::to_io(component, bytes).expect("writing to memory does not fail");
                true
            },
            apply: |entity, from| {
                entity.insert(from.value::<C>()?);
                Ok(())
            },
            skip: |from| from.value::<C>().map(drop),
            remove: |entity| {
                entity.remove::<C>();
            },
        });
        self
    }

    fn protocol(&self, version: u32) -> Protocol {
        let registry = self.world().get_resource::<Registry>();
        Protocol {
            version,
            types: registry.map_or(0, Registry::hash),
        }
    }
}

/// Bits of the kinds that a record has.
pub fn check_kinds(registry: &Registry, kinds: u64) -> Read<()> {
    let known = registry.kinds.len();
    let is_known = known == MAX_KINDS || kinds >> known == 0;
    is_known.then_some(()).ok_or(Damaged)
}
