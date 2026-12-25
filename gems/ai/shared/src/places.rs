//! Questions for good places: where to stand, hide, wait or appear, by what somebody wishes.

use ae_gem_navigation::{Habits, HabitsOne, Nearby};
use ae_gem_physics::Physics;
use astra_engine::prelude::*;

use crate::danger::Dangers;
use crate::squad::ROOM;
use crate::tactics::{heights, is_clear, taken};

/// How many places it tests with rays.
const TESTS: usize = 64;

/// What a good place is like. First come wishes that a place must meet, then those that make one
/// better than another.
///
/// ```
/// use ae_gem_ai::{Asks, Places};
/// use ae_gem_navigation::Travels;
/// use astra_engine::prelude::*;
///
/// script! {
///     /// Waits where the player does not see it, but not far away.
///     struct Ghost {}
/// }
///
/// impl Script for Ghost {
///     fn start(&mut self, me: &mut Me) {
///         me.every(2.0, |_: &mut Self, me| {
///             let Some(player) = me.find("Player") else { return };
///             let at = me.other(player).place();
///             let wanted = Places::up_to(20.0).hidden_from(at).between(at, 5.0, 25.0).near(at, 1.0);
///             if let Some(place) = me.best_place(&wanted) {
///                 me.go_to(place.local, 3.0);
///             }
///         });
///     }
/// }
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Places {
    reach: f32,
    ranges: Vec<(Position, [f32; 2])>,
    /// Places that have to be seen, or must not be seen.
    sights: Vec<(Position, bool)>,
    /// What is good to be near to, and how much each metre away from it costs.
    pulls: Vec<(Position, f32)>,
    room: f32,
    chance: f32,
}

impl Places {
    /// All places up to some metres away, on the way that one has to walk. At most 40.
    pub fn up_to(reach: f32) -> Self {
        Self {
            reach,
            ranges: vec![],
            sights: vec![],
            pulls: vec![],
            room: ROOM,
            chance: 0.0,
        }
    }

    /// Only places between two distances from there, in metres.
    #[must_use]
    pub fn between(mut self, from: Position, near: f32, far: f32) -> Self {
        self.ranges.push((from, [near, far]));
        self
    }

    /// Only places from which one can see something there.
    #[must_use]
    pub fn sees(mut self, what: Position) -> Self {
        self.sights.push((what, true));
        self
    }

    /// Only places that nobody sees whose eyes are there.
    #[must_use]
    pub fn hidden_from(mut self, eyes: Position) -> Self {
        self.sights.push((eyes, false));
        self
    }

    /// Only places with this much room to all others of its squad and where they go, in metres.
    #[must_use]
    pub fn with_room(mut self, room: f32) -> Self {
        self.room = room;
        self
    }

    /// The nearer to there, the better. A `weight` of 1 counts as much as the way that it has to
    /// walk itself.
    #[must_use]
    pub fn near(mut self, to: Position, weight: f32) -> Self {
        self.pulls.push((to, weight));
        self
    }

    /// The further away from there, the better.
    #[must_use]
    pub fn far_from(self, from: Position, weight: f32) -> Self {
        self.near(from, -weight)
    }

    /// Takes one that is not always the best: up to this many metres worse.
    #[must_use]
    pub fn by_chance(mut self, metres: f32) -> Self {
        self.chance = metres;
        self
    }

    /// The best of some places. `points` gives those that a caller adds: fewer are better, and
    /// nothing means that it is not wanted.
    pub(crate) fn choose(
        &self,
        world: &World,
        who: Entity,
        all: &[Nearby],
        mut chance: impl FnMut() -> f32,
        points: impl Fn(&Nearby) -> Option<f32>,
    ) -> Option<Position> {
        let others = taken(world, who);
        let dangers = world.get_resource::<Dangers>();
        let mut good = Vec::with_capacity(all.len() / 2);
        for nearby in all {
            let place = nearby.place;
            let far = |other: Position| (other - place).length();
            let is_there =
                |(from, [low, high]): &(Position, [f32; 2])| (*low..=*high).contains(&far(*from));
            let has_room = others.iter().all(|other| far(*other) >= self.room);
            if !has_room || !self.ranges.iter().all(is_there) {
                continue;
            }
            let Some(more) = points(nearby).filter(|p| p.is_finite()) else {
                continue;
            };
            let pulls = self.pulls.iter().map(|(to, weight)| far(*to) * weight);
            let luck = if self.chance > 0.0 {
                chance() * self.chance
            } else {
                0.0
            };
            good.push((nearby.walk + more + luck + pulls.sum::<f32>(), place));
        }
        // It is the same each time: those that are as good stay in the order of the ground.
        good.sort_by(|a, b| a.0.total_cmp(&b.0));
        let is_good = |place: Position| {
            !dangers.is_some_and(|dangers| dangers.reaches(place, None))
                && self.is_in_sight(world, who, place)
        };
        if self.sights.is_empty() {
            return good.iter().map(|g| g.1).find(|place| is_good(*place));
        }
        // Neighbours are mostly as good or as bad as each other.
        let step = good.len().div_ceil(TESTS).max(1);
        let test = |i: &usize| is_good(good[*i].1);
        let first = (0..good.len()).step_by(step).find(test)?;
        let best = (first.saturating_sub(step - 1)..first).find(test);
        Some(good[best.unwrap_or(first)].1)
    }

