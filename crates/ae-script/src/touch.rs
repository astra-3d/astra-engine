//! What scripts are told when objects touch.

use ae_ecs::prelude::*;
use ae_scene::Child;
use ae_world::Position;
use ae_world::glam::Vec3;

use crate::Script;
use crate::run::Live;

/// What an object has met.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Collision {
    /// The other object. If its collider belongs to the body of an object above it, it is that
    /// one.
    pub other: Entity,
    /// The object with the collider that was met.
    pub part: Entity,
    /// Where.
    pub place: Position,
    /// The way out of the other one.
    pub normal: Vec3,
    /// How fast they moved towards each other, in m/s.
    pub speed: f32,
}

/// Something that scripts on an object are told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Meeting {
    /// It touches something solid.
    Hit(Collision),
    /// It no longer does.
    Left(Entity),
    /// Something came into a trigger.
    Entered(Entity),
    /// Something left a trigger.
    Exited(Entity),
}

/// Who is told what in this tick. Whoever notices touches fills it before
/// [`Reactions`](crate::Reactions), and empties it in the next tick.
#[derive(Resource, Clone, Debug, Default)]
pub struct Meetings(pub Vec<(Entity, Meeting)>);

/// What the player has done with something of the interface of a game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Signal {
    /// A button was clicked.
    Clicked,
    /// A slider was moved to this value.
    Changed(f32),
    /// The player wrote something else into a field.
    Written,
    /// The player pressed Enter in a field.
    Entered,
}

/// What the player has done in this frame, and with which entity. Whoever draws the interface
/// replaces it in each frame before [`Answers`](crate::Answers).
#[derive(Resource, Clone, Debug, Default)]
pub struct Signals(pub Vec<(Entity, Signal)>);

/// An entity and everything that it is inside of.
pub(crate) fn upwards(world: &World, entity: Entity) -> impl Iterator<Item = Entity> + '_ {
    let above = |e: &Entity| world.get::<Child>(*e).map(Child::parent);
    std::iter::successors(Some(entity), above)
}

/// Whoever has a kind of script: the object itself, or the nearest one that it is inside of. A
/// shot meets the shield of a knight, and the script is on the knight.
pub fn bearer<S: Script>(world: &World, entity: Entity) -> Option<Entity> {
    upwards(world, entity).find(|e| world.get::<Live<S>>(*e).is_some())
}
