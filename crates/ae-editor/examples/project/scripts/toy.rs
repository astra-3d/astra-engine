use super::spin::Spin;
use astra_engine_client::prelude::*;

script! {
    /// Gets brighter under the pointer. A click holds the `Spin` of the same object, and another
    /// one lets it go on. It needs a collider.
    pub struct Toy {
        /// How much brighter it gets.
        #[range(0.0..=1.0)]
        glow: f32 = 0.4,
        color: Hue,
    }
}

impl Script for Toy {
    fn start(&mut self, me: &mut Me) {
        self.color = me.setting("shape", "color").unwrap_or_default();
    }

    fn on_mouse_enter(&mut self, me: &mut Me) {
        let bright = self.color.0.map(|part| part + (1.0 - part) * self.glow);
        me.set("shape", "color", Hue(bright));
    }

    fn on_mouse_exit(&mut self, me: &mut Me) {
        me.set("shape", "color", self.color);
    }

    fn on_mouse_click(&mut self, me: &mut Me) {
        let runs = me.is_running::<Spin>();
        me.set_running::<Spin>(!runs);
    }
}
