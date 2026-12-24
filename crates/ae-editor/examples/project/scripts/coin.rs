use ae_gem_audio_client::{Audible, Sound};
use astra_engine_client::prelude::*;

/// Said to everybody when the player has found a coin.
pub struct Found;

script! {
    /// Turns until somebody walks into it. Its collider has to be a trigger.
    pub struct Coin {
        /// How far it turns in a second.
        #[range(0.0..=1000.0)]
        #[unit("°")]
        speed: f32 = 150.0,
        is_found: bool,
    }
}

impl Script for Coin {
    fn fixed_update(&mut self, me: &mut Me) {
        me.turn(Vec3::Y * self.speed * me.delta());
    }

    fn on_trigger_enter(&mut self, me: &mut Me, other: Entity) {
        if self.is_found
            || me
                .other(other)
                .script::<super::explorer::Explorer>()
                .is_none()
        {
            return;
        }
        self.is_found = true;
        self.speed *= 6.0;
        me.send_all(Found);
        me.play_sound(Sound::new("sounds/coin.wav").everywhere().varies(0.04));
        // It flies up and gets smaller.
        let (start, size) = (me.position(), me.scale());
        me.over(0.4, move |_: &mut Self, me, part| {
            me.set_position(start + Vec3::Y * 1.5 * ease(part));
            me.set_scale(size * (1.0 - ease(part)).max(0.01));
            if part == 1.0 {
                me.destroy();
            }
        });
    }
}
