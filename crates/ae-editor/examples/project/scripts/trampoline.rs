use ae_gem_physics_client::Physical;
use astra_engine_client::prelude::*;

script! {
    /// Throws up everything that falls on it.
    pub struct Trampoline {
        /// How high things fly.
        #[range(0.0..=100.0)]
        #[unit("m")]
        height: f32 = 3.0,
    }
}

impl Script for Trampoline {
    fn on_collision_enter(&mut self, me: &mut Me, hit: &Collision) {
        // Only what comes from above.
        if hit.normal.y < -0.5 {
            let rise = (2.0 * 9.81 * self.height).sqrt();
            let mut other = me.other(hit.other);
            let speed = other.velocity().with_y(rise);
            other.set_velocity(speed);
        }
    }
}
