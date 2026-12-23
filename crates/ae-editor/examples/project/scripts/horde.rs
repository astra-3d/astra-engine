use astra_engine_client::prelude::*;

script! {
    /// Fills the ground around it with copies of another object.
    pub struct Horde {
        /// How many there are.
        #[range(0..=20000)]
        count: i32 = 5000,
        /// The name of the object that is copied.
        of: String = "Monster".into(),
        /// How much ground each of them has.
        #[range(0.5..=10.0)]
        #[unit("m")]
        room: f32 = 1.1,
    }
}

impl Script for Horde {
    fn start(&mut self, me: &mut Me) {
        let middle = me.position();
        for i in 0..self.count {
            // Spread evenly, like the seeds of a sunflower.
            let i = i as f32;
            let (sin, cos) = (i * 2.399_963).sin_cos();
            let far = 8.0 + i.sqrt() * self.room * 0.6;
            me.spawn(&self.of, middle + Vec3::new(cos * far, 0.0, sin * far));
        }
    }
}
