//! What characters do without a place to go to: patrol, wander, flee and keep a distance.

use astra_engine::prelude::*;

use crate::{Destination, Going, Nearby, Paths, Trip, Way};

/// How far somebody who flees looks for a place, in metres.
const FLIGHT: f32 = 10.0;
/// How long until they think about it again, in seconds.
const RETHINK: f32 = 0.7;
/// The same if the ground around is not known yet.
const UNKNOWN: f32 = 0.1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Patrol,
    Wander,
    Flee,
    Keep,
}

/// What somebody does all the time. The functions of [`Habits`] keep it.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Habit {
    kind: Kind,
    /// The next place of a patrol.
    next: u32,
    /// Seconds until it goes on.
    rest: f32,
    /// Where it goes now.
    goal: Option<Position>,
}

/// What is the same for a single script and for one of a crowd.
trait Walks {
    fn see(&self) -> &World;
    fn who(&self) -> Entity;
    fn at(&self) -> Position;
    fn passed(&self) -> f32;
    fn chance(&mut self) -> f32;
    fn send(&mut self, trip: Trip);
    fn halt(&mut self);
    fn keep(&mut self, habit: Habit);
}

impl Walks for Me<'_> {
    fn see(&self) -> &World {
        self.peek()
    }

    fn who(&self) -> Entity {
        self.entity()
    }

    fn at(&self) -> Position {
        self.place()
    }

    fn passed(&self) -> f32 {
        self.delta()
    }

    fn chance(&mut self) -> f32 {
        self.random()
    }

    fn send(&mut self, trip: Trip) {
        crate::travel::send(self, trip);
    }

    fn halt(&mut self) {
        crate::Travels::stop_going(self);
    }

    fn keep(&mut self, habit: Habit) {
        self.insert(habit);
    }
}

impl Walks for One<'_> {
    fn see(&self) -> &World {
        self.peek()
    }

    fn who(&self) -> Entity {
        self.entity()
    }

    fn at(&self) -> Position {
        self.place()
    }

    fn passed(&self) -> f32 {
        self.delta()
    }

    fn chance(&mut self) -> f32 {
        self.random()
    }

    fn send(&mut self, trip: Trip) {
        crate::travel::send_one(self, trip);
    }

    fn halt(&mut self) {
        crate::TravelsOne::stop_going(self);
    }

    fn keep(&mut self, habit: Habit) {
        self.put(habit);
    }
}

/// The habit of a kind, as it was, or a new one.
fn habit(me: &impl Walks, kind: Kind) -> (Habit, bool) {
    let known = me.see().get::<Habit>(me.who()).copied();
    match known.filter(|habit| habit.kind == kind) {
        Some(habit) => (habit, false),
        None => (
            Habit {
                kind,
                ..Habit::default()
            },
            true,
        ),
    }
}

/// How the way to a place goes. Nothing if it goes somewhere else.
fn way_to(me: &impl Walks, place: Position) -> Option<Going> {
    let trip = me.see().get::<Trip>(me.who())?;
    if trip.to != Destination::Place(place) {
        return None;
    }
    let way = me.see().get::<Way>(me.who()).filter(|w| w.is_for(trip));
    Some(way.map_or(Going::Looking, Way::going))
}

fn place_of(me: &impl Walks, other: Entity) -> Option<Position> {
    let world = me.see();
    let local = world.get::<Transform>(other)?.translation;
    Some(Position::new(*world.get::<Sector>(other)?, local))
}

fn nearby(me: &impl Walks, reach: f32) -> Option<Vec<Nearby>> {
    let world = me.see();
    world
        .get_resource::<Paths>()?
        .around(world, me.who(), reach)
}

fn patrol(me: &mut impl Walks, places: &[Vec3], speed: f32, rest: f32) {
    let at = me.at();
    let place = |i: u32| Some(Position::default() + *places.get(i as usize)?);
    let (mut habit, is_new) = habit(me, Kind::Patrol);
    if is_new || place(habit.next).is_none() {
        // It begins where it is, and not at the other end of the town.
        let far = |i: &u32| place(*i).map_or(f32::MAX, |p| (p - at).length_squared());
        let all = 0..places.len() as u32;
        habit.next = all.min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0);
        habit.rest = rest;
    }
    let Some(mut goal) = place(habit.next) else {
        return;
    };
    let is_over = match way_to(me, goal) {
        Some(Going::There) => {
            habit.rest -= me.passed();
            habit.rest <= 0.0
        }
        // It does not wait for a place that cannot be reached.
        Some(Going::NoWay) => true,
        _ => false,
    };
    if is_over {
        habit.next = (habit.next + 1) % places.len() as u32;
        habit.rest = rest;
        goal = place(habit.next).unwrap_or(goal);
    }
    me.send(Trip::to(goal, speed));
    me.keep(habit);
}

