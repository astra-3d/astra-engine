use ae_gem_animation_client::{Act, Animated};
use ae_gem_physics::Physical;
use astra_engine_client::prelude::*;

script! {
    /// Walks, runs, strikes, rolls and falls through the world, seen from behind. K lets it fall
    /// and get up again, and L lets it look at something and point at it. It needs a character,
    /// with a model inside of it that does what `graphs/roam.agraph` says.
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
        /// What it looks at and points at with L.
        interest: Target = Target::NONE,
        /// What it has in its hand. It is only there while the hero is armed.
        weapon: Target = Target::NONE,
        points: bool,
        is_armed: bool,
        going: Vec3,
        facing: f32,
    }
}

impl Script for Hero {
    fn update(&mut self, me: &mut Me) {
        let Some(body) = me.child(&self.body) else {
            return;
        };
        if me.key_pressed(KeyCode::KeyK) {
            let blow = Quat::from_rotation_y(self.facing) * Vec3::new(0.0, 0.5, 2.0);
            let mut body = me.other(body);
            if body.is_down() {
                body.get_up(1.2);
            } else if self.going.length() > 2.0 {
                // Who runs falls over by itself.
                body.fall(Vec3::ZERO);
            } else {
                body.fall(blow);
            }
        }
        if me.other(body).is_down() {
            self.going = Vec3::ZERO;
            return;
        }
        let rolls = me.other(body).is_animating("Roll_RM");
        let speed = if me.held("Run") { self.run } else { self.walk };
        let wish = me.from_camera(me.steer()) * if rolls { 0.0 } else { speed };
        // Nobody starts or stops at once.
        let part = 1.0 - (-9.0 * me.delta()).exp();
        self.going = self.going.lerp(wish, part);
        if wish.length() > 0.1 {
            let to = f32::atan2(-wish.x, -wish.z);
            let way = (to - self.facing + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU);
            self.facing += (way - std::f32::consts::PI) * part;
        }
        let facing = Quat::from_rotation_y(self.facing);
        let is_down = me.is_on_ground();
        let jumps = is_down && !rolls && me.pressed("Jump");
        if jumps {
            me.jump(self.jump);
        }
        let in_air = jumps || !is_down;
        let interest = me.target(self.interest);
        if let Some(weapon) = me.target(self.weapon) {
            let mut weapon = me.other(weapon);
            match (self.is_armed, weapon.is_hidden()) {
                (true, true) => weapon.show(),
                (false, false) => weapon.hide(),
                _ => {}
            }
        }
        let mut body = me.other(body);
        // It knows where the way goes before it goes there.
        body.want_to_go(wish);
        body.set_rotation(facing);
        body.switch_animation("in_air", in_air);
        if body.key_pressed(KeyCode::KeyF) {
            self.is_armed = !self.is_armed;
            body.switch_animation("armed", self.is_armed);
        }
        if body.key_pressed(KeyCode::KeyL)
            && let Some(thing) = interest
        {
            self.points = !self.points;
            if self.points {
                body.look_with_head(thing);
                body.reach("left hand", thing);
            } else {
                body.look_ahead();
                body.take_back("left hand");
            }
        }
        if body.pressed("Fire") && !body.is_animating("Sword_Attack") {
            // The legs go on with what they do.
            let blow = Act::once("Sword_Attack").speed(1.4).fade(0.12);
            body.animate(blow.only("DEF-spine.001"));
        } else if body.key_pressed(KeyCode::KeyE) && is_down && !rolls {
            body.animate(Act::once("Roll_RM").speed(1.4).fade(0.12).travels());
        } else if body.key_pressed(KeyCode::KeyT) {
            body.animate(Act::from("Dance"));
        } else if self.going.length() > 0.3 && body.is_animating("Dance") {
            body.walk_again();
        }
    }

    fn fixed_update(&mut self, me: &mut Me) {
        let Some(body) = me.child(&self.body) else {
            return;
        };
        let body = me.other(body);
        // A roll says itself how far it goes.
        let velocity = if body.is_animating("Roll_RM") {
            body.animation_travel() / body.delta()
        } else {
            self.going
        };
        me.go(velocity);
    }
}
