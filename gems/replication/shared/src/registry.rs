//! Which components travel, and how.

use ae_gem_net::{ClientLink, Protocol, ServerLink};
use astra_engine::ecs::component::ComponentId;
use astra_engine::ecs::world::EntityRef;
use astra_engine::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::ReplicationSet;
use crate::drive::{self, Drive, DriveKind, Driven, Pilot};
use crate::luggage::{self, LuggageKind};
use crate::message::{self, Channel, FromPlayer, FromServer, ToPlayers, ToServer};
use crate::track::{ClientSettings, Track};
use crate::wire::{Damaged, Read, Reader, read_place, write_place};

/// The most kinds of components, so that a number with a bit for each is enough.
const MAX_KINDS: usize = 64;

const PLACE: &str = "astra/place";

/// Raised when this gem writes something in another way.
const FORMAT: u32 = 3;

/// Who gets to know a component. To the others not even its existence is told.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum To {
    /// Everyone who sees the entity.
    #[default]
    Everyone,
    /// Its [`Owner`](crate::Owner) and players with one of its [`Allies`](crate::Allies), such
    /// as the health of a team.
    Allies,
    /// Only its [`Owner`](crate::Owner), such as what a character carries.
    Owner,
}

/// How a component travels.
///
/// ```
/// # use ae_gem_replication::{Rules, To};
/// // Only for the owner, and at most twice per second.
/// let rules = Rules::to(To::Owner).at_most(2.0);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rules {
    /// Who gets it.
    pub to: To,
    /// How often a new value counts, if not in every tick. The last one always arrives.
    /// Whether an entity has the component at all is told at once.
    pub per_second: Option<f32>,
}

impl Rules {
    /// Only these get it.
    pub fn to(to: To) -> Self {
        Self {
            to,
            per_second: None,
        }
    }

    /// Saves bytes for something that changes more often than players need to know.
    pub fn at_most(mut self, per_second: f32) -> Self {
        self.per_second = Some(per_second);
        self
    }
}

pub struct Kind {
    pub name: &'static str,
    pub version: u32,
    /// A change of any of them is a change of this.
    pub watched: Vec<ComponentId>,
    pub rules: Rules,
    /// Returns false for an entity without it.
    pub write: fn(EntityRef, &mut Vec<u8>) -> bool,
    /// Reads it, and gives it to the entity. The number is the tick that it is from.
    pub apply: fn(&mut EntityWorldMut, &mut Reader, u32) -> Read<()>,
    /// Reads it and forgets it.
    pub skip: fn(&mut Reader) -> Read<()>,
    pub remove: fn(&mut EntityWorldMut),
}

/// All sorted by name, so that the order in which gems are added does not matter.
#[derive(Resource, Default)]
pub struct Registry {
    pub kinds: Vec<Kind>,
    pub commands: Vec<Channel>,
    pub events: Vec<Channel>,
    pub drives: Vec<DriveKind>,
    pub luggage: Vec<LuggageKind>,
    /// Of entities that go over a border.
    pub crossing: Vec<LuggageKind>,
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

    fn add_channel(channels: &mut Vec<Channel>, channel: Channel) {
        let is_known = channels.iter().any(|c| c.kind == channel.kind);
        assert!(!is_known, "`{}` has a name already", channel.name);
        let place = channels.binary_search_by(|c| c.name.cmp(channel.name));
        let Err(place) = place else {
            panic!("two commands or two events are called `{}`", channel.name);
        };
        channels.insert(place, channel);
    }

    /// Where in `kinds` the place is.
    pub fn place(&self) -> usize {
        let place = self.kinds.binary_search_by(|kind| kind.name.cmp(PLACE));
        place.expect("the gem adds it")
    }