fn wander(me: &mut impl Walks, middle: Vec3, radius: f32, speed: f32) {
    let middle = Position::default() + middle;
    let (mut habit, _) = habit(me, Kind::Wander);
    let going = habit.goal.and_then(|goal| way_to(me, goal));
    match going {
        Some(Going::Looking | Going::Walking) => return,
        _ => habit.rest -= me.passed(),
    }
    if habit.rest <= 0.0 {
        let radius = radius.max(1.0);
        let is_in = |place: Position| (place - middle).with_y(0.0).length() <= radius;
        let goal = if is_in(me.at()) {
            // Until the ground is known, it waits.
            let Some(all) = nearby(me, radius.min(15.0)) else {
                habit.rest = UNKNOWN;
                me.keep(habit);
                return;
            };
            let far = radius.min(3.0);
            let all: Vec<Nearby> = (all.into_iter())
                .filter(|n| n.walk > far && is_in(n.place))
                .collect();
            let i = (me.chance() * all.len() as f32) as usize;
            all.get(i).map(|n| n.place)
        } else {
            Some(middle)
        };
        habit.rest = 0.5 + me.chance() * 3.0;
        habit.goal = goal;
        if let Some(goal) = goal {
            me.send(Trip::to(goal, speed));
        }
    }
    me.keep(habit);
}

/// Whether it may think about where to go again, and what it knows about that.
fn rethinks(me: &mut impl Walks, kind: Kind) -> Option<Habit> {
    let (mut habit, _) = habit(me, kind);
    habit.rest -= me.passed();
    let going = habit.goal.and_then(|goal| way_to(me, goal));
    let is_going = !matches!(going, None | Some(Going::There | Going::NoWay));
    let is_waiting = habit.goal.is_none();
    if habit.rest > 0.0 && (is_going || is_waiting) {
        me.keep(habit);
        return None;
    }
    habit.rest = RETHINK * (0.7 + 0.6 * me.chance());
    Some(habit)
}

/// Goes to the place with the most points.
fn go_best(me: &mut impl Walks, mut habit: Habit, speed: f32, points: impl Fn(&Nearby) -> f32) {
    let Some(all) = nearby(me, FLIGHT) else {
        // The ground is measured first.
        habit.rest = UNKNOWN;
        me.keep(habit);
        return;
    };
    let best = all
        .iter()
        .map(|n| (points(n), n.place))
        .max_by(|a, b| a.0.total_cmp(&b.0));
    habit.goal = best.map(|(_, place)| place);
    if let Some(goal) = habit.goal {
        me.send(Trip::to(goal, speed));
    }
    me.keep(habit);
}

/// How bad it is to go past somebody on the way to a place.
fn passes(from: Position, to: Position, other: Position) -> f32 {
    let (way, other) = ((to - from).with_y(0.0), (other - from).with_y(0.0));
    let along = (other.dot(way) / way.length_squared().max(1e-4)).clamp(0.0, 1.0);
    let near = (other - way * along).length();
    // Where it is now, it is as near as it is.
    (other.length().min(3.0) - near).max(0.0) * 4.0
}

fn flee(me: &mut impl Walks, from: Entity, far: f32, speed: f32) -> bool {
    let (Some(other), at) = (place_of(me, from), me.at()) else {
        return true;
    };
    if (other - at).length() >= far {
        if me
            .see()
            .get::<Habit>(me.who())
            .is_some_and(|h| h.kind == Kind::Flee && h.goal.is_some())
        {
            me.halt();
            me.keep(Habit {
                kind: Kind::Flee,
                ..Habit::default()
            });
        }
        return true;
    }
    if let Some(habit) = rethinks(me, Kind::Flee) {
        go_best(me, habit, speed, |n| {
            (n.place - other).length() - passes(at, n.place, other) - n.walk * 0.05
        });
    }
    false
}

