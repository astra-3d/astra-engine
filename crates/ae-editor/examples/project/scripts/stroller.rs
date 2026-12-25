use ae_gem_animation_client::{Act, Animated};
use astra_engine_client::prelude::*;

script! {
    /// Walks around, sometimes runs, and sometimes stands for a while.
    pub struct Stroller {
        /// How far it goes from where it began.
        #[range(1.0..=200.0)]
        #[unit("m")]
        around: f32 = 14.0,
        /// Tells something on the way, with the arms. Only for people.
        talks: bool = true,
        home: Vec3,
        goal: Vec3,
        speed: f32,
        waits: f32,
        chance: u32,
    }
}

impl Stroller {
    /// A number from 0 to 1 that looks random, and is another one for everybody.
    fn chance(&mut self) -> f32 {
        self.chance = self
            .chance
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.chance >> 8) as f32 / 16_777_216.0
    }
}

impl Script for Stroller {
    fn start(&mut self, me: &mut Me) {
        self.home = me.position();
        self.goal = self.home;
        let place = self.home * 97.0;
        self.chance = (place.x as i32 as u32).wrapping_mul(31) ^ place.z as i32 as u32;
        for _ in 0..3 {
            self.chance();
        }
        self.waits = self.chance() * 5.0;
        let turn = self.chance() * 360.0;
        me.set_rotation(Quat::from_rotation_y(turn.to_radians()));
    }

    fn fixed_update(&mut self, me: &mut Me) {
        if self.waits > 0.0 {
            self.waits -= me.delta();
            if self.waits <= 0.0 {
                let (sin, cos) = (self.chance() * std::f32::consts::TAU).sin_cos();
                let far = self.around * self.chance().sqrt();
                self.goal = self.home + Vec3::new(sin * far, 0.0, cos * far);
                let runs = self.chance() < 0.25;
                self.speed = if runs { 4.0 } else { 1.2 } + self.chance() * 0.6;
                if self.talks && !runs && self.chance() < 0.3 {
                    // Tells something on the way, with the arms only.
                    let talk = Act::once("Idle_Talking").fade(0.4);
                    me.animate(talk.only("DEF-spine.002"));
                }
            }
            return;
        }
        let way = (self.goal - me.position()).with_y(0.0);
        if way.length() < 0.3 {
            self.waits = 1.0 + self.chance() * 6.0;
            if self.talks && self.chance() < 0.15 {
                me.animate(Act::once("Idle_Talking").fade(0.3));
            }
            return;
        }
        let to = Quat::from_rotation_y(f32::atan2(-way.x, -way.z));
        let turned = me.rotation().slerp(to, 1.0 - (-6.0 * me.delta()).exp());
        me.set_rotation(turned);
        let step = turned * Vec3::NEG_Z * self.speed * me.delta();
        me.walk(step);
    }
}
