use astra_engine_client::prelude::*;

script! {
    /// Turns around the upright axis while the game runs.
    pub struct Spin {
        /// How far it turns in a second.
        #[range(-3600.0..=3600.0)]
        #[unit("°")]
        speed: f32 = 90.0,
    }
}

impl Script for Spin {
    fn fixed_update(&mut self, me: &mut Me) {
        me.turn(Vec3::Y * self.speed * me.delta());
    }
}
