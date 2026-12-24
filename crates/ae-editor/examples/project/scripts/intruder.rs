use ae_gem_ai::Aware;
use ae_gem_navigation::{Habits, Travels};
use ae_gem_physics::{Footing, Physical};
use astra_engine_client::prelude::*;

use super::monster::Damage;
use super::sentry::Sentry;

script! {
    /// Sneaks past the guards. It finds its own way, until the player steers it. With Run it is
    /// faster, and they hear it. With Fire it throws a grenade to where the pointer is. It needs a character and a side.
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
        /// What it throws.
        grenade: Pattern = Pattern::NONE,
        /// How long it takes until it can throw the next one.
        #[range(0.1..=60.0)]
        #[unit("s")]
        pause: f32 = 6.0,
        rests: f32,
        most: f32,
        is_steered: bool,
        start: Vec3,
        steps: f32,
    }
}

impl Intruder {
    /// Throws a grenade so that it comes down at a place.
    fn throw(&mut self, me: &mut Me, to: Vec3) {
        if self.rests > 0.0 {
            return;
        }
        self.rests = self.pause;
        let from = me.position() + Vec3::Y * 0.9;
        let way = (to - from).clamp_length_max(16.0);
        let time = 0.5 + way.length() * 0.05;
        if let Some(grenade) = me.spawn_pattern(&self.grenade, from) {
            let speed = way / time + Vec3::Y * (9.81 * time * 0.5);
            me.other(grenade).set_velocity(speed);
        }
    }

    fn suffer(&mut self, me: &mut Me, damage: &Damage) {
        self.life -= damage.0;
        // Nobody steers it, so it defends itself.
        if !self.is_steered
            && let Some(guard) = me.nearest::<Sentry>(14.0)
        {
            let to = me.other(guard).position();
            self.throw(me, to);
        }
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
        self.rests -= me.delta();
        if self.is_steered
            && me.held("Fire")
            && let Some(hit) = me.pointed(300.0)
        {
            let to = hit.place - Position::default();
            self.throw(me, to);
        }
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
