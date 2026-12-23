use ae_gem_physics_client::Physical;
use astra_engine_client::prelude::*;

script! {
    /// Runs to another object. It needs a body.
    pub struct Chaser {
        /// The name of the object that it runs to.
        target: String = "Player".into(),
        /// How fast it runs.
        #[range(0.0..=50.0)]
        #[unit("m/s")]
        speed: f32 = 3.0,
        found: Option<Entity>,
    }
}

impl Script for Chaser {
    fn start(&mut self, me: &mut Me) {
        self.found = me.find(&self.target);
    }

    fn fixed_update(&mut self, me: &mut Me) {
        let Some(target) = self.found else { return };
        let way = me.other(target).position() - me.position();
        let way = way.with_y(0.0).normalize_or_zero() * self.speed;
        let now = me.velocity();
        me.set_velocity(way.with_y(now.y));
    }
}
