//! What scripts can ask about what they notice.

use astra_engine::prelude::*;

use crate::danger::{Danger, Dangers, Threat};
use crate::relations::{Relation, Sides};
use crate::sense::{How, Known, Memory, Noise, Noises, Senses};

/// Noticing others, for [`Me`]. Most of it needs the part **Senses** on the object.
///
/// ```
/// use ae_gem_ai::{Aware, Noticed};
/// use ae_gem_navigation::Travels;
/// use astra_engine::prelude::*;
///
/// script! {
///     /// Hunts whoever it sees, and looks where it has heard something.
///     struct Watchman {}
/// }
///
/// impl Script for Watchman {
///     fn start(&mut self, me: &mut Me) {
///         me.listen(|_: &mut Self, me, _: &Noticed| {
///             log::info!("{}: who is there?", me.name());
///         });
///     }
///
///     fn fixed_update(&mut self, me: &mut Me) {
///         if let Some(foe) = me.foe() {
///             me.go_to(foe.place.local, 4.0);
///         } else if let Some(noise) = me.suspicion() {
///             me.go_to(noise.place.local, 1.5);
///         }
///     }
/// }
/// ```
pub trait Aware {
    /// The enemy that matters most: one it is sure of, better seen than remembered, and the
    /// nearest of them.
    fn foe(&self) -> Option<Known>;
    /// What it has noticed without being sure, such as a noise or a shadow. The latest one.
    fn suspicion(&self) -> Option<Known>;
    /// Whether it sees somebody at this moment and knows who that is.
    fn sees(&self, who: Entity) -> bool;
    /// What it knows about somebody.
    fn known(&self, who: Entity) -> Option<Known>;
    /// Everybody it knows something about.
    fn all_known(&self) -> Vec<Known>;
    /// The nearest [`Danger`] that it has noticed and has to get away from, until it is over.
    fn danger(&self) -> Option<Threat>;
    /// Makes everything up to some metres around it dangerous for some seconds, so that others
    /// run away.
    fn be_dangerous(&mut self, reach: f32, seconds: f32);
    /// Notices somebody at once, such as whoever has hit it.
    fn notice(&mut self, who: Entity);
    /// Forgets somebody, such as when nobody is where they were seen last.
    fn give_up(&mut self, who: Entity);
    /// Makes a noise at its place that others hear this far away, in metres. Behind walls it is
    /// half as far.
    fn make_noise(&mut self, reach: f32);
    /// How angry it is with somebody, from 0 on.
    fn anger_at(&self, who: Entity) -> f32;
    /// Makes it more angry with somebody, such as by the damage that they did, or less with a
    /// number below 0. It goes for those with whom it is angry even if others are nearer, and
    /// even if there is [`Peace`](Relation::Peace) between their sides. Anger halves every 10 s.
    fn provoke(&mut self, by: Entity, much: f32);
    /// Changes what two sides are to each other, by their names.
    fn set_relation(&mut self, one: &str, other: &str, relation: Relation);
}

/// The same for [`One`] of a crowd.
pub trait AwareOne {
    /// The enemy that matters most, as [`Aware::foe`].
    fn foe(&self) -> Option<Known>;
    /// What it has noticed without being sure, as [`Aware::suspicion`].
    fn suspicion(&self) -> Option<Known>;
    /// Whether it sees somebody at this moment and knows who that is.
    fn sees(&self, who: Entity) -> bool;
    /// What it knows about somebody.
    fn known(&self, who: Entity) -> Option<Known>;
    /// The nearest [`Danger`] that it has to get away from, as [`Aware::danger`].
    fn danger(&self) -> Option<Threat>;
    /// Makes everything around it dangerous, after all of the crowd have run.
    fn be_dangerous(&mut self, reach: f32, seconds: f32);
    /// Notices somebody, after all of the crowd have run.
    fn notice(&mut self, who: Entity);
    /// Forgets somebody, after all of the crowd have run.
    fn give_up(&mut self, who: Entity);
    /// Makes a noise, after all of the crowd have run.
    fn make_noise(&mut self, reach: f32);
    /// How angry it is with somebody, from 0 on.
    fn anger_at(&self, who: Entity) -> f32;
    /// Makes it more angry with somebody, as [`Aware::provoke`], after all of the crowd have run.
    fn provoke(&mut self, by: Entity, much: f32);
    /// Changes what two sides are to each other, after all of the crowd have run.
    fn set_relation(&mut self, one: &str, other: &str, relation: Relation);
}

