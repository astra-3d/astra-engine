use ae_gem_navigation_client::Travels;
use astra_engine_client::prelude::*;

script! {
    /// Runs after another object, round everything that is in the way. It needs a character.
    pub struct Chaser {
        /// The name of the object that it runs to.
        target: String = "Player".into(),
        /// How fast it runs.
        #[range(0.0..=50.0)]
        #[unit("m/s")]
        speed: f32 = 3.0,
    }
}

impl Script for Chaser {
    fn start(&mut self, me: &mut Me) {
        if let Some(target) = me.find(&self.target) {
            me.go_after(target, self.speed);
        }
    }
}
