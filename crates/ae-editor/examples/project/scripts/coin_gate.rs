use super::coin::{Coin, Found};
use ae_gem_audio_client::{Audible, Sound, SoundPath};
use astra_engine_client::prelude::*;

script! {
    /// Opens once all coins are found.
    pub struct CoinGate {
        /// What moves out of the way.
        door: Target = Target::NONE,
        /// The lamp that shows whether it is open.
        lamp: Target = Target::NONE,
        /// How far down the door goes.
        #[range(0.0..=20.0)]
        #[unit("m")]
        depth: f32 = 2.6,
        /// What is heard while it opens.
        sound: SoundPath = SoundPath::NONE,
        left: usize,
    }
}

impl CoinGate {
    fn count(&mut self, me: &mut Me, _: &Found) {
        self.left = self.left.saturating_sub(1);
        if self.left > 0 {
            return;
        }
        if let Some(lamp) = me.target(self.lamp) {
            me.other(lamp).set("light", "color", Hue::hex(0x5CFF7A));
        }
        let Some(door) = me.target(self.door) else {
            return;
        };
        me.play_sound(Sound::from(&self.sound).reach(60.0));
        let start = me.other(door).position();
        me.over(1.5, move |gate: &mut Self, me, part| {
            let down = Vec3::NEG_Y * gate.depth * ease(part);
            me.other(door).set_position(start + down);
        });
    }
}

impl Script for CoinGate {
    fn start(&mut self, me: &mut Me) {
        self.left = me.all::<Coin>().len();
        me.listen(Self::count);
    }
}
