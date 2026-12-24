//! What holds bodies together.

use std::f32::consts::PI;
use std::mem::discriminant;

use astra_engine::ecs::entity::{EntityHashMap, EntityHashSet};
use astra_engine::ecs::system::SystemParam;
use astra_engine::prelude::*;
use rapier3d::prelude as r;

use crate::physics::entity_of;
use crate::step::STIR;
use crate::{Body, PartOf, Physics};

/// How quickly a motor reaches its speed, if it is strong enough: within some hundredths of a
/// second.
const EAGER: f32 = 100.0;

/// Turns or moves a [`Joint`] by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motor {
    /// In degrees in a second for a hinge, and in m/s for a slider.
    pub speed: f32,
    /// The most that it can do, in newton metres for a hinge and in newtons for a slider. With
    /// a speed of 0 this is a brake.
    pub force: f32,
}

/// The way in which a [`Joint`] holds a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Link {
    /// Nothing can move, as if it were glued.
    Fixed,
    /// It turns around the axis, like a door or a wheel.
    Hinge {
        /// How far it can turn against the clock and with it, in degrees from where it was
        /// joined, such as `[-90, 0]`. Without this it turns freely.
        range: Option<[f32; 2]>,
        /// What turns it.
        motor: Option<Motor>,
    },
    /// It turns in every way around the place, like a shoulder or the link of a chain.
    Ball,
    /// Like a ball, but it cannot turn all the way, like a shoulder or a hip.
    Socket {
        /// How far the axis can lean to each side, in degrees.
        swing: f32,
        /// How far it can turn around the axis to each side, in degrees.
        twist: f32,
    },
    /// It slides along the axis without turning, like a drawer.
    Slider {
        /// How far it can go, in metres from where it was joined.
        range: Option<[f32; 2]>,
        /// What moves it.
        motor: Option<Motor>,
    },
    /// It can come nearer, but not go further away.
    Rope {
        /// In metres. 0 for as far as the two ends are when they are joined.
        length: f32,
    },
    /// It is pulled and pushed until it is this far away.
    Spring {
        /// In metres. 0 for as far as the two ends are when they are joined.
        length: f32,
        /// The force for each metre that is missing, in N/m.
        stiffness: f32,
        /// How quickly it stops to swing, in N·s/m.
        damping: f32,
    },
}

impl Link {
    /// A hinge that turns freely.
    pub const HINGE: Self = Self::Hinge {
        range: None,
        motor: None,
    };
    /// A slider without an end.
    pub const SLIDER: Self = Self::Slider {
        range: None,
        motor: None,
    };
}

/// Holds the [`Body`] of an entity to another one, or to the world.
///
/// The two are joined as they are when this is added, so put them in their places first. The
/// entity can also be [`PartOf`] a body: one body can have many joints in this way.
///
/// ```
/// use ae_gem_physics::{Body, Collider, Joint, Link, PhysicsGem, Shape};
/// use astra_engine::prelude::*;
///
/// let mut app = App::new();
/// app.add_gem(PhysicsGem);
/// let door = (Body::default(), Collider::new(Shape::Box(Vec3::new(1.0, 2.0, 0.1))));
/// // The hinge is on its left side, and stands upright.
/// let hinge = Joint::new(None, Link::HINGE).at(Vec3::X * -0.5).around(Vec3::Y);
/// let door = app.world_mut().spawn((door, hinge, Transform::at(Vec3::Y))).id();
/// app.run_ticks(20).unwrap();
/// let place = app.world().get::<Transform>(door).unwrap().translation;
/// assert!(place.distance(Vec3::Y) < 0.01);
/// ```
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Transform)]
pub struct Joint {
    /// What holds it. Without one, or if that has no body, it is held by the world.
    pub to: Option<Entity>,
    /// How it is held.
    pub link: Link,
    /// Where it is held, seen from the entity, before its scale.
    pub place: Vec3,
    /// What it turns around or slides along, seen from the entity.
    pub axis: Vec3,
    /// The other end of a rope or spring, seen from what holds it and before its scale. Seen
    /// from `place` if the world holds it.
    pub there: Vec3,
    /// How the entity is turned, seen from what holds it, where the angles of a hinge or a socket
    /// are 0. Without it, that is how it is when the two are joined.
    pub rest: Option<Quat>,
    /// Whether the two bodies still collide with each other. Things without a body, such as
    /// walls, always do.
    pub collides: bool,
    /// It breaks at a pull of this many newtons, and [`Physics::broken`] tells.
    pub strength: f32,
}

