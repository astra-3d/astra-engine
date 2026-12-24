use super::defender::Defender;
use ae_gem_audio_client::{Audible, Sound};
use ae_gem_navigation::{Going, TravelsOne};
use astra_engine_client::prelude::*;

/// Hurts whoever gets it.
pub struct Damage(pub f32);

/// Said to everybody when a monster has fallen.
pub struct Slain;

script! {
    /// Finds its way to the defender and bites. It needs a character. All monsters think at the
    /// same time, so there can be thousands.
    pub struct Monster {
        /// How fast it runs.
        #[range(0.0..=20.0)]
        #[unit("m/s")]
        speed: f32 = 3.0,
        /// How much it stands.
        #[range(1.0..=1000.0)]
        life: f32 = 10.0,
        /// How much a bite hurts.
        #[range(0.0..=1000.0)]
        bite: f32 = 5.0,
        /// How long it waits between two bites.
        #[range(0.1..=10.0)]
        #[unit("s")]
        pause: f32 = 0.8,
        rests: f32,
        prey: Option<Entity>,
    }
}

impl Monster {
    fn suffer(&mut self, me: &mut Me, damage: &Damage) {
        if self.life <= 0.0 {
            return;
        }
        self.life -= damage.0;
        if self.life <= 0.0 {
            me.send_all(Slain);
            me.play_sound(Sound::new("sounds/coin.wav").varies(0.2));
            me.destroy();
        } else {
            let color = me.setting::<Hue>("shape", "color").unwrap_or_default();
            me.set("shape", "color", Hue::hex(0xFFFFFF));
            me.after(0.08, move |_: &mut Self, me| {
                me.set("shape", "color", color);
            });
        }
    }
}

impl Script for Monster {
    fn start(&mut self, me: &mut Me) {
        me.listen(Self::suffer);
        self.prey = me.all::<Defender>().first().copied();
    }

    fn crowd_update(&mut self, me: &mut One) {
        let Some(prey) = self.prey else { return };
        me.go_after(prey, self.speed);
        self.rests -= me.delta();
        if self.rests <= 0.0 && me.going() == Some(Going::There) {
            self.rests = self.pause;
            let bite = self.bite;
            // What reaches others waits until all have thought.
            me.later(move |me| me.send(prey, Damage(bite)));
        }
    }
}
