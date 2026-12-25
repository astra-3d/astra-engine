//! Finds ways round walls, up stairs and through doors, and lets thousands walk them without
//! running into each other.
//!
//! Give a [`Character`] a [`Trip`], and it goes there. [`Way`] tells how that goes.
//!
//! ```
//! use ae_gem_navigation::{NavigationGem, Trip, Way};
//! use ae_gem_physics::{Character, Collider, PhysicsGem, Shape};
//! use astra_engine::prelude::*;
//!
//! let mut app = App::new();
//! app.add_gem(PhysicsGem).add_gem(NavigationGem);
//! let mut put = |size: Vec3, place: Vec3| {
//!     let form = Collider::new(Shape::Box(size));
//!     app.world_mut().spawn((form, Transform::at(place)));
//! };
//! put(Vec3::new(40.0, 1.0, 40.0), Vec3::Y * -0.5);
//! put(Vec3::new(1.0, 3.0, 12.0), Vec3::Y * 1.5);
//! // The wall is between the two.
//! let goal = Position::default() + Vec3::X * 5.0;
//! let walker = (Character::default(), Trip::to(goal, 4.0), Transform::at(Vec3::new(-5.0, 0.95, 0.0)));
//! let walker = app.world_mut().spawn(walker).id();
//! app.run_ticks(60 * 10).unwrap();
//! assert!(app.world().get::<Way>(walker).unwrap().has_arrived());
//! ```
//!
//! # In a script
//!
//! ```
//! use ae_gem_navigation::Travels;
//! use astra_engine::prelude::*;
//!
//! script! {
//!     /// Hunts the player, round every corner.
//!     pub struct Hunter {
//!         /// How fast it runs.
//!         speed: f32 = 3.5,
//!     }
//! }
//!
//! impl Script for Hunter {
//!     fn start(&mut self, me: &mut Me) {
//!         if let Some(player) = me.find("Player") {
//!             me.go_after(player, self.speed);
//!         }
//!     }
//! }
//! ```
//!
//! # How it works
//!
//! There is nothing to prepare. Where somebody walks, the gem measures the ground: it looks down
//! on a grid of cells and tests whether that size of character has room there. When something
//! that others have to walk round comes, goes or has been moved, the tiles around it are measured
//! again.
//!
//! Everybody who goes to the same place shares one search, which runs from there to them. So ten
//! thousand who hunt one player cost little more than one.
//!
//! # Limits
//!
//! Ladders, doors and lifts are not found by themselves: a [`Passage`] tells where they are. Jumps
//! and drops are found for those whose [`Traveller`] says how far they go, but on ledges and gaps
//! narrower than 1 m some are missed. What moves all the time, like a lift, counts where it was when it last lay still. Land has
//! a floor only where physics has loaded it.
//!
//! # Network
//!
//! Nothing replicates or persists. The server finds the ways, and clients see characters move.

mod air;
mod aloud;
mod around;
mod cross;
mod fly;
mod goal;
mod habit;
mod mark;
#[cfg(test)]
mod mark_tests;
mod parts;
mod steer;
#[cfg(test)]
mod tests;
mod tile;
mod travel;
mod walk;
mod watch;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use ae_gem_physics::{Character, PhysicsGem, Simulate};
use astra_engine::prelude::*;
use astra_engine::script::Scripts;

pub use around::Nearby;
pub use fly::Flyer;
use goal::{Goal, Tiles};
pub use habit::{Habits, HabitsOne};
pub use mark::{Area, Calls, How, Passage, Traveller, Wanted};
pub use parts::{AREA, FLYER, PASSAGE, TRAVELLER};
use tile::{Size, TileId};
pub use travel::{Travels, TravelsOne};

/// The part of [`FixedUpdate`] in which ways are found. It runs after
/// scripts and before [`Simulate`](ae_gem_physics::Simulate).
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Navigate;

/// Lets every [`Character`] with a [`Trip`] find its way.
#[derive(Clone, Copy, Debug, Default)]
pub struct NavigationGem;

impl Gem for NavigationGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn requires(&self, needs: &mut Requirements) {
        needs.gem::<PhysicsGem>();
    }

    fn build(&self, app: &mut App) {
        parts::add(app);
        app.init_resource::<Paths>()
            .init_resource::<Calls>()
            .init_resource::<air::Air>()
            .init_resource::<fly::Quests>()
            .configure_sets(FixedUpdate, Navigate.after(Scripts).before(Simulate))
            .add_systems(
                FixedUpdate,
                (
                    parts::connect,
                    watch::watch,
                    mark::mark,
                    mark::relearn,
                    walk::think,
                    walk::search,
                    steer::steer,
                    cross::cross,
                    cross::call,
                    (fly::think, fly::search, fly::fly).chain(),
                )
                    .chain()
                    .in_set(Navigate),
            )
            .add_systems(FixedUpdate, aloud::think_aloud.after(Navigate));
    }
}