impl Joint {
    /// Held at the place of the entity, with an upright axis. It never breaks.
    pub fn new(to: Option<Entity>, link: Link) -> Self {
        Self {
            to,
            link,
            place: Vec3::ZERO,
            axis: Vec3::Y,
            there: Vec3::ZERO,
            rest: None,
            collides: false,
            strength: f32::INFINITY,
        }
    }

    /// Held at another place, seen from the entity.
    #[must_use]
    pub fn at(mut self, place: Vec3) -> Self {
        self.place = place;
        self
    }

    /// Turns around or slides along another axis, seen from the entity.
    #[must_use]
    pub fn around(mut self, axis: Vec3) -> Self {
        self.axis = axis;
        self
    }

    fn is_sound(&self) -> bool {
        self.rest.is_none_or(|r| r.is_finite() && r.length() > 0.5)
            && self.place.is_finite()
            && self.axis.is_finite()
            && self.there.is_finite()
    }

    /// Whether going from the other one to this one does not need new ends.
    fn has_same_ends(&self, other: &Self) -> bool {
        self.to == other.to
            && self.place == other.place
            && self.axis == other.axis
            && self.there == other.there
            && self.rest == other.rest
            && discriminant(&self.link) == discriminant(&other.link)
    }

    /// How it is for Rapier. `ends` are on the other body and on this one, and `apart` is how
    /// far away from each other they were.
    fn cook(&self, ends: [r::Pose; 2], apart: f32) -> r::GenericJoint {
        let mask = match self.link {
            Link::Fixed => r::JointAxesMask::LOCKED_FIXED_AXES,
            Link::Hinge { .. } => r::JointAxesMask::LOCKED_REVOLUTE_AXES,
            Link::Ball | Link::Socket { .. } => r::JointAxesMask::LOCKED_SPHERICAL_AXES,
            Link::Slider { .. } => r::JointAxesMask::LOCKED_PRISMATIC_AXES,
            Link::Rope { .. } | Link::Spring { .. } => r::JointAxesMask::empty(),
        };
        let mut new = r::GenericJoint::new(mask);
        let long = |length: f32| {
            let length = if length > 0.0 { length } else { apart };
            if length.is_finite() {
                length.max(1e-3)
            } else {
                apart
            }
        };
        let mut limit = |axis, range: Option<[f32; 2]>, unit: f32, most: f32| {
            let Some([a, b]) = range else { return };
            let (low, high) = (a.min(b) * unit, a.max(b) * unit);
            if low.is_nan() || high.is_nan() || (low <= -most && high >= most) {
                return;
            }
            new.set_limits(axis, [low.max(-most), high.min(most)]);
        };
        let degree = 1_f32.to_radians();
        let motor = match self.link {
            Link::Hinge { range, motor } => {
                limit(r::JointAxis::AngX, range, degree, PI);
                motor.map(|m| (r::JointAxis::AngX, m.speed * degree, m.force))
            }
            Link::Slider { range, motor } => {
                limit(r::JointAxis::LinX, range, 1.0, f32::MAX);
                motor.map(|m| (r::JointAxis::LinX, m.speed, m.force))
            }
            Link::Rope { length } => {
                new = r::RopeJoint::new(long(length)).into();
                None
            }
            Link::Spring {
                length,
                stiffness,
                damping,
            } => {
                let sound = |v: f32| if v.is_finite() { v.max(0.0) } else { 0.0 };
                new = r::SpringJoint::new(long(length), sound(stiffness), sound(damping)).into();
                None
            }
            Link::Socket { swing, twist } => {
                let both = |angle: f32| Some([-angle.abs(), angle.abs()]);
                limit(r::JointAxis::AngX, both(twist), degree, PI);
                limit(r::JointAxis::AngY, both(swing), degree, PI);
                limit(r::JointAxis::AngZ, both(swing), degree, PI);
                None
            }
            Link::Fixed | Link::Ball => None,
        };
        if let Some((axis, speed, force)) = motor
            && speed.is_finite()
            && force > 0.0
        {
            new.set_motor_velocity(axis, speed, EAGER);
            new.set_motor_max_force(axis, force);
        }
        new.set_local_frame1(ends[0]).set_local_frame2(ends[1]);
        new.set_contacts_enabled(self.collides);
        new
    }
}

