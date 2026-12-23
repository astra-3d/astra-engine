use ae_gem_physics_client::Physical;
use astra_engine_client::prelude::*;

script! {
    /// Walks with the arrow keys and jumps with the space bar. It needs a body.
    pub struct Walker {
        /// How fast it walks.
        #[range(0.0..=50.0)]
        #[unit("m/s")]
        speed: f32 = 4.0,
        /// How high it jumps.
        #[range(0.0..=20.0)]
        #[unit("m")]
        jump: f32 = 1.2,
    }
}

impl Script for Walker {
    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::Space) && me.is_on_ground() {
            let rise = (2.0 * 9.81 * self.jump).sqrt();
            let speed = me.velocity().with_y(rise);
            me.set_velocity(speed);
        }
    }

    fn fixed_update(&mut self, me: &mut Me) {
        let held = |key| f32::from(u8::from(me.key(key)));
        let right = held(KeyCode::ArrowRight) - held(KeyCode::ArrowLeft);
        let back = held(KeyCode::ArrowDown) - held(KeyCode::ArrowUp);
        let way = Vec3::new(right, 0.0, back).normalize_or_zero() * self.speed;
        let now = me.velocity();
        // Quickly, but not at once.
        let speed = now.lerp(way.with_y(now.y), (12.0 * me.delta()).min(1.0));
        me.set_velocity(speed.with_y(now.y));
    }
}
