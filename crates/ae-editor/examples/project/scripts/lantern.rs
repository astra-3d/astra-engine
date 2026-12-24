use astra_engine_client::prelude::*;

choices! {
    /// How the light of a lantern feels.
    pub enum Mood {
        Warm,
        Cold,
        Spooky,
    }
}

script! {
    /// Gives a light and a shape the same color. Choose another mood in the inspector, and both
    /// change at once, without pressing Play.
    pub struct Lantern {
        mood: Mood = Mood::Warm,
        /// How strong it is at least when it flickers.
        #[range(0.0..=100.0)]
        least: f32 = 3.0,
        /// How strong it is at most. Never less than the other.
        #[range(0.0..=100.0)]
        most: f32 = 5.0,
    }
}

impl Script for Lantern {
    fn on_edit(&mut self, object: &mut Edited) {
        self.most = self.most.max(self.least);
        let color = match self.mood {
            Mood::Warm => Hue::hex(0xFF_D28C),
            Mood::Cold => Hue::hex(0x9C_CBFF),
            Mood::Spooky => Hue::hex(0x7D_FF8A),
        };
        object.set("light", "color", color);
        object.set("shape", "color", color);
    }

    fn start(&mut self, me: &mut Me) {
        me.every(0.1, |own: &mut Self, me| {
            let strength = me.random_in(own.least..=own.most);
            me.set("light", "strength", strength);
        });
    }
}
