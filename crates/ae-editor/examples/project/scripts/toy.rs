use super::spin::Spin;
use astra_engine_client::prelude::*;

script! {
    /// Gets brighter under the pointer. A click holds the `Spin` of the same object, and another
    /// one lets it go on. The wheel makes it larger or smaller, and a right click gives it its
    /// first size again. It needs a collider.
    pub struct Toy {
        /// How much brighter it gets.
        #[range(0.0..=1.0)]
        glow: f32 = 0.4,
        color: Hue,
        size: Vec3,
    }
}

impl Script for Toy {
    fn start(&mut self, me: &mut Me) {
        self.color = me.setting("shape", "color").unwrap_or_default();
        self.size = me.scale();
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

    fn on_mouse_right_click(&mut self, me: &mut Me) {
        me.set_scale(self.size);
    }

    fn on_mouse_scroll(&mut self, me: &mut Me, lines: f32) {
        let factor = (me.scale().x / self.size.x * 1.1_f32.powf(lines)).clamp(0.5, 1.5);
        me.set_scale(self.size * factor);
    }
}
