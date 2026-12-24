//! What scripts can do with bodies.

use crate::{Footing, Hit, Joint, Link, Look, Physics, Pushes, Velocity, Walk};
use astra_engine::prelude::*;
use astra_engine::script::One;

use super::joints::Fastened;

/// Physics for [`Me`]. What needs a body does nothing on an object without one.
pub trait Physical {
    /// How fast it moves, in m/s along the axes of the world.
    fn velocity(&self) -> Vec3;
    /// Gives it another speed at once.
    fn set_velocity(&mut self, velocity: Vec3);
    /// How fast it turns, in degrees in a second around the axes of the world.
    fn spin(&self) -> Vec3;
    /// Lets it turn at another speed at once.
    fn set_spin(&mut self, degrees: Vec3);
    /// Pushes it for a tick, in newtons. Do it in every
    /// [`fixed_update`](Script::fixed_update) for something that goes on, like an engine.
    fn push(&mut self, force: Vec3);
    /// Pushes it once, like a hit: a body of 1 kg is 1 m/s faster after 1.
    fn kick(&mut self, impulse: Vec3);
    /// Lets a [`Character`](crate::Character) walk, in m/s along the axes of the world. It goes
    /// on until it is told something else, so tell it to stop too.
    fn go(&mut self, velocity: Vec3);
    /// Lets a [`Character`](crate::Character) jump this high, in metres, as soon as it stands on
    /// something.
    fn jump(&mut self, height: f32);
    /// Lets a [`Character`](crate::Character) climb for one tick, in m/s, or down if it is less
    /// than 0. Say it in every tick, as long as it holds on to the ladder.
    fn climb(&mut self, speed: f32);
    /// Lets a [`Character`](crate::Character) make itself small for one tick. Say it in every
    /// tick, as long as it crouches. It stands up once there is room above it.
    fn crouch(&mut self);
    /// Throws a [`Character`](crate::Character) with a speed in m/s along the axes of the world,
    /// such as by a hit or a trampoline.
    fn fling(&mut self, velocity: Vec3);
    /// Whether it stands on something that is not too steep.
    fn is_on_ground(&self) -> bool;
    /// Whether a [`Joint`] still holds it. One that breaks is gone.
    fn is_held(&self) -> bool;
    /// Lets go of what its [`Joint`] holds.
    fn let_go(&mut self);
    /// Lets the motor of its hinge or slider run at another speed, in degrees in a second or in
    /// m/s. It needs a strength, which is set in the editor.
    fn run_motor(&mut self, speed: f32);
    /// Everything solid that it touches.
    fn touching(&self) -> Vec<Entity>;
    /// The first thing on a way from its place, without itself, up to a distance.
    fn ray(&self, way: Vec3, reach: f32) -> Option<Hit>;
    /// The first thing under the pointer of the mouse, without itself, up to a distance from the
    /// camera. For shooting and for clicking on things.
    fn pointed(&mut self, reach: f32) -> Option<Hit>;
    /// Everything solid that is at least partly in a ball around its place, without itself.
    fn around(&self, radius: f32) -> Vec<Entity>;
}

impl Physical for Me<'_> {
    fn velocity(&self) -> Vec3 {
        self.get::<Velocity>().map_or(Vec3::ZERO, |v| v.linear)
    }

    fn set_velocity(&mut self, velocity: Vec3) {
        if let Some(mut now) = self.get_mut::<Velocity>() {
            now.linear = velocity;
        }
    }

    fn spin(&self) -> Vec3 {
        let spin = self.get::<Velocity>().map_or(Vec3::ZERO, |v| v.angular);
        spin.map(f32::to_degrees)
    }

    fn set_spin(&mut self, degrees: Vec3) {
        if let Some(mut now) = self.get_mut::<Velocity>() {
            now.angular = degrees.map(f32::to_radians);
        }
    }

    fn push(&mut self, force: Vec3) {
        if let Some(mut pushes) = self.get_mut::<Pushes>() {
            pushes.push(force);
        }
    }

    fn kick(&mut self, impulse: Vec3) {
        if let Some(mut pushes) = self.get_mut::<Pushes>() {
            pushes.kick(impulse);
        }
    }

    fn go(&mut self, velocity: Vec3) {
        if let Some(mut walk) = self.get_mut::<Walk>() {
            walk.velocity = velocity;
        }
    }

    fn jump(&mut self, height: f32) {
        if let Some(mut walk) = self.get_mut::<Walk>() {
            walk.jump(height);
        }
    }

    fn climb(&mut self, speed: f32) {
        if let Some(mut walk) = self.get_mut::<Walk>() {
            walk.climb(speed);
        }
    }

    fn crouch(&mut self) {
        if let Some(mut walk) = self.get_mut::<Walk>() {
            walk.crouch();
        }
    }

    fn fling(&mut self, velocity: Vec3) {
        if let Some(mut walk) = self.get_mut::<Walk>() {
            walk.fling(velocity);
        }
    }

    fn is_on_ground(&self) -> bool {
        if let Some(footing) = self.get::<Footing>() {
            return footing.ground().is_some();
        }
        let physics = self.resource::<Physics>();
        // Up to 45 degrees.
        physics.is_some_and(|p| p.touching(self.entity()).any(|(_, up)| up.y > 0.7))
    }

    fn is_held(&self) -> bool {
        let is_waiting = |f: &Fastened| f.is_waiting;
        self.get::<Joint>().is_some() || self.get::<Fastened>().is_some_and(is_waiting)
    }

    fn let_go(&mut self) {
        let entity = self.entity();
        self.world().entity_mut(entity).remove::<Joint>();
    }

    fn run_motor(&mut self, speed: f32) {
        let Some(joint) = self.get::<Joint>().copied() else {
            return;
        };
        let mut new = joint;
        if let Link::Hinge { motor, .. } | Link::Slider { motor, .. } = &mut new.link
            && let Some(motor) = motor
        {
            motor.speed = speed;
        }
        if new != joint
            && let Some(mut now) = self.get_mut::<Joint>()
        {
            *now = new;
        }
    }

    fn touching(&self) -> Vec<Entity> {
        let physics = self.resource::<Physics>();
        let all = physics.map(|p| p.touching(self.entity()).map(|(e, _)| e).collect());
        all.unwrap_or_default()
    }

    fn ray(&self, way: Vec3, reach: f32) -> Option<Hit> {
        let look = Look::except(self.entity());
        self.resource::<Physics>()?
            .ray(self.place(), way, reach, &look)
    }

    fn pointed(&mut self, reach: f32) -> Option<Hit> {
        let (from, way) = self.pointer_ray()?;
        let look = Look::except(self.entity());
        self.resource::<Physics>()?.ray(from, way, reach, &look)
    }

    fn around(&self, radius: f32) -> Vec<Entity> {
        let look = Look::except(self.entity());
        let physics = self.resource::<Physics>();
        physics.map_or(vec![], |p| p.around(self.place(), radius, &look))
    }
}

