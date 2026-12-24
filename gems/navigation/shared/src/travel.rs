//! Finding ways, for scripts.

use astra_engine::prelude::*;

use crate::{Going, Trip, Way};

/// Finding ways, for [`Me`]. It works on objects with a character.
pub trait Travels {
    /// Walks to a place, round everything that is in the way, at a speed in m/s. It goes on by
    /// itself, so once is enough.
    fn go_to(&mut self, place: Vec3, speed: f32);
    /// Walks after another object, wherever that goes, until it is 1 m away. When the other one
    /// goes on, so does this one.
    fn go_after(&mut self, other: Entity, speed: f32);
    /// Stops, and forgets where it wanted to go.
    fn stop_going(&mut self);
    /// Whether it is where it was sent. For somebody who hunts: whether it is near enough.
    fn has_arrived(&self) -> bool;
    /// How it goes on. Nothing if it was not sent anywhere.
    fn going(&self) -> Option<Going>;
}

pub(crate) fn send(me: &mut Me<'_>, trip: Trip) {
    match me.get_mut::<Trip>() {
        // Many scripts say it again in every tick.
        Some(mut now) => _ = now.set_if_neq(trip),
        None => me.insert(trip),
    }
}

/// What of [`Travels`] there is for [`One`] of a crowd.
pub trait TravelsOne {
    /// Walks to a place, as [`Travels::go_to`] does.
    fn go_to(&mut self, place: Vec3, speed: f32);
    /// Walks after another object, as [`Travels::go_after`] does.
    fn go_after(&mut self, other: Entity, speed: f32);
    /// Stops, and forgets where it wanted to go.
    fn stop_going(&mut self);
    /// Whether it is where it was sent.
    fn has_arrived(&self) -> bool;
    /// How it goes on. Nothing if it was not sent anywhere.
    fn going(&self) -> Option<Going>;
}

pub(crate) fn send_one(me: &mut One<'_>, trip: Trip) {
    // Many scripts say it again in every tick.
    if me.get::<Trip>() != Some(&trip) {
        me.put(trip);
    }
}

fn going(trip: Option<&Trip>, way: Option<&Way>) -> Option<Going> {
    let trip = trip?;
    // A new trip has not begun yet.
    let way = way.filter(|way| way.is_for(trip));
    Some(way.map_or(Going::Looking, Way::going))
}

impl TravelsOne for One<'_> {
    fn go_to(&mut self, place: Vec3, speed: f32) {
        send_one(self, Trip::to(Position::default() + place, speed));
    }

    fn go_after(&mut self, other: Entity, speed: f32) {
        send_one(self, Trip::after(other, speed));
    }

    fn stop_going(&mut self) {
        if self.get::<Trip>().is_some() {
            self.later(|me| Travels::stop_going(me));
        }
    }

    fn has_arrived(&self) -> bool {
        TravelsOne::going(self) == Some(Going::There)
    }

    fn going(&self) -> Option<Going> {
        going(self.get(), self.get())
    }
}

impl Travels for Me<'_> {
    fn go_to(&mut self, place: Vec3, speed: f32) {
        send(self, Trip::to(Position::default() + place, speed));
    }

    fn go_after(&mut self, other: Entity, speed: f32) {
        send(self, Trip::after(other, speed));
    }

    fn stop_going(&mut self) {
        let entity = self.entity();
        if let Ok(mut entity) = self.world().get_entity_mut(entity) {
            entity.remove::<Trip>();
        }
    }

    fn has_arrived(&self) -> bool {
        self.going() == Some(Going::There)
    }

    fn going(&self) -> Option<Going> {
        going(self.get(), self.get())
    }
}
