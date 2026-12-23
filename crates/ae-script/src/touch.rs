//! What scripts are told when objects touch.

use ae_ecs::prelude::*;
use ae_world::Position;
use ae_world::glam::Vec3;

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
