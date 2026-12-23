use ae_gem_physics_client::Physical;
use astra_engine_client::prelude::*;

/// Said to the player by whoever catches them.
pub struct Caught;

script! {
    /// Walks with WASD, the arrow keys or a gamepad, as the camera sees it. It needs a
    /// character. P pauses the game, and R begins it again.
    pub struct Explorer {
        /// How fast it walks.
        #[range(0.0..=50.0)]
        #[unit("m/s")]
        speed: f32 = 5.0,
        /// How high it jumps.
        #[range(0.0..=20.0)]
        #[unit("m")]
        jump: f32 = 1.2,
        is_caught: bool,
    }
}

impl Explorer {
    fn lose(&mut self, me: &mut Me, _: &Caught) {
        if self.is_caught {
            return;
        }
        self.is_caught = true;
        me.go(Vec3::ZERO);
        me.set("shape", "color", Hue::hex(0x555555));
        me.after(1.5, |_: &mut Self, me| me.restart_scene());
    }
}

impl Script for Explorer {
    fn start(&mut self, me: &mut Me) {
        me.listen(Self::lose);
    }

    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::KeyP) {
            let is_paused = me.game_speed() == 0.0;
            me.set_game_speed(if is_paused { 1.0 } else { 0.0 });
        }
        if me.key_pressed(KeyCode::KeyR) {
            me.restart_scene();
        }
        if self.is_caught {
            return;
        }
        let way = me.steer() * self.speed;
        let way = me.from_camera(way);
        me.go(way);
        if me.key_pressed(KeyCode::Space) {
            me.jump(self.jump);
        }
    }
}
