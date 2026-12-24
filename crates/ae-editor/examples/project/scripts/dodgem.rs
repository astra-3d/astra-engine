use astra_engine_client::prelude::*;

script! {
    /// Changes its color for a moment when it walks against something. It needs a character.
    pub struct Dodgem {
        /// The color.
        hurt: Hue = Hue::hex(0xFF_3B2F),
        /// How long.
        #[range(0.0..=10.0)]
        #[unit("s")]
        seconds: f32 = 0.3,
        color: Hue,
    }
}

impl Script for Dodgem {
    fn start(&mut self, me: &mut Me) {
        self.color = me.setting("shape", "color").unwrap_or_default();
    }

    fn on_bump(&mut self, me: &mut Me, _: &Collision) {
        me.set("shape", "color", self.hurt);
        // It hears this in every tick, and only the last time counts.
        me.cancel_all::<Self>();
        me.after(self.seconds, |own: &mut Self, me| {
            me.set("shape", "color", own.color);
        });
    }
}