/// What of [`Physical`] there is for [`One`] of a crowd. All of them can ask at the same time.
pub trait PhysicalOne {
    /// How fast it moves, in m/s along the axes of the world.
    fn velocity(&self) -> Vec3;
    /// Gives it another speed.
    fn set_velocity(&mut self, velocity: Vec3);
    /// Lets a [`Character`](crate::Character) walk, in m/s along the axes of the world.
    fn go(&mut self, velocity: Vec3);
    /// Lets a [`Character`](crate::Character) jump this high, in metres.
    fn jump(&mut self, height: f32);
    /// Lets a [`Character`](crate::Character) climb for one tick, as [`Physical::climb`] does.
    fn climb(&mut self, speed: f32);
    /// Lets a [`Character`](crate::Character) crouch for one tick, as [`Physical::crouch`] does.
    fn crouch(&mut self);
    /// Throws a [`Character`](crate::Character), as [`Physical::fling`] does.
    fn fling(&mut self, velocity: Vec3);
    /// The first thing on a way from its place, without itself, up to a distance.
    fn ray(&self, way: Vec3, reach: f32) -> Option<Hit>;
    /// Whether it stands on something that is not too steep. For characters.
    fn is_on_ground(&self) -> bool;
    /// Everything solid that is at least partly in a ball around its place, without itself.
    fn around(&self, radius: f32) -> Vec<Entity>;
}

impl PhysicalOne for One<'_> {
    fn velocity(&self) -> Vec3 {
        self.get::<Velocity>().map_or(Vec3::ZERO, |v| v.linear)
    }

    fn set_velocity(&mut self, velocity: Vec3) {
        if let Some(now) = self.get::<Velocity>().copied() {
            self.put(Velocity {
                linear: velocity,
                ..now
            });
        }
    }

    fn go(&mut self, velocity: Vec3) {
        if let Some(mut walk) = self.get::<Walk>().copied() {
            walk.velocity = velocity;
            self.put(walk);
        }
    }

    fn jump(&mut self, height: f32) {
        // It can also say where to go in the same tick.
        self.later(move |me| me.jump(height));
    }

    fn climb(&mut self, speed: f32) {
        // It can also say where to go in the same tick.
        self.later(move |me| me.climb(speed));
    }

    fn crouch(&mut self) {
        // It can also say where to go in the same tick.
        self.later(|me| me.crouch());
    }

    fn fling(&mut self, velocity: Vec3) {
        // It can also say where to go in the same tick.
        self.later(move |me| me.fling(velocity));
    }

    fn ray(&self, way: Vec3, reach: f32) -> Option<Hit> {
        let look = Look::except(self.entity());
        self.resource::<Physics>()?
            .ray(self.place(), way, reach, &look)
    }

    fn is_on_ground(&self) -> bool {
        self.get::<Footing>().is_some_and(|f| f.ground().is_some())
    }

    fn around(&self, radius: f32) -> Vec<Entity> {
        let look = Look::except(self.entity());
        let physics = self.resource::<Physics>();
        physics.map_or(vec![], |p| p.around(self.place(), radius, &look))
    }
}
