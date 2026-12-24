use super::monster::Damage;
use ae_gem_physics::PhysicalOne;
use astra_engine_client::prelude::*;

script! {
    /// Flies straight ahead, and hurts the first thing that it meets.
    pub struct Bolt {
        /// How fast it flies.
        #[range(0.0..=200.0)]
        #[unit("m/s")]
        speed: f32 = 28.0,
        /// How much it hurts.
        #[range(0.0..=1000.0)]
        damage: f32 = 10.0,
        /// How far it flies.
        #[range(1.0..=1000.0)]
        #[unit("m")]
        reach: f32 = 30.0,
        flown: f32,
    }
}

impl Script for Bolt {
    fn crowd_update(&mut self, me: &mut One) {
        if self.flown >= self.reach {
            return;
        }
        let step = self.speed * me.delta();
        self.flown += step;
        let hit = me.ray(me.forward(), step + 0.2).map(|hit| hit.entity);
        if let Some(other) = hit {
            self.flown = self.reach;
            let damage = self.damage;
            me.later(move |me| {
                me.send(other, Damage(damage));
                me.destroy();
            });
        } else if self.flown >= self.reach {
            me.later(|me| me.destroy());
        } else {
            me.walk_ahead(Vec3::NEG_Z * step);
        }
    }
}
