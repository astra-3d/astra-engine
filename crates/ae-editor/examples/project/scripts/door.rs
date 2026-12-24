use ae_gem_navigation::Wanted;
use astra_engine_client::prelude::*;

script! {
    /// Slides up for whoever wants to get through, and closes behind them.
    pub struct Door {
        /// How high it goes.
        #[range(0.0..=20.0)]
        #[unit("m")]
        height: f32 = 2.4,
        /// How long it stays open.
        #[range(0.0..=60.0)]
        #[unit("s")]
        open: f32 = 3.0,
        left: f32,
        shut: Vec3,
    }
}

impl Script for Door {
    fn start(&mut self, me: &mut Me) {
        self.shut = me.position();
        me.listen(|door: &mut Self, _, _: &Wanted| door.left = door.open);
    }

    fn fixed_update(&mut self, me: &mut Me) {
        self.left -= me.delta();
        let up = if self.left > 0.0 { self.height } else { 0.0 };
        me.move_towards(self.shut + Vec3::Y * up, 4.0 * me.delta());
    }
}
