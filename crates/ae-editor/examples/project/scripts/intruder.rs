use ae_gem_ai::Aware;
use ae_gem_navigation::{Habits, Travels};
use ae_gem_physics::{Footing, Physical};
use astra_engine_client::prelude::*;

use super::monster::Damage;

script! {
    /// Sneaks past the guards. It finds its own way, until the player steers it. With Run it is
    /// faster, and they hear it. It needs a character and a side.
    pub struct Intruder {
        /// Where it goes as long as nobody steers it.
        rounds: Vec<Vec3> = vec![],
        /// How fast it walks. With Run it is twice as fast.
        #[range(0.0..=20.0)]
        #[unit("m/s")]
        speed: f32 = 2.4,
        /// How much it stands until it has to begin again.
        #[range(1.0..=1000.0)]
        life: f32 = 60.0,
        most: f32,
        is_steered: bool,
        start: Vec3,
        steps: f32,
    }
}

impl Intruder {
    fn suffer(&mut self, me: &mut Me, damage: &Damage) {
        self.life -= damage.0;
        if self.life <= 0.0 {
            me.print("was caught, and begins again");
            self.life = self.most;
            me.stop_going();
            me.set_position(self.start);
        }
    }
}

impl Script for Intruder {
    fn start(&mut self, me: &mut Me) {
        self.most = self.life;
        self.start = me.position();
        me.listen(Self::suffer);
    }

    fn fixed_update(&mut self, me: &mut Me) {
        let runs = me.held("Run");
        let way = me.steer();
        if way != Vec3::ZERO && !self.is_steered {
            self.is_steered = true;
            me.stop_going();
        }
        if self.is_steered {
            let speed = if runs { self.speed * 2.0 } else { self.speed };
            let way = me.from_camera(way) * speed;
            me.go(way);
            if me.pressed("Jump") {
                me.jump(1.1);
            }
        } else {
            me.patrol(&self.rounds, self.speed, 0.5);
        }
        let speed = me.get::<Footing>().map_or(Vec3::ZERO, Footing::speed);
        let speed = speed.with_y(0.0);
        if speed.length() > 0.3 {
            let degrees = 500.0 * me.delta();
            me.turn_towards(me.position() + speed, degrees);
        }
        // Whoever runs is heard with every step.
        self.steps += speed.length() * me.delta();
        if self.steps > 1.6 {
            self.steps = 0.0;
            if speed.length() > 3.5 {
                me.make_noise(14.0);
            }
        }
    }
}
