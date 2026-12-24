use super::walker::Walker;
use astra_engine_client::prelude::*;

script! {
    /// Turns red as long as somebody who walks is near. The lines show how far it sees.
    pub struct Lookout {
        /// How far it sees.
        #[range(0.0..=100.0)]
        #[unit("m")]
        sight: f32 = 3.0,
        color: Hue,
        sees: bool,
    }
}

impl Script for Lookout {
    fn start(&mut self, me: &mut Me) {
        self.color = me.setting("shape", "color").unwrap_or_default();
    }

    fn fixed_update(&mut self, me: &mut Me) {
        let sees = me.nearest::<Walker>(self.sight).is_some();
        if sees != self.sees {
            self.sees = sees;
            let red = Hue::hex(0xFF_3B2F);
            me.set("shape", "color", if sees { red } else { self.color });
        }
    }

    fn on_sketch(&self, me: &Me) {
        let color = if self.sees { 0xFF_3B2F } else { 0xFF_CC00 };
        me.draw_ball(me.position(), self.sight, Hue::hex(color), 0.0);
    }
}