/// Where a [`Trip`] leads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Destination {
    /// A place on the ground, or in the air for a [`Flyer`].
    Place(Position),
    /// Another entity, wherever it goes.
    Entity(Entity),
}

/// Sends a [`Character`] or a [`Flyer`] somewhere. Without it, that is no longer led.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Way)]
pub struct Trip {
    /// Where to.
    pub to: Destination,
    /// How fast, in m/s.
    pub speed: f32,
    /// It has arrived this near to it, in metres.
    pub near: f32,
}

impl Trip {
    /// To a place.
    pub fn to(place: Position, speed: f32) -> Self {
        Self {
            to: Destination::Place(place),
            speed,
            near: 0.3,
        }
    }

    /// After somebody, until it is 1 m away or touches them.
    pub fn after(entity: Entity, speed: f32) -> Self {
        Self {
            to: Destination::Entity(entity),
            speed,
            near: 1.0,
        }
    }
}

/// How a [`Trip`] goes on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Going {
    /// It still looks for a way.
    #[default]
    Looking,
    /// It walks.
    Walking,
    /// It is there. In a crowd, those around the first one are there too.
    There,
    /// There is no way, as far as it can see. It looks again from time to time.
    NoWay,
}

/// Where somebody with a [`Trip`] is on the way. Only for reading.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Way {
    going: Going,
    left: f32,
    walk: walk::Walker,
}

impl Way {
    /// How the trip goes on.
    pub fn going(&self) -> Going {
        self.going
    }

    /// Whether it already tells about this trip, and not about the one before.
    pub fn is_for(&self, trip: &Trip) -> bool {
        self.walk.trip.is_some_and(|own| own.to == trip.to)
    }

    /// Whether it is there.
    pub fn has_arrived(&self) -> bool {
        self.going == Going::There
    }

    /// The passage in which it is, and how it gets through. For animations, such as climbing. A
    /// jump that nobody has marked has [`Entity::PLACEHOLDER`] for it.
    pub fn crossing(&self) -> Option<(How, Entity)> {
        let cross = self.walk.cross.as_ref();
        cross.map(|cross| (cross.link.how, cross.link.passage))
    }

    /// About how far it still has to walk, in metres.
    pub fn left(&self) -> f32 {
        self.left
    }
}

type Walkable = With<Character>;

/// What is known about the ground and the ways on it.
#[derive(Resource, Default)]
pub struct Paths {
    tiles: Tiles,
    goals: HashMap<GoalKey, Goal>,
    /// Tiles that somebody waits for, the first ones first.
    wanted: Vec<TileId>,
    is_wanted: HashSet<TileId>,
    /// Tiles for which somebody asked who could only look.
    asked: Mutex<Vec<TileId>>,
    /// Passages and areas.
    marks: mark::Marks,
    /// What doors and lifts are told after this tick.
    calls: Vec<(Entity, Wanted)>,
    tick: u64,
}

/// All who want to go here share a search. For those who hunt somebody from far away, "here" is
/// larger.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct GoalKey {
    /// Who is hunted.
    who: Option<Entity>,
    size: Size,
    /// Cells, divided by two this many times.
    coarse: u8,
    at: [i64; 3],
}

impl Paths {
    /// How many tiles of ground it knows. For tools.
    pub fn tiles(&self) -> usize {
        self.tiles.0.len()
    }

    /// How many places somebody is on the way to. For tools.
    pub fn goals(&self) -> usize {
        self.goals.len()
    }

    fn want(&mut self, tile: TileId) {
        if !self.tiles.0.contains_key(&tile) && self.is_wanted.insert(tile) {
            self.wanted.push(tile);
        }
    }

    /// Forgets some tiles, and all ways across them.
    fn forget(&mut self, is_old: impl Fn(TileId) -> bool) {
        let old: Vec<TileId> = self
            .tiles
            .0
            .keys()
            .copied()
            .filter(|t| is_old(*t))
            .collect();
        for tile in &old {
            self.tiles.0.remove(tile);
        }
        if !old.is_empty() {
            let goals = &mut self.goals;
            goals.retain(|_, goal| !old.iter().any(|tile| goal.knows(*tile)));
        }
    }

    fn keep(&mut self, tile: TileId, made: tile::Tile) {
        self.is_wanted.remove(&tile);
        self.tiles.0.insert(tile, Arc::new(made));
    }
}

/// The code in the manual has to work.
#[cfg(doctest)]
mod manual {
    #[doc = include_str!("../../../../docs/manual/navigation.md")]
    struct Navigation;
}
