use ae_gem_physics_client::Physical;
use astra_engine_client::prelude::*;

script! {
    /// Walks with the arrow keys and jumps with the space bar. It needs a character.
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
        let held = |key| f32::from(u8::from(me.key(key)));
        let right = held(KeyCode::ArrowRight) - held(KeyCode::ArrowLeft);
        let back = held(KeyCode::ArrowDown) - held(KeyCode::ArrowUp);
        me.go(Vec3::new(right, 0.0, back).normalize_or_zero() * self.speed);
        if me.key_pressed(KeyCode::Space) {
            me.jump(self.jump);
        }
    }
}
