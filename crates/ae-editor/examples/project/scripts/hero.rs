use ae_gem_animation_client::{Act, Animated};
use ae_gem_physics_client::Physical;
use astra_engine_client::prelude::*;

script! {
    /// Walks and runs through the world, seen from behind. It needs a character, with a model
    /// inside of it that can move.
    pub struct Hero {
        /// The name of the model inside of it.
        body: String = "Body".into(),
        /// How fast it walks.
        #[range(0.0..=20.0)]
        #[unit("m/s")]
        walk: f32 = 1.5,
        /// How fast it runs, with Shift.
        #[range(0.0..=20.0)]
        #[unit("m/s")]
        run: f32 = 5.0,
        /// How high it jumps.
        #[range(0.0..=20.0)]
        #[unit("m")]
        jump: f32 = 0.9,
        in_air: bool,
        going: Vec3,
        facing: f32,
    }
}

impl Script for Hero {
    fn update(&mut self, me: &mut Me) {
        let Some(body) = me.child(&self.body) else {
            return;
        };
        let speed = if me.key(KeyCode::ShiftLeft) {
            self.run
        } else {
            self.walk
        };
        let strikes = me.other(body).is_animating("Punch_Cross");
        let wish = me.from_camera(me.steer()) * if strikes { 0.0 } else { speed };
        // Nobody starts or stops at once.
        let part = 1.0 - (-9.0 * me.delta()).exp();
        self.going = self.going.lerp(wish, part);
        me.go(self.going);
        if wish.length() > 0.1 {
            let to = f32::atan2(-wish.x, -wish.z);
            let way = (to - self.facing + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU);
            self.facing += (way - std::f32::consts::PI) * part;
        }
        let facing = Quat::from_rotation_y(self.facing);
        let is_down = me.is_on_ground();
        let falls = me.velocity().y <= 0.01;
        let jumps = is_down && me.key_pressed(KeyCode::Space);
        if jumps {
            me.jump(self.jump);
        }
        let mut body = me.other(body);
        body.set_rotation(facing);
        if jumps {
            self.in_air = true;
            body.animate(Act::from("Jump").fade(0.12));
        } else if self.in_air && is_down && falls {
            self.in_air = false;
            body.walk_again();
        } else if body.button_pressed(MouseButton::Left) && !strikes {
            body.animate(Act::once("Punch_Cross").speed(1.3).fade(0.1));
        } else if body.key_pressed(KeyCode::KeyE) {
            body.animate(Act::once("Roll").fade(0.1));
        } else if body.key_pressed(KeyCode::KeyT) {
            body.animate("Dance");
        } else if self.going.length() > 0.3 && body.is_animating("Dance") {
            body.walk_again();
        }
    }
}