pub(crate) struct JointEntry {
    handle: r::ImpulseJointHandle,
    /// As it was asked for.
    joint: Joint,
    apart: f32,
}

/// All joints that are simulated.
#[derive(Default)]
pub(crate) struct Joints {
    all: EntityHashMap<JointEntry>,
    /// Those that have changed, or wait for their body.
    new: EntityHashSet,
    /// What stands for the world.
    world: Option<r::RigidBodyHandle>,
    pub broken: Vec<Entity>,
}

/// What entities ask for.
#[derive(SystemParam)]
pub(crate) struct AskedJoints<'w, 's> {
    all: Query<'w, 's, &'static Joint>,
    new: Query<'w, 's, Entity, Changed<Joint>>,
    moved: Query<'w, 's, Entity, (Changed<PartOf>, With<Joint>)>,
    gone: RemovedComponents<'w, 's, Joint>,
    places: Query<'w, 's, (&'static Sector, &'static Transform, Option<&'static PartOf>)>,
    bodies: Query<'w, 's, (), With<Body>>,
}

impl Physics {
    /// The joints that broke in the last tick, by their entity. They have lost their [`Joint`].
    pub fn broken(&self) -> &[Entity] {
        &self.joints.broken
    }

    /// Joints go with their bodies, and wait for new ones.
    pub(crate) fn unjoin(&mut self, body: r::RigidBodyHandle) {
        for (.., joint) in self.world.impulse_joints_with(body) {
            let entity = entity_of(joint.data.user_data);
            self.joints.all.remove(&entity);
            self.joints.new.insert(entity);
        }
    }

    fn remove_joint(&mut self, entity: Entity) {
        if let Some(old) = self.joints.all.remove(&entity) {
            self.world.remove_impulse_joint(old.handle);
            self.stirred = STIR;
        }
    }

    /// The body of an entity or that it is a part of, and where the entity is in it.
    fn seat(&self, entity: Entity, part: Option<&PartOf>) -> Option<(r::RigidBodyHandle, r::Pose)> {
        if let Some(body) = self.bodies.get(&entity) {
            return Some((body.handle, r::Pose::IDENTITY));
        }
        let part = part.filter(|p| p.place.is_finite() && p.turn.is_finite())?;
        let body = self.bodies.get(&part.body)?;
        let within = r::Pose::from_parts(part.place, part.turn.normalize());
        Some((body.handle, within))
    }

    fn world_body(&mut self) -> r::RigidBodyHandle {
        *self.joints.world.get_or_insert_with(|| {
            let nobody = u128::from(Entity::PLACEHOLDER.to_bits());
            let body = r::RigidBodyBuilder::fixed().user_data(nobody);
            self.world.insert_body(body)
        })
    }

