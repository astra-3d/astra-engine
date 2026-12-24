use super::explorer::{Caught, Explorer};
use ae_gem_physics_client::Physical;
use astra_engine_client::prelude::*;

choices! {
    /// What a guard does as long as it sees nobody.
    pub enum Duty {
        StandStill,
        WalkAbout,
        WalkRounds,
    }
}

script! {
    /// Runs after the player if it sees them. It needs a character.
    pub struct Guard {
        /// What it does as long as it sees nobody.
        duty: Duty = Duty::WalkAbout,
        /// Where it goes on its rounds, one after the other.
        rounds: Vec<Vec3> = vec![],
        /// How far it sees.
        #[range(0.0..=100.0)]
        #[unit("m")]
        sight: f32 = 6.0,
        /// How fast it runs.
        #[range(0.0..=50.0)]
        #[unit("m/s")]
        speed: f32 = 3.6,
        prey: Option<Entity>,
        home: Vec3,
        way: Vec3,
        next: usize,
        color: Hue,
    }
}

impl Guard {
    fn look(&mut self, me: &mut Me) {
        let before = self.prey;
        let near = me.nearest::<Explorer>(self.sight);
        // Not through walls.
        self.prey = near.filter(|prey| {
            let way = me.other(*prey).position() - me.position();
            me.ray(way, self.sight)
                .is_none_or(|hit| hit.entity == *prey)
        });
        if self.prey.is_some() != before.is_some() {
            self.warn(me);
            let angry = Hue::hex(0xFF3B2F);
            let color = if self.prey.is_some() {
                angry
            } else {
                self.color
            };
            me.set("shape", "color", color);
        }
    }

    /// Shows the sign over its head, if it has one, as long as it sees somebody.
    fn warn(&self, me: &mut Me) {
        if let Some(sign) = me.child("Sign") {
            let mut sign = me.other(sign);
            if self.prey.is_some() {
                sign.show();
            } else {
                sign.hide();
            }
        }
    }

    /// Walks to the next place of its rounds.
    fn walk_rounds(&mut self, me: &mut Me) {
        let Some(goal) = self.rounds.get(self.next) else {
            return;
        };
        let way = (*goal - me.position()).with_y(0.0);
        if way.length() < 0.4 {
            self.next = (self.next + 1) % self.rounds.len();
        }
        self.way = way.normalize_or_zero() * 1.5;
    }

    fn wander(&mut self, me: &mut Me) {
        if self.duty == Duty::WalkAbout {
            // Not too far from where it began.
            let goal = self.home + me.random_way().with_y(0.0) * 3.0;
            self.way = (goal - me.position()).with_y(0.0).normalize_or_zero();
        }
    }
}

impl Script for Guard {
    fn start(&mut self, me: &mut Me) {
        self.home = me.position();
        self.color = me.setting("shape", "color").unwrap_or_default();
        self.warn(me);
        me.every(0.2, Self::look);
        me.every(1.6, Self::wander);
    }

    fn fixed_update(&mut self, me: &mut Me) {
        let Some(prey) = self.prey else {
            if self.duty == Duty::WalkRounds {
                self.walk_rounds(me);
            }
            return me.go(self.way);
        };
        let way = (me.other(prey).position() - me.position()).with_y(0.0);
        me.go(way.normalize_or_zero() * self.speed);
        if me.distance_to(prey) < 1.0 {
            me.send(prey, Caught);
        }
    }
}
