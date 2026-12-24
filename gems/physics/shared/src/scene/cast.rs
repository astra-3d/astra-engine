//! Questions with rays, put together piece by piece.

use astra_engine::prelude::*;
use astra_engine::script::{One, bearer, sketch};

use crate::{Hit, Look, Physics};

type Is = fn(&World, Entity) -> bool;

fn is<S: Script>(world: &World, entity: Entity) -> bool {
    bearer::<S>(world, entity).is_some()
}

#[derive(Clone, Copy)]
enum Way {
    Along(Vec3, f32),
    To(Position),
}

/// A ray that is about to be sent, from [`Casts::cast`] or [`Casts::cast_to`]. It passes through
/// whoever sends it, and through triggers.
///
/// ```
/// use ae_gem_physics::Casts;
/// use astra_engine::prelude::*;
///
/// script! {
///     /// Shoots through its friends.
///     struct Archer {}
/// }
///
/// impl Script for Archer {
///     fn fixed_update(&mut self, me: &mut Me) {
///         let ahead = me.forward();
///         let hit = me.cast(ahead, 40.0).thick(0.1).skip::<Archer>().shown().first();
///         if let Some(hit) = hit {
///             me.other(hit.entity).destroy();
///         }
///     }
/// }
/// ```
#[must_use = "it is sent by `first`, `all` or `is_clear`"]
pub struct Cast<'w> {
    world: &'w World,
    is_tick: bool,
    from: Position,
    way: Way,
    radius: f32,
    look: Look,
    through: Vec<Entity>,
    skips: Vec<Is>,
    only: Vec<Is>,
    is_shown: bool,
}

impl<'w> Cast<'w> {
    fn new(world: &'w World, own: Entity, from: Position, way: Way) -> Self {
        Self {
            world,
            is_tick: true,
            from,
            way,
            radius: 0.0,
            look: Look::except(own),
            through: Vec::new(),
            skips: Vec::new(),
            only: Vec::new(),
            is_shown: false,
        }
    }

    /// Begins somewhere else than at the place of the object, such as at its eyes.
    pub fn from(self, place: Vec3) -> Self {
        self.from_place(Position::default() + place)
    }

    /// The same for a [`Position`], which is exact also very far away.
    pub fn from_place(mut self, place: Position) -> Self {
        self.from = place;
        self
    }

    /// A ball of this radius flies instead of a thin ray. It finds what a ray would miss
    /// narrowly, and does not fit through small gaps.
    pub fn thick(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// Passes through another object too, such as the target or a weapon.
    pub fn through(mut self, other: Entity) -> Self {
        self.through.push(other);
        self
    }

    /// Passes through all objects with a kind of script, and through what is inside of them.
    pub fn skip<S: Script>(mut self) -> Self {
        self.skips.push(is::<S>);
        self
    }

    /// Meets only objects with a kind of script, and passes through everything else, walls too.
    /// Said more than once, it meets each of these kinds.
    pub fn only<S: Script>(mut self) -> Self {
        self.only.push(is::<S>);
        self
    }

    /// Meets only what stays: floors, walls, doors and lifts.
    pub fn walls(mut self) -> Self {
        self.look.only_still = true;
        self
    }

    /// Meets triggers too.
    pub fn triggers(mut self) -> Self {
        self.look.triggers = true;
        self
    }

    /// Meets only colliders in these [`Layers`](crate::Layers).
    pub fn layers(mut self, layers: u32) -> Self {
        self.look.layers = layers;
        self
    }

    /// Draws the ray in the editor: green if its way is free, and red up to what it meets.
    pub fn shown(mut self) -> Self {
        self.is_shown = true;
        self
    }

    fn way(&self) -> (Vec3, f32) {
        match self.way {
            Way::Along(way, reach) => (way.normalize_or_zero(), reach),
            Way::To(place) => {
                let way = place - self.from;
                (way.normalize_or_zero(), way.length())
            }
        }
    }

    fn hits(&self, most: usize) -> Vec<Hit> {
        let Some(physics) = self.world.get_resource::<Physics>() else {
            return Vec::new();
        };
        let (way, reach) = self.way();
        let keep = |entity: Entity| {
            let has = |is: &Is| is(self.world, entity);
            !self.through.contains(&entity)
                && !(self.through.iter()).any(|e| physics.are_one(*e, entity))
                && !self.skips.iter().any(has)
                && (self.only.is_empty() || self.only.iter().any(has))
        };
        let found = physics.meets(self.from, self.radius, way, reach, &self.look, &keep, most);
        if self.is_shown {
            let end = found.last().filter(|_| most == 1);
            let end = end.map_or(self.from + way * reach, |hit| hit.place);
            let color = Hue::hex(if found.is_empty() {
                0x4A_DE80
            } else {
                0xF8_7171
            });
            sketch(self.world, [[self.from, end]], color, 0.0, self.is_tick);
        }
        found
    }

    /// The first thing that it meets.
    pub fn first(&self) -> Option<Hit> {
        self.hits(1).pop()
    }

    /// Everything on its way, the nearest first. Each object with a collider is there once.
    pub fn all(&self) -> Vec<Hit> {
        self.hits(usize::MAX)
    }

    /// Whether it meets nothing.
    pub fn is_clear(&self) -> bool {
        self.first().is_none()
    }
}

/// Rays of all kinds, for [`Me`] and for [`One`] of a crowd.
pub trait Casts {
    /// A ray from its place along a way, up to a distance.
    fn cast(&self, way: Vec3, reach: f32) -> Cast<'_>;
    /// A ray from its place to another one, to know whether something is between them.
    fn cast_to(&self, place: Vec3) -> Cast<'_>;
}

impl Casts for Me<'_> {
    fn cast(&self, way: Vec3, reach: f32) -> Cast<'_> {
        let way = Way::Along(way, reach);
        let mut cast = Cast::new(self.peek(), self.entity(), self.place(), way);
        cast.is_tick = self.is_tick();
        cast
    }

    fn cast_to(&self, place: Vec3) -> Cast<'_> {
        let way = Way::To(Position::default() + place);
        let mut cast = Cast::new(self.peek(), self.entity(), self.place(), way);
        cast.is_tick = self.is_tick();
        cast
    }
}

impl Casts for One<'_> {
    fn cast(&self, way: Vec3, reach: f32) -> Cast<'_> {
        let way = Way::Along(way, reach);
        Cast::new(self.peek(), self.entity(), self.place(), way)
    }

    fn cast_to(&self, place: Vec3) -> Cast<'_> {
        let way = Way::To(Position::default() + place);
        Cast::new(self.peek(), self.entity(), self.place(), way)
    }
}
