//! What entities have.

use std::sync::Arc;

use astra_engine::prelude::*;

/// What moves a body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Moves {
    /// Gravity, collisions and [`Pushes`].
    #[default]
    Freely,
    /// Only whoever changes its [`Transform`]. It pushes others away and nothing stops it, like
    /// a lift or a door.
    ByRules,
}

/// Axes of the world along and around which a free body does not move.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Locks {
    /// It does not move along x, y or z.
    pub walk: [bool; 3],
    /// It does not turn around x, y or z.
    pub turn: [bool; 3],
}

impl Locks {
    /// It never falls over, like a person.
    pub const UPRIGHT: Self = Self {
        walk: [false; 3],
        turn: [true, false, true],
    };
}

/// Lets an entity move with everything that is a part of it. It needs a [`Collider`], its own
/// or one that is [`PartOf`] it, to touch others.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Transform, Velocity, Pushes)]
pub struct Body {
    /// What moves it.
    pub moves: Moves,
    /// Its mass in kilograms, spread evenly over its colliders.
    pub mass: f32,
    /// How much of gravity it feels: 1 for all, 0 to float, less than 0 to rise.
    pub gravity: f32,
    /// How quickly it loses speed by itself, in shares of its speed in a second.
    pub drag: f32,
    /// How quickly it stops turning by itself.
    pub spin_drag: f32,
    /// It falls asleep if no point of it is faster than this for half a second, in m/s. Then it
    /// costs nothing, until something touches it or it gets another speed. 0 keeps it awake.
    pub sleeps_below: f32,
    /// Ways in which it cannot move.
    pub locks: Locks,
    /// Never passes through other moving bodies, however fast it is. This costs more. Fast
    /// bodies stop at things that do not move in any case.
    pub is_bullet: bool,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            moves: Moves::Freely,
            mass: 1.0,
            gravity: 1.0,
            drag: 0.0,
            spin_drag: 0.05,
            sleeps_below: 0.05,
            locks: Locks::default(),
            is_bullet: false,
        }
    }
}

impl Body {
    /// One that moves only [by rules](Moves::ByRules).
    pub fn by_rules() -> Self {
        Self {
            moves: Moves::ByRules,
            ..Self::default()
        }
    }
}

/// How a body moves. Change it to give the body another speed at once.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Velocity {
    /// Metres in a second, along the axes of the world.
    pub linear: Vec3,
    /// Radians in a second, around the axes of the world.
    pub angular: Vec3,
}

/// What acts on a free body in the next tick. It is empty again afterwards.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Pushes {
    pub(crate) force: Vec3,
    /// Around the place of the entity, which need not be the middle of its mass.
    pub(crate) torque: Vec3,
    pub(crate) impulse: Vec3,
    pub(crate) spin: Vec3,
}

impl Pushes {
    /// Pushes it for the whole tick, in newtons. Do it in every tick for something that goes
    /// on, like an engine.
    pub fn push(&mut self, force: Vec3) {
        self.force += force;
    }

    /// The same at a point, given by the way from the place of the entity to it. It also turns
    /// the body.
    pub fn push_at(&mut self, force: Vec3, way: Vec3) {
        self.force += force;
        self.torque += way.cross(force);
    }

    /// Pushes it once and at once, like a hit or a jump, in newton seconds: a body of 1 kg is 1
    /// m/s faster after 1.
    pub fn kick(&mut self, impulse: Vec3) {
        self.impulse += impulse;
    }

    /// The same at a point, given by the way from the place of the entity to it.
    pub fn kick_at(&mut self, impulse: Vec3, way: Vec3) {
        self.impulse += impulse;
        self.spin += way.cross(impulse);
    }

    /// Turns it for the whole tick, in newton metres around the axes of the world.
    pub fn twist(&mut self, torque: Vec3) {
        self.torque += torque;
    }
}

