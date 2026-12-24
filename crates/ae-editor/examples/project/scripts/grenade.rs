use super::monster::Damage;
use ae_gem_ai::Aware;
use ae_gem_audio_client::{Audible, Sound};
use ae_gem_physics::Physical;
use astra_engine_client::prelude::*;

script! {
    /// Lies there for a moment, and then hurts everybody near by who is not behind something.
    /// Whoever sees it runs away.
    pub struct Grenade {
        /// How long it takes.
        #[range(0.1..=20.0)]
        #[unit("s")]
        fuse: f32 = 2.6,
        /// How far it reaches.
        #[range(0.5..=50.0)]
        #[unit("m")]
        reach: f32 = 5.0,
        /// How much it hurts right beside it.
        #[range(0.0..=1000.0)]
        damage: f32 = 60.0,
        is_over: bool,
    }
}

impl Grenade {
    fn burst(&mut self, me: &mut Me) {
        self.is_over = true;
        me.make_noise(40.0);
        me.play_sound(Sound::new("sounds/shot.wav").everywhere());
        for other in me.around(self.reach) {
            let way = me.other(other).position() - me.position();
            // Only the first thing on the way feels it, so walls help.
            let first = me.ray(way, self.reach).map(|hit| hit.entity);
            if first == Some(other) {
                let part = 1.0 - way.length() / self.reach;
                me.send(other, Damage(self.damage * part.max(0.1)));
            }
        }
        me.set_velocity(Vec3::ZERO);
        me.set("shape", "color", Hue::hex(0xFFB040));
        me.set_scale(Vec3::splat(1.6));
        me.after(0.12, |_: &mut Self, me| me.destroy());
    }
}

impl Script for Grenade {
    fn start(&mut self, me: &mut Me) {
        me.be_dangerous(self.reach, self.fuse);
        me.after(self.fuse, Self::burst);
    }

    fn fixed_update(&mut self, me: &mut Me) {
        // It does not roll for ever.
        if !self.is_over {
            let speed = me.velocity();
            let slower = speed * (1.0 - 1.5 * me.delta());
            me.set_velocity(slower.with_y(speed.y));
        }
    }
}