fn keep_distance(me: &mut impl Walks, other: Entity, near: f32, far: f32, speed: f32) -> bool {
    let (Some(place), at) = (place_of(me, other), me.at()) else {
        return true;
    };
    let now = (place - at).length();
    if now > far {
        // Until it is well inside, or it would stop and go all the time.
        me.send(Trip {
            near: near.midpoint(far),
            ..Trip::after(other, speed)
        });
        return false;
    }
    if now >= near {
        let trip = me.see().get::<Trip>(me.who()).copied();
        let is_after = trip.is_some_and(|trip| trip.to == Destination::Entity(other));
        let (habit, _) = habit(me, Kind::Keep);
        let is_going = habit.goal.and_then(|goal| way_to(me, goal));
        if !is_after && matches!(is_going, Some(Going::Looking | Going::Walking)) {
            // It goes on to the place that it has chosen.
            return true;
        }
        if trip.is_some() && !is_after {
            me.halt();
        }
        return true;
    }
    if let Some(habit) = rethinks(me, Kind::Keep) {
        let good = near + (far - near) * 0.4;
        go_best(me, habit, speed, |n| {
            let new = (n.place - place).length();
            // Too near is much worse than too far.
            let wrong = (good - new).max(0.0) * 3.0 + (new - far).max(0.0);
            -wrong - passes(at, n.place, place) - n.walk * 0.3
        });
    }
    false
}

/// What characters do on and on, for [`Me`]. Say it in every
/// [`fixed_update`](Script::fixed_update), as long as it should go on.
///
/// ```
/// use ae_gem_navigation::Habits;
/// use astra_engine::prelude::*;
///
/// script! {
///     /// Runs from the player, and strolls about when nobody is there.
///     pub struct Deer {
///         home: Vec3,
///     }
/// }
///
/// impl Script for Deer {
///     fn start(&mut self, me: &mut Me) {
///         self.home = me.position();
///     }
///
///     fn fixed_update(&mut self, me: &mut Me) {
///         let is_safe = me.find("Player").is_none_or(|player| me.flee(player, 15.0, 6.0));
///         if is_safe {
///             me.wander(self.home, 20.0, 1.2);
///         }
///     }
/// }
/// ```
pub trait Habits {
    /// Walks from one place to the next and begins again, with some seconds at each. It begins at
    /// the nearest one. After something else, it goes on where it was.
    fn patrol(&mut self, places: &[Vec3], speed: f32, rest: f32);
    /// Strolls about in a circle around a place, with short rests.
    fn wander(&mut self, middle: Vec3, radius: f32, speed: f32);
    /// Runs away from somebody until it is this far away. True if it is. It does not run into
    /// corners from which it cannot get out, as far as it can see them.
    fn flee(&mut self, from: Entity, far: f32, speed: f32) -> bool;
    /// Stays between two distances from somebody, such as to shoot. True if it is there.
    fn keep_distance(&mut self, other: Entity, near: f32, far: f32, speed: f32) -> bool;
    /// All places up to some metres away that it can walk to. See [`Paths::around`].
    fn nearby(&self, reach: f32) -> Option<Vec<Nearby>>;
}

/// The same as [`Habits`], for [`One`] of a crowd.
pub trait HabitsOne {
    /// Walks from one place to the next, as [`Habits::patrol`] does.
    fn patrol(&mut self, places: &[Vec3], speed: f32, rest: f32);
    /// Strolls about, as [`Habits::wander`] does.
    fn wander(&mut self, middle: Vec3, radius: f32, speed: f32);
    /// Runs away from somebody, as [`Habits::flee`] does.
    fn flee(&mut self, from: Entity, far: f32, speed: f32) -> bool;
    /// Stays between two distances, as [`Habits::keep_distance`] does.
    fn keep_distance(&mut self, other: Entity, near: f32, far: f32, speed: f32) -> bool;
    /// All places that it can walk to, as [`Habits::nearby`] gives them.
    fn nearby(&self, reach: f32) -> Option<Vec<Nearby>>;
}

macro_rules! habits {
    ($name:ident, $who:ident) => {
        impl $name for $who<'_> {
            fn patrol(&mut self, places: &[Vec3], speed: f32, rest: f32) {
                patrol(self, places, speed, rest);
            }

            fn wander(&mut self, middle: Vec3, radius: f32, speed: f32) {
                wander(self, middle, radius, speed);
            }

            fn flee(&mut self, from: Entity, far: f32, speed: f32) -> bool {
                flee(self, from, far, speed)
            }

            fn keep_distance(&mut self, other: Entity, near: f32, far: f32, speed: f32) -> bool {
                keep_distance(self, other, near, far, speed)
            }

            fn nearby(&self, reach: f32) -> Option<Vec<Nearby>> {
                nearby(self, reach)
            }
        }
    };
}

habits!(Habits, Me);
habits!(HabitsOne, One);