/// The form of a [`Collider`], around the place of its entity. The scale of the [`Transform`]
/// changes it too.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// A box with these sides.
    Box(Vec3),
    /// A ball with this radius. With an uneven scale, it is as large as its longest axis.
    Ball(f32),
    /// An upright cylinder with round ends. This is the best form for people.
    Capsule {
        /// The radius.
        radius: f32,
        /// From one end to the other, with the round ends.
        height: f32,
    },
    /// An upright cylinder.
    Cylinder {
        /// The radius.
        radius: f32,
        /// From one end to the other.
        height: f32,
    },
    /// A cone that points up. Its middle is at half its height.
    Cone {
        /// The radius at the bottom.
        radius: f32,
        /// From the bottom to the tip.
        height: f32,
    },
    /// The form that a tight foil around these points would have.
    Hull(Arc<Vec<Vec3>>),
    /// Triangles, as they are. For things that do not move, such as buildings. A
    /// [free](Moves::Freely) body becomes a [`Hull`](Self::Hull) instead, because triangles
    /// have no inside.
    Mesh(Arc<Triangles>),
    /// Ground made of heights, which is quicker and smaller than triangles. For things that do
    /// not move, like [`Mesh`](Self::Mesh). It cannot be mirrored.
    Ground(Arc<Heights>),
}

/// The heights of a [`Shape::Ground`], at the corners of squares.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heights {
    /// How many there are along x and along z. Both at least 2.
    pub count: [usize; 2],
    /// From one to the next, in metres.
    pub spacing: f32,
    /// In metres. Rows go from low to high z, and in a row x grows. The entity is in the
    /// middle of them. The first and the last corner of a square are joined by the edge
    /// between its two triangles.
    pub heights: Vec<f32>,
    /// The numbers of heights in the middle of a hole. A triangle with two of them is not there.
    pub holes: Vec<usize>,
}

/// The triangles of a [`Shape::Mesh`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Triangles {
    /// The corners.
    pub points: Vec<Vec3>,
    /// Three corners for each triangle, against the clock as seen from outside.
    pub corners: Vec<[u32; 3]>,
}

/// Which colliders meet: both have to be in a layer that the other one looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Layers {
    /// The layers that it is in, one for each bit.
    pub own: u32,
    /// The layers that it meets.
    pub meets: u32,
}

impl Default for Layers {
    fn default() -> Self {
        Self {
            own: 1,
            meets: u32::MAX,
        }
    }
}

/// A form that others cannot pass. Without a [`Body`] it stays where it is.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Transform)]
pub struct Collider {
    /// Its form.
    pub shape: Shape,
    /// Where its middle is, seen from the entity.
    pub middle: Vec3,
    /// Others pass through it, and it only notices them.
    pub is_trigger: bool,
    /// How much it holds on to what slides over it: 0 for ice, 1 for rubber.
    pub friction: f32,
    /// How high things jump back: 0 for sand, 1 to never lose speed.
    pub bounce: f32,
    /// Whom it meets.
    pub layers: Layers,
}

impl Collider {
    /// A solid one with ordinary friction.
    pub fn new(shape: Shape) -> Self {
        Self {
            shape,
            middle: Vec3::ZERO,
            is_trigger: false,
            friction: 0.5,
            bounce: 0.0,
            layers: Layers::default(),
        }
    }

    /// One that only notices who is in it.
    pub fn trigger(shape: Shape) -> Self {
        Self {
            is_trigger: true,
            ..Self::new(shape)
        }
    }
}

/// Makes the [`Collider`] of this entity belong to the [`Body`] of another one. If the entity
/// has a body itself, this does nothing.
///
/// Physics moves only the entity with the body. Whoever adds this also moves this entity.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct PartOf {
    /// The entity with the body.
    pub body: Entity,
    /// Where this entity is, seen from the body, in metres: the scale of the body is already in
    /// it.
    pub place: Vec3,
    /// How it is turned, seen from the body.
    pub turn: Quat,
}
