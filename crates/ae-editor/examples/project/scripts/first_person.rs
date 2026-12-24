use ae_gem_audio_client::{Audible, Sound};
use ae_gem_physics_client::{Body, Physical};
use ae_gem_ui_client::Interface;
use astra_engine_client::prelude::*;

script! {
    /// Walks and looks around in the first person, and shoots at what is in the middle. It needs a
    /// character, and a camera inside of it. Escape gives the mouse back, and a click takes it.
    pub struct FirstPerson {
        /// How fast it walks. With Shift it is almost twice as fast.
        #[range(0.0..=50.0)]
        #[unit("m/s")]
        speed: f32 = 4.5,
        /// How high it jumps.
        #[range(0.0..=20.0)]
        #[unit("m")]
        jump: f32 = 1.1,
        /// How fast it looks around.
        #[range(0.1..=5.0)]
        sensitivity: f32 = 1.0,
        /// How hard a shot pushes.
        #[range(0.0..=1000.0)]
        force: f32 = 12.0,
        shots: u32,
        hits: u32,
        look: Vec3,
    }
}

impl FirstPerson {
    fn shoot(&mut self, me: &mut Me) {
        self.shots += 1;
        let sound = Sound::new("sounds/shot.wav").everywhere();
        me.play_sound(sound.varies(0.06));
        let Some((_, way)) = me.pointer_ray() else {
            return;
        };
        if let Some(hit) = me.pointed(200.0)
            && me.other(hit.entity).get::<Body>().is_some()
        {
            self.hits += 1;
            me.other(hit.entity).kick(way * self.force);
        }
        if let Some(label) = me.find("Score") {
            let text = format!("{} of {} hit", self.hits, self.shots);
            me.other(label).write(text);
        }
    }
}

impl Script for FirstPerson {
    fn start(&mut self, me: &mut Me) {
        me.lock_pointer(true);
    }

    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::Escape) {
            me.lock_pointer(false);
        }
        self.look += me.look_input() * self.sensitivity;
        self.look.y = self.look.y.clamp(-89.0, 89.0);
        if let Some(camera) = me.camera() {
            let [right, up] = [self.look.x, self.look.y].map(f32::to_radians);
            let turn = Quat::from_rotation_y(-right) * Quat::from_rotation_x(up);
            me.other(camera).set_rotation(turn);
        }
        let fast = if me.key(KeyCode::ShiftLeft) { 1.8 } else { 1.0 };
        let way = me.from_camera(me.steer() * self.speed * fast);
        me.go(way);
        if me.key_pressed(KeyCode::Space) {
            me.jump(self.jump);
        }
        if me.button_pressed(MouseButton::Left) {
            if me.is_pointer_locked() {
                self.shoot(me);
            } else {
                me.lock_pointer(true);
            }
        }
    }
}
