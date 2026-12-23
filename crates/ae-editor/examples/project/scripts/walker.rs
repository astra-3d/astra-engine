use astra_engine_client::prelude::*;

script! {
    /// Walks with the arrow keys and jumps with the space bar.
    pub struct Walker {
        /// How fast it walks.
        #[range(0.0..=50.0)]
        #[unit("m/s")]
        speed: f32 = 4.0,
        /// How high it jumps.
        #[range(0.0..=20.0)]
        #[unit("m")]
        jump: f32 = 1.2,
        floor: f32,
        rise: f32,
    }
}

/// How fast things fall, in m/s².
const GRAVITY: f32 = 9.81;

impl Script for Walker {
    fn start(&mut self, me: &mut Me) {
        self.floor = me.position().y;
    }

    fn update(&mut self, me: &mut Me) {
        let is_down = me.position().y <= self.floor;
        if is_down && me.key_pressed(KeyCode::Space) {
            self.rise = (2.0 * GRAVITY * self.jump).sqrt();
        }
    }

    fn fixed_update(&mut self, me: &mut Me) {
        let held = |key| f32::from(u8::from(me.key(key)));
        let right = held(KeyCode::ArrowRight) - held(KeyCode::ArrowLeft);
        let back = held(KeyCode::ArrowDown) - held(KeyCode::ArrowUp);
        let way = Vec3::new(right, 0.0, back).normalize_or_zero() * self.speed;
        let mut at = me.position() + (way + Vec3::Y * self.rise) * me.delta();
        self.rise -= GRAVITY * me.delta();
        if at.y <= self.floor {
            (at.y, self.rise) = (self.floor, 0.0);
        }
        me.set_position(at);
    }
}