macro_rules! asks {
    () => {
        fn foe(&self) -> Option<Known> {
            self.get::<Memory>()?.foe(self.place()).copied()
        }

        fn suspicion(&self) -> Option<Known> {
            self.get::<Memory>()?.suspicion().copied()
        }

        fn sees(&self, who: Entity) -> bool {
            self.known(who).is_some_and(|k| k.is_seen && k.is_sure())
        }

        fn known(&self, who: Entity) -> Option<Known> {
            self.get::<Memory>()?.of(who).copied()
        }

        fn anger_at(&self, who: Entity) -> f32 {
            self.get::<Memory>().map_or(0.0, |memory| memory.anger(who))
        }

        fn danger(&self) -> Option<Threat> {
            let who = self.get::<Memory>()?.fear?;
            self.peek().get_resource::<Dangers>()?.of(who).copied()
        }
    };
}

impl Aware for Me<'_> {
    asks!();

    fn all_known(&self) -> Vec<Known> {
        self.get::<Memory>().map_or(vec![], |m| m.all().to_vec())
    }

    fn be_dangerous(&mut self, reach: f32, seconds: f32) {
        self.insert(Danger::lasting(reach, seconds));
    }

    fn notice(&mut self, who: Entity) {
        if !self.other(who).is_there() || self.get::<Senses>().is_none() {
            return;
        }
        let known = Known {
            who,
            place: self.other(who).place(),
            speed: Vec3::ZERO,
            sure: 1.0,
            is_seen: false,
            how: How::Felt,
            age: 0.0,
        };
        if let Some(mut memory) = self.get_mut::<Memory>() {
            memory.learn(known);
        }
    }

    fn give_up(&mut self, who: Entity) {
        if let Some(mut memory) = self.get_mut::<Memory>() {
            memory.forget(who);
        }
    }

    fn make_noise(&mut self, reach: f32) {
        let noise = Noise {
            who: self.entity(),
            place: self.place(),
            reach,
        };
        if let Some(mut noises) = self.world().get_resource_mut::<Noises>() {
            noises.0.push(noise);
        }
    }

    fn provoke(&mut self, by: Entity, much: f32) {
        if let Some(mut memory) = self.get_mut::<Memory>() {
            memory.provoke(by, much);
        }
    }

    fn set_relation(&mut self, one: &str, other: &str, relation: Relation) {
        if let Some(mut sides) = self.world().get_resource_mut::<Sides>() {
            sides.set(one, other, relation);
        }
    }
}

impl AwareOne for One<'_> {
    asks!();

    fn be_dangerous(&mut self, reach: f32, seconds: f32) {
        self.later(move |me| me.be_dangerous(reach, seconds));
    }

    fn notice(&mut self, who: Entity) {
        self.later(move |me| me.notice(who));
    }

    fn give_up(&mut self, who: Entity) {
        self.later(move |me| me.give_up(who));
    }

    fn make_noise(&mut self, reach: f32) {
        self.later(move |me| me.make_noise(reach));
    }

    fn provoke(&mut self, by: Entity, much: f32) {
        self.later(move |me| me.provoke(by, much));
    }

    fn set_relation(&mut self, one: &str, other: &str, relation: Relation) {
        let [one, other] = [one, other].map(str::to_owned);
        self.later(move |me| me.set_relation(&one, &other, relation));
    }
}
