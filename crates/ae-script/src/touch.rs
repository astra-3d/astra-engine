//! What scripts are told when objects touch.

use std::collections::BTreeMap;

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
    /// What held it to something else broke.
    Broke,
}

/// Who is told what in this tick. Whoever notices touches fills it before
/// [`Reactions`](crate::Reactions), and empties it in the next tick.
#[derive(Resource, Clone, Debug, Default)]
pub struct Meetings(pub Vec<(Entity, Meeting)>);

/// What characters walk against in this tick. Whoever moves them replaces it before
/// [`Reactions`](crate::Reactions).
#[derive(Resource, Clone, Debug, Default)]
pub struct Bumps(pub Vec<(Entity, Collision)>);

/// Two colliders that touch.
#[derive(Clone, Copy, Debug)]
struct Pair {
    /// The objects to which they belonged when they began.
    wholes: [Entity; 2],
    is_trigger: bool,
    is_new: bool,
}

/// Everything that touches now. Whoever fills [`Meetings`] keeps it.
#[derive(Resource, Clone, Debug, Default)]
pub struct Touching(BTreeMap<[Entity; 2], Pair>);

impl Touching {
    /// Begins a tick: what began in the last one is no longer new.
    pub fn go_on(&mut self) {
        for pair in self.0.values_mut() {
            pair.is_new = false;
        }
    }

    /// Two colliders begin to touch. `wholes` are the objects to which they belong.
    pub fn begin(&mut self, parts: [Entity; 2], wholes: [Entity; 2], is_trigger: bool) {
        let is_turned = parts[0] > parts[1];
        let turn = |[a, b]: [Entity; 2]| if is_turned { [b, a] } else { [a, b] };
        let pair = Pair {
            wholes: turn(wholes),
            is_trigger,
            is_new: true,
        };
        self.0.insert(turn(parts), pair);
    }

    /// Two colliders no longer touch. Gives the objects to which they belonged, which may not be
    /// known any more in another way.
    pub fn end(&mut self, [a, b]: [Entity; 2]) -> Option<[Entity; 2]> {
        let is_turned = a > b;
        let pair = self.0.remove(&if is_turned { [b, a] } else { [a, b] })?;
        let [x, y] = pair.wholes;
        Some(if is_turned { [y, x] } else { [x, y] })
    }

    /// Who touches whom since an earlier tick, and whether one of them is a trigger. Each pair
    /// comes once from each side, however many colliders it has.
    pub(crate) fn lasting(&self) -> impl Iterator<Item = (Entity, Entity, bool)> {
        let mut all = Vec::new();
        for (&[a, b], pair) in self.0.iter().filter(|(_, pair)| !pair.is_new) {
            let [x, y] = pair.wholes;
            for (own, whole, other) in [(a, x, y), (b, y, x)] {
                all.push((own, other, pair.is_trigger));
                if whole != own {
                    all.push((whole, other, pair.is_trigger));
                }
            }
        }
        all.sort_unstable();
        all.dedup();
        all.into_iter()
    }
}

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
