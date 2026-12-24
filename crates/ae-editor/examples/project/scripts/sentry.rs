use ae_gem_ai::plan::*;
use ae_gem_ai::{Aware, Does, Formation, Known, Tactics, rise};
use ae_gem_animation_client::{Act, Animated};
use ae_gem_navigation::{Habits, Travels};
use ae_gem_physics::Footing;
use astra_engine_client::prelude::*;

use super::monster::Damage;

script! {
    /// Walks its rounds, or behind somebody. It fights in a squad: some shoot while the others
    /// hide, and they search for whoever is gone. It runs from grenades. It needs a character, senses, a side and a squad.
    pub struct Sentry {
        /// Where it goes on its rounds.
        rounds: Vec<Vec3> = vec![],
        /// Whom it follows instead.
        leader: Target = Target::NONE,
        /// How much it stands.
        #[range(1.0..=1000.0)]
        life: f32 = 60.0,
        /// What it shoots.
        bolt: Pattern = Pattern::NONE,
        /// How long it takes until the next shot.
        #[range(0.05..=10.0)]
        #[unit("s")]
        pause: f32 = 0.7,
        is_its_turn: bool,
        reload: f32,
        /// For how long it still shoots without cover, as there is none.
        is_open: f32,
        is_low: bool,
        shots: u32,
        /// For how long it stays down.
        ducks: f32,
        mind: Mind<Sentry>,
    }
}

/// Whoever is seen, or was a moment ago.
fn near_foe(me: &Me) -> Option<Known> {
    me.foe().filter(|foe| foe.is_seen || foe.age < 2.0)
}

impl Sentry {
    fn shoot(&mut self, me: &mut Me) -> Does {
        let Some(foe) = near_foe(me) else {
            return Does::Failed;
        };
        // Better over something low, where it can hide between two shots.
        let mut does = Does::Failed;
        if self.is_open <= 0.0 {
            // It ducks after some shots.
            let rises = self.ducks <= 0.0;
            does = me.fight_from_cover(foe.who, 5.0, 15.0, 3.6, rises);
            if does == Does::Failed {
                self.is_open = 4.0;
            }
        }
        if does == Does::Failed {
            does = me.take_shot(foe.who, 5.0, 15.0, 3.6);
        }
        if does == Does::Failed {
            return does;
        }
        if foe.is_seen && self.reload <= 0.0 {
            self.reload = self.pause;
            self.shots += 1;
            if self.shots.is_multiple_of(3) {
                self.ducks = 1.5;
            }
            let way = (foe.place - me.place()).normalize_or(Vec3::NEG_Z);
            let from = me.position() + way * 0.8 + Vec3::Y * 0.55;
            if let Some(bolt) = me.spawn_pattern(&self.bolt, from) {
                me.other(bolt).look_at(from + way);
            }
        }
        Does::Busy
    }

    fn hide(&mut self, me: &mut Me) -> Does {
        let foe = near_foe(me).map(|foe| foe.who);
        match foe.map(|foe| me.take_cover(foe, 4.2)) {
            Some(Does::Failed) | None => Does::Failed,
            _ => Does::Busy,
        }
    }

    fn search(&mut self, me: &mut Me) -> Does {
        let Some(foe) = me.foe() else {
            return Does::Failed;
        };
        let does = me.search(foe.place, 14.0, 2.6);
        if does == Does::Done {
            me.give_up(foe.who);
        }
        does
    }

    /// Has a look at a noise or a shadow.
    fn check(&mut self, me: &mut Me) -> Does {
        let Some(what) = me.suspicion() else {
            return Does::Done;
        };
        me.go_to(what.place - Position::default(), 1.8);
        if me.has_arrived() {
            me.give_up(what.who);
        }
        Does::Busy
    }

    fn walk(&mut self, me: &mut Me) -> Does {
        if let Some(leader) = me.target(self.leader) {
            me.follow(leader, Formation::Wedge, 1.4, 1.5);
        } else {
            me.patrol(&self.rounds, 1.5, 1.5);
        }
        Does::Busy
    }

    /// Shows that it crouches.
    fn crouch(&mut self, me: &mut Me) {
        let is_low = me.get::<Footing>().is_some_and(|f| f.low() > 0.0);
        if is_low != self.is_low
            && let Some(body) = me.child("Body")
        {
            self.is_low = is_low;
            let mut body = me.other(body);
            if is_low {
                body.animate(Act::new("Crouch_Idle").fade(0.2));
            } else {
                body.walk_again();
            }
        }
    }

    /// Looks at whom it fights, or where it goes.
    fn face(me: &mut Me) {
        let way = match near_foe(me) {
            Some(foe) => foe.place - me.place(),
            None => me.get::<Footing>().map_or(Vec3::ZERO, Footing::speed),
        };
        let way = way.with_y(0.0);
        if way.length() > 0.3 {
            let degrees = 400.0 * me.delta();
            me.turn_towards(me.position() + way, degrees);
        }
    }
}

impl Thinks for Sentry {
    fn plan() -> Plan<Self> {
        first([
            all([
                when(|_, me: &mut Me| me.danger().is_some()),
                run("runs from danger", |_, me: &mut Me| me.dodge(5.5)),
            ]),
            all([
                when(|_, me: &mut Me| near_foe(me).is_some()),
                best([
                    option(
                        "shoot",
                        |own: &mut Self, _| if own.is_its_turn { 0.9 } else { 0.3 },
                        run("shoots", Self::shoot),
                    ),
                    option(
                        "hide",
                        |own: &mut Self, _| 0.6 + 0.4 * rise(own.life, 30.0, 0.0),
                        run("hides", Self::hide),
                    ),
                ]),
            ]),
            all([
                when(|_, me: &mut Me| me.foe().is_some()),
                run("searches", Self::search),
            ]),
            all([
                when(|_, me: &mut Me| me.suspicion().is_some()),
                run("looks what that was", Self::check),
            ]),
            run("is on duty", Self::walk),
        ])
    }

    fn mind(&mut self) -> &mut Mind<Self> {
        &mut self.mind
    }
}

impl Script for Sentry {
    fn start(&mut self, me: &mut Me) {
        me.listen(|own: &mut Self, _, damage: &Damage| own.life -= damage.0);
    }

    fn fixed_update(&mut self, me: &mut Me) {
        self.reload -= me.delta();
        self.is_open -= me.delta();
        self.ducks -= me.delta();
        self.is_its_turn = near_foe(me).is_some_and(|foe| me.may_attack(foe.who, 2));
        self.think(me);
        self.crouch(me);
        Self::face(me);
    }
}
