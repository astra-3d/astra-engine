use super::monster::Damage;
use ae_gem_ai::Directs;
use ae_gem_audio_client::{Audible, Sound};
use ae_gem_physics::Physical;
use ae_gem_ui_client::Interface;
use astra_engine_client::prelude::*;

/// Said to everybody when the defender has fallen.
pub struct Fallen;

script! {
    /// Walks as the player steers, and shoots at what is under the pointer as long as Fire is
    /// held. It needs a character.
    pub struct Defender {
        /// How fast it walks. With Run it is half as fast again.
        #[range(0.0..=50.0)]
        #[unit("m/s")]
        speed: f32 = 5.0,
        /// How much it stands.
        #[range(1.0..=1000.0)]
        life: f32 = 100.0,
        /// What it shoots.
        bolt: Pattern = Pattern::NONE,
        /// How long it takes until the next shot.
        #[range(0.02..=5.0)]
        #[unit("s")]
        pause: f32 = 0.14,
        rests: f32,
        most: f32,
        aim: Vec3,
    }
}

impl Defender {
    fn suffer(&mut self, me: &mut Me, damage: &Damage) {
        if self.life <= 0.0 {
            return;
        }
        self.life = (self.life - damage.0).max(0.0);
        // For a director, if there is one.
        me.add_stress(damage.0 / self.most * 1.5);
        if let Some(bar) = me.find("Life") {
            me.other(bar).set_value(self.life / self.most * 100.0);
        }
        if self.life == 0.0 {
            me.go(Vec3::ZERO);
            me.play_sound(Sound::new("sounds/caught.wav").everywhere());
            me.set("shape", "color", Hue::hex(0x555555));
            me.send_all(Fallen);
        }
    }

    fn shoot(&mut self, me: &mut Me) {
        self.rests = self.pause;
        if let Some(hit) = me.pointed(300.0) {
            let way = (hit.place - me.place()).with_y(0.0);
            self.aim = way.try_normalize().unwrap_or(self.aim);
        }
        let from = me.position() + self.aim * 0.7;
        if let Some(bolt) = me.spawn_pattern(&self.bolt, from) {
            me.other(bolt).look_at(from + self.aim);
            me.play_sound(Sound::new("sounds/shot.wav").everywhere().varies(0.1));
        }
    }
}

impl Script for Defender {
    fn start(&mut self, me: &mut Me) {
        self.most = self.life;
        self.aim = Vec3::NEG_Z;
        me.listen(Self::suffer);
    }

    fn fixed_update(&mut self, me: &mut Me) {
        if self.life <= 0.0 {
            return;
        }
        let fast = if me.held("Run") { 1.5 } else { 1.0 };
        let way = me.from_camera(me.steer() * self.speed * fast);
        me.go(way);
        self.rests -= me.delta();
        if self.rests <= 0.0 && me.held("Fire") {
            self.shoot(me);
        }
    }
}