    fn is_in_sight(&self, world: &World, who: Entity, place: Position) -> bool {
        let Some(physics) = world.get_resource::<Physics>() else {
            return true;
        };
        let (middle, eyes) = heights(world, who);
        self.sights.iter().all(|(there, is_seen)| {
            let head = is_clear(physics, place + Vec3::Y * eyes, *there);
            if *is_seen {
                head
            } else {
                !head && !is_clear(physics, place + Vec3::Y * middle, *there)
            }
        })
    }
}

/// Asking for good places, for [`Me`] and for [`One`] of a crowd.
pub trait Asks {
    /// The best place that it can walk to, on the ground. Nothing if there is none, and also as
    /// long as the ground is not known yet, which takes a few ticks at a new place. It is much
    /// work, so ask about once in a second and not in every tick.
    fn best_place(&mut self, wanted: &Places) -> Option<Position> {
        self.best_place_by(wanted, |_| Some(0.0))
    }

    /// The same with points of your own for each place, in metres: fewer are better, and nothing
    /// means that a place is not wanted.
    fn best_place_by(
        &mut self,
        wanted: &Places,
        points: impl Fn(&Nearby) -> Option<f32>,
    ) -> Option<Position>;
}

macro_rules! asks {
    ($who:ident, $habits:ident) => {
        impl Asks for $who<'_> {
            fn best_place_by(
                &mut self,
                wanted: &Places,
                points: impl Fn(&Nearby) -> Option<f32>,
            ) -> Option<Position> {
                let all = $habits::nearby(self, wanted.reach)?;
                let luck = if wanted.chance > 0.0 { all.len() } else { 0 };
                let luck: Vec<f32> = (0..luck).map(|_| self.random()).collect();
                let mut luck = luck.into_iter();
                let next = || luck.next().unwrap_or(0.0);
                wanted.choose(self.peek(), self.entity(), &all, next, points)
            }
        }
    };
}

asks!(Me, Habits);
asks!(One, HabitsOne);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AiGem;
    use ae_gem_navigation::NavigationGem;
    use ae_gem_physics::{Character, Collider, PhysicsGem, Shape};

    fn at(x: f32, z: f32) -> Position {
        Position::default() + Vec3::new(x, 0.0, z)
    }

    fn block(app: &mut App, size: Vec3, place: Vec3) {
        let form = Collider::new(Shape::Box(size));
        app.world_mut().spawn((form, Transform::at(place)));
    }

    fn ask(app: &mut App, who: Entity, wanted: &Places) -> Option<Vec3> {
        // The ground is measured in the first ticks.
        for _ in 0..30 {
            let found = Me::of(app.world_mut(), who).best_place(wanted);
            if let Some(found) = found {
                return Some(found - Position::default());
            }
            app.run_ticks(1).unwrap();
        }
        None
    }

    #[test]
    fn the_best_place_is_what_was_wished_for() {
        let mut app = App::new();
        app.add_gem(PhysicsGem)
            .add_gem(NavigationGem)
            .add_gem(AiGem);
        app.run_ticks(0).unwrap();
        block(&mut app, Vec3::new(80.0, 1.0, 80.0), Vec3::Y * -0.5);
        block(
            &mut app,
            Vec3::new(6.0, 3.0, 0.5),
            Vec3::new(0.0, 1.5, -5.0),
        );
        let body = (Character::default(), Transform::at(Vec3::Y * 0.95));
        let who = app.world_mut().spawn(body).id();
        let eyes = at(0.0, -12.0) + Vec3::Y * 1.6;

        // It stands in front of the wall, which already hides it.
        let hidden = ask(&mut app, who, &Places::up_to(15.0).hidden_from(eyes)).unwrap();
        assert!(hidden.length() < 0.6, "{hidden}");
        // Behind the wall, seen from the other side.
        let other = at(0.0, 12.0) + Vec3::Y * 1.6;
        let hidden = ask(&mut app, who, &Places::up_to(15.0).hidden_from(other)).unwrap();
        assert!(hidden.z < -5.2 && hidden.x.abs() < 3.5, "{hidden}");

        let seen = Places::up_to(15.0)
            .sees(eyes)
            .between(at(0.0, -12.0), 6.0, 11.0);
        let seen = ask(&mut app, who, &seen).unwrap();
        assert!(seen.x.abs() > 2.5, "{seen}");

        let far = Places::up_to(12.0).far_from(at(9.0, 0.0), 3.0);
        let far = ask(&mut app, who, &far).unwrap();
        assert!(far.x < -9.0, "{far}");
        let near = Places::up_to(12.0).near(at(6.0, 6.0), 3.0);
        let near = ask(&mut app, who, &near).unwrap();
        assert!((near - Vec3::new(6.0, 0.0, 6.0)).length() < 0.7, "{near}");
        assert_eq!(
            ask(&mut app, who, &Places::up_to(9.0).between(eyes, 50.0, 60.0)),
            None
        );

        // Points of its own, and some luck that is the same each time.
        let mut me = Me::of(app.world_mut(), who);
        let east = |n: &Nearby| ((n.place - at(0.0, 0.0)).x > 3.0).then_some(0.0);
        let place = me.best_place_by(&Places::up_to(9.0), east).unwrap();
        assert!((place - at(3.2, 0.0)).length() < 0.7, "{place:?}");
        let any = Places::up_to(9.0).by_chance(30.0);
        me.set_seed(5);
        let first: Vec<_> = (0..4).map(|_| me.best_place(&any).unwrap()).collect();
        me.set_seed(5);
        let second: Vec<_> = (0..4).map(|_| me.best_place(&any).unwrap()).collect();
        assert_eq!(first, second);
        assert!(first[1..].iter().any(|place| *place != first[0]));
    }
}
