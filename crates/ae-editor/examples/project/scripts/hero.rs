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
        let strikes = me.other(body).is_animating("Attack");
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
        let jumps = me.key_pressed(KeyCode::Space) && me.is_on_ground();
        if jumps {
            me.jump(self.jump);
        }
        let mut body = me.other(body);
        body.set_rotation(facing);
        if jumps {
            body.animate(Act::once("Jump").speed(1.4).fade(0.08));
        } else if body.button_pressed(MouseButton::Left) && !strikes {
            body.animate(Act::once("Attack"));
        } else if body.key_pressed(KeyCode::KeyE) {
            body.animate(Act::once("Wave").fade(0.25));
        }
    }
}
