//! What the scene has to know about things that gems draw in passes of their own.

use std::collections::BTreeSet;

use ae_ecs::prelude::*;
use ae_world::Position;
use ae_world::glam::Vec3;

use super::pick::Hit;

/// Says what a ray meets first, at most so many metres away.
pub type CastGround = fn(&World, Position, Vec3, f32) -> Option<Hit>;

/// Ground that is not made of meshes, such as terrain. [`Picker`](super::Picker) does not know it.
#[derive(Resource, Clone, Debug, Default)]
pub struct Grounds(Vec<CastGround>);

impl Grounds {
    /// Adds some, once for each gem.
    pub fn add(&mut self, cast: CastGround) {
        self.0.push(cast);
    }

    /// The nearest ground that a ray meets.
    pub fn cast(world: &World, from: Position, direction: Vec3, reach: f32) -> Option<Hit> {
        let all = world.get_resource::<Self>()?.0.iter();
        let hits = all.filter_map(|cast| cast(world, from, direction, reach));
        hits.min_by(|a, b| a.distance.total_cmp(&b.distance))
    }
}

/// Who still loads something for the picture. Programs that do not draw all the time, such as the
/// editor, go on until nobody is left.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct Unfinished(BTreeSet<&'static str>);

impl Unfinished {
    /// Says whether a gem still loads.
    pub fn set(&mut self, who: &'static str, is_unfinished: bool) {
        if is_unfinished {
            self.0.insert(who);
        } else {
            self.0.remove(who);
        }
    }

    /// Whether everything is there.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
