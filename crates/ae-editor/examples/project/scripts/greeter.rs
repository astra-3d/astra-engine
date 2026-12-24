use ae_gem_animation_client::{Act, Animated};
use astra_engine_client::prelude::*;

script! {
    /// Waves again and again, with a movement that was made in the editor.
    pub struct Greeter {
        waits: f32 = 1.0,
    }
}

impl Script for Greeter {
    fn update(&mut self, me: &mut Me) {
        self.waits -= me.delta();
        if self.waits < 0.0 {
            self.waits = 5.0;
            me.animate(Act::once("wave").fade(0.2));
        }
    }
}