    /// Joins two bodies. Returns whether it has to be tried again.
    fn set_joint(&mut self, entity: Entity, asked: &AskedJoints<'_, '_>) -> bool {
        let Ok(joint) = asked.all.get(entity).copied() else {
            self.remove_joint(entity);
            return false;
        };
        let Ok((_, transform, part)) = asked.places.get(entity) else {
            return false;
        };
        if !joint.is_sound() {
            log::warn!(%entity, "a joint has numbers that are none");
            self.remove_joint(entity);
            return false;
        }
        if let Some(old) = self.joints.all.get_mut(&entity)
            && old.joint.has_same_ends(&joint)
            && !asked.moved.contains(entity)
            && let Some(now) = self.world.impulse_joints.get_mut(old.handle, true)
        {
            old.joint = joint;
            let ends = [now.data.local_frame1, now.data.local_frame2];
            let user_data = now.data.user_data;
            now.data = joint.cook(ends, old.apart);
            now.data.user_data = user_data;
            self.stirred = STIR;
            return false;
        }
        self.remove_joint(entity);
        let Some((own, within)) = self.seat(entity, part) else {
            // Its body may still come.
            return true;
        };
        let place = |handle| self.world.bodies.get(handle).map(|b| *b.position());
        let Some(at) = place(own) else { return true };

        let is_line = matches!(joint.link, Link::Rope { .. } | Link::Spring { .. });
        let turn = joint.axis.try_normalize().unwrap_or(Vec3::Y);
        let turn = Quat::from_rotation_arc(Vec3::X, turn);
        let end = within * r::Pose::from_parts(joint.place * transform.scale, turn);
        let here = at * end;
        let mut there = here;
        let mut other = None;
        if let Some(to) = joint.to {
            let Ok((sector, transform, part)) = asked.places.get(to) else {
                // It is gone, and nothing holds this one any more.
                return false;
            };
            let seat = self.seat(to, part);
            if seat.is_none() && asked.bodies.contains(to) {
                return true;
            }
            let pose = match seat {
                Some((body, within)) => {
                    other = Some(body);
                    let Some(at) = place(body) else { return true };
                    at * within
                }
                None => self.pose((*sector, *transform)),
            };
            if let Some(rest) = joint.rest {
                there.rotation = pose.rotation * rest.normalize() * turn;
            }
            if is_line {
                there.translation = pose.transform_point(joint.there * transform.scale);
            }
        } else if is_line {
            there.translation += joint.there;
        }
        if other == Some(own) {
            log::warn!(%entity, "a joint cannot hold a body to itself");
            return false;
        }
        let other = other.unwrap_or_else(|| self.world_body());
        let Some(from) = self.world.bodies.get(other).map(|b| *b.position()) else {
            return true;
        };
        let apart = here.translation.distance(there.translation);
        if !apart.is_finite() {
            return false;
        }
        let mut data = joint.cook([from.inverse() * there, end], apart);
        data.user_data = u128::from(entity.to_bits());
        let handle = self.world.insert_impulse_joint(other, own, data);
        let entry = JointEntry {
            handle,
            joint,
            apart,
        };
        self.joints.all.insert(entity, entry);
        self.stirred = STIR;
        false
    }

    /// Finds joints that were pulled too hard in the last step.
    fn find_broken(&mut self) {
        // Rapier divides a step again, and says what a joint did in the last part.
        let times = &self.world.integration_parameters;
        let step = times.dt / times.num_solver_iterations as f32;
        for (entity, entry) in &self.joints.all {
            if !entry.joint.strength.is_finite() {
                continue;
            }
            let Some(joint) = self.world.impulse_joints.get(entry.handle) else {
                continue;
            };
            // Ropes, springs and the ends of sliders pull along x.
            let data = &joint.data;
            let along = data.limits[0].impulse.abs() + data.motors[0].impulse.abs();
            let [x, y, z] = std::array::from_fn(|i| joint.impulses[i]);
            let pull = Vec3::new(x.abs() + along, y, z).length() / step;
            if pull > entry.joint.strength.max(0.0) {
                self.joints.broken.push(*entity);
            }
        }
    }
}

/// Joins what has to be joined, once all bodies are there.
pub(crate) fn join(mut physics: ResMut<Physics>, mut asked: AskedJoints<'_, '_>) {
    let physics = &mut *physics;
    physics.joints.broken.clear();
    physics.joints.new.extend(asked.gone.read());
    physics.joints.new.extend(asked.new.iter());
    physics.joints.new.extend(asked.moved.iter());
    if physics.joints.new.is_empty() {
        return;
    }
    let mut new = std::mem::take(&mut physics.joints.new);
    new.retain(|entity| physics.set_joint(*entity, &asked));
    physics.joints.new = new;
}

/// Takes joints away that were pulled too hard.
pub(crate) fn tear(mut physics: ResMut<Physics>, mut commands: Commands) {
    if physics.joints.all.is_empty() || physics.awake() == 0 {
        return;
    }
    let physics = &mut *physics;
    physics.find_broken();
    for i in 0..physics.joints.broken.len() {
        let entity = physics.joints.broken[i];
        physics.remove_joint(entity);
        if let Ok(mut entity) = commands.get_entity(entity) {
            entity.remove::<Joint>();
        }
    }
}