    /// For each [`Circle`](crate::viewer::Circle), bits of the kinds that it gets.
    pub fn circles(&self) -> [u64; 3] {
        let of = |to: &[To]| {
            let kinds = self.kinds.iter().enumerate();
            let kinds = kinds.filter(|(_, kind)| to.contains(&kind.rules.to));
            kinds.fold(0, |bits, (i, _)| bits | 1 << i)
        };
        [
            of(&[To::Everyone]),
            of(&[To::Everyone, To::Allies]),
            of(&[To::Everyone, To::Allies, To::Owner]),
        ]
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
        let kinds = self.kinds.iter().map(|kind| (0, kind.name, kind.version));
        let commands = self.commands.iter().map(|c| (1, c.name, c.version));
        let events = self.events.iter().map(|e| (2, e.name, e.version));
        let drives = self.drives.iter().map(|d| (3, d.name, d.version));
        for (what, name, version) in kinds.chain(commands).chain(events).chain(drives) {
            add(&[what]);
            add(&(name.len() as u32).to_le_bytes());
            add(name.as_bytes());
            add(&version.to_le_bytes());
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
        name: PLACE,
        version: 1,
        watched,
        rules: Rules::default(),
        write: |entity, bytes| {
            let (Some(&sector), Some(transform)) = (entity.get(), entity.get()) else {
                return false;
            };
            write_place(bytes, sector, transform);
            true
        },
        apply: |entity, from, tick| {
            let (sector, transform) = read_place(from)?;
            // The server only sends the place if this client does not move it (any more).
            entity.remove::<Driven>();
            if let Some(mut track) = entity.get_mut::<Track>() {
                track.push(tick, sector, &transform);
                return Ok(());
            }
            entity.insert((sector, transform));
            if entity.world().resource::<ClientSettings>().smooth {
                entity.insert(Track::new(tick, sector, &transform));
            }
            Ok(())
        },
        skip: |from| read_place(from).map(drop),
        remove: |entity| {
            entity.remove::<(Sector, Transform, Track)>();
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
        C: Component + Serialize + DeserializeOwned,
    {
        self.replicate_with::<C>(name, version, Rules::default())
    }

    /// Like [`replicate`](Self::replicate), with rules about who gets the component and how
    /// often. Only the rules of the server count.
    fn replicate_with<C>(&mut self, name: &'static str, version: u32, rules: Rules) -> &mut Self
    where
        C: Component + Serialize + DeserializeOwned;

    /// Lets players send a command with [`ToServer`]. The server reads it as [`FromPlayer`].
    /// Of those above `per_second` from one player, on average over a second, the rest is
    /// ignored.
    ///
    /// # Panics
    ///
    /// If the name is taken or the type has one already.
    fn command<T>(&mut self, name: &'static str, version: u32, per_second: u32) -> &mut Self
    where
        T: Serialize + DeserializeOwned + Send + Sync + 'static;

    /// Lets the server tell players something with [`ToPlayers`]. A client reads it as
    /// [`FromServer`]. What stays true for a while belongs into a component.
    ///
    /// # Panics
    ///
    /// If the name is taken or the type has one already.
    fn event<T>(&mut self, name: &'static str, version: u32) -> &mut Self
    where
        T: Serialize + DeserializeOwned + Send + Sync + 'static;

    /// Lets players move entities with this component directly, without waiting for the
    /// server. See [`Drive`], [`DrivenBy`](crate::DrivenBy) and [`Pilot`].
    ///
    /// Only the player who moves it gets the component. Name it with
    /// [`replicate`](Self::replicate) as well if others need it, for example to show a jump.
    ///
    /// # Panics
    ///
    /// If the name is taken.
    fn drive<D: Drive>(&mut self, name: &'static str, version: u32) -> &mut Self;

    /// Lets a component of a [`Player`](crate::Player) go with them to another world of
    /// [`Worlds`](ae_gem_net::Worlds), and wait for them when their connection is lost. Other
    /// components and other entities stay behind. Raise `version` when its fields change.
    ///
    /// What must never exist twice belongs in such a component, for example what the player
    /// carries. Do not also keep it elsewhere in the world.
    ///
    /// # Panics
    ///
    /// If the name is taken.
    fn travels<C>(&mut self, name: &'static str, version: u32) -> &mut Self
    where
        C: Component + Serialize + DeserializeOwned;

    /// Lets a component of any entity go along when the entity goes over a border between two
    /// regions. What is replicated and what [`drive`](Self::drive) names goes along anyway, so
    /// this is for what only the server knows. Everything else is lost at the border.
    ///
    /// It must not name an `Entity` or a tick: both mean something else on the other side.
    ///
    /// # Panics
    ///
    /// If the name is taken.
    fn crosses<C>(&mut self, name: &'static str, version: u32) -> &mut Self
    where
        C: Component + Serialize + DeserializeOwned;

    /// What both sides have to agree on. Call it when the gems are built and everything that
    /// travels has its name. `version` is that of the game.
    fn protocol(&self, version: u32) -> Protocol;
}

impl Replicate for App {
    fn replicate_with<C>(&mut self, name: &'static str, version: u32, rules: Rules) -> &mut Self
    where
        C: Component + Serialize + DeserializeOwned,
    {
        let world = self.world_mut();
        let watched = vec![world.register_component::<C>()];
        world.get_resource_or_init::<Registry>().add(Kind {
            name,
            version,
            watched,
            rules,
            write: |entity, bytes| {
                let Some(component) = entity.get::<C>() else {
                    return false;
                };
                postcard::to_io(component, bytes).expect("writing to memory does not fail");
                true
            },
            apply: |entity, from, _| {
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

    fn command<T>(&mut self, name: &'static str, version: u32, per_second: u32) -> &mut Self
    where
        T: Serialize + DeserializeOwned + Send + Sync + 'static,
    {
        let world = self.world_mut();
        world.init_resource::<Messages<FromPlayer<T>>>();
        let channel = message::command::<T>(name, version, per_second);
        world
            .get_resource_or_init::<ToServer>()
            .known
            .push(channel.kind);
        let mut registry = world.get_resource_or_init::<Registry>();
        Registry::add_channel(&mut registry.commands, channel);
        self
    }

    fn event<T>(&mut self, name: &'static str, version: u32) -> &mut Self
    where
        T: Serialize + DeserializeOwned + Send + Sync + 'static,
    {
        let world = self.world_mut();
        world.init_resource::<Messages<FromServer<T>>>();
        let channel = message::event::<T>(name, version);
        world
            .get_resource_or_init::<ToPlayers>()
            .known
            .push(channel.kind);
        let mut registry = world.get_resource_or_init::<Registry>();
        Registry::add_channel(&mut registry.events, channel);
        self
    }

    fn drive<D: Drive>(&mut self, name: &'static str, version: u32) -> &mut Self {
        let world = self.world_mut();
        let component = world.register_component::<D>();
        world.init_resource::<Pilot<D>>();
        let mut registry = world.get_resource_or_init::<Registry>();
        let place = registry.drives.binary_search_by(|d| d.name.cmp(name));
        let Err(place) = place else {
            panic!("two things that drive are called `{name}`");
        };
        let kind = drive::kind::<D>(name, version, component);
        registry.drives.insert(place, kind);
        self.add_systems(
            FixedUpdate,
            (
                drive::drive::<D>.run_if(resource_exists::<ServerLink>),
                drive::predict::<D>.run_if(resource_exists::<ClientLink>),
            )
                .in_set(ReplicationSet::Drive)
                .after(ReplicationSet::Receive),
        )
    }

    fn travels<C>(&mut self, name: &'static str, version: u32) -> &mut Self
    where
        C: Component + Serialize + DeserializeOwned,
    {
        let mut registry = self.world_mut().get_resource_or_init::<Registry>();
        let is_taken = registry.luggage.iter().any(|kind| kind.name == name);
        assert!(!is_taken, "two components travel as `{name}`");
        registry.luggage.push(luggage::kind::<C>(name, version));
        self
    }

    fn crosses<C>(&mut self, name: &'static str, version: u32) -> &mut Self
    where
        C: Component + Serialize + DeserializeOwned,
    {
        let mut registry = self.world_mut().get_resource_or_init::<Registry>();
        let is_taken = registry.crossing.iter().any(|kind| kind.name == name);
        assert!(!is_taken, "two components cross borders as `{name}`");
        registry.crossing.push(luggage::kind::<C>(name, version));
        self
    }

    fn protocol(&self, version: u32) -> Protocol {
        let world = self.world();
        let types = world.get_resource::<Registry>().map_or(0, Registry::hash);
        // A client with other ticks would run too fast or too slowly.
        let tick = world.resource::<TickTime>().delta.as_nanos() as u64;
        Protocol {
            version,
            types: types ^ tick.wrapping_mul(0x9E37_79B9_7F4A_7C15),
        }
    }
}

/// Bits of the kinds that a record has.
pub fn check_kinds(registry: &Registry, kinds: u64) -> Read<()> {
    let known = registry.kinds.len();
    let is_known = known == MAX_KINDS || kinds >> known == 0;
    is_known.then_some(()).ok_or(Damaged)
}
