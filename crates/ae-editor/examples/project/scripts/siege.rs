use super::defender::Fallen;
use super::monster::{Monster, Slain};
use ae_gem_audio_client::{Audible, Sound};
use ae_gem_ui_client::Interface;
use astra_engine_client::prelude::*;

group! {
    /// Monsters that come together.
    pub struct Wave {
        /// What comes.
        monster: Pattern = Pattern::NONE,
        /// How many.
        #[range(1..=10000)]
        count: i32 = 10,
        /// How many of them come in a second.
        #[range(1.0..=1000.0)]
        #[unit("/s")]
        flow: f32 = 8.0,
        /// How long it is quiet before.
        #[range(0.0..=60.0)]
        #[unit("s")]
        pause: f32 = 3.0,
    }
}

script! {
    /// Sends one wave of monsters after the other, and says how it goes. What it changes are the
    /// texts inside of its object.
    pub struct Siege {
        /// The waves. The game is won when nothing is left of the last one.
        waves: Vec<Wave> = vec![],
        /// Where monsters come from.
        gates: Vec<Vec3> = vec![Vec3::ZERO],
        wave: usize,
        /// How many of this wave have come.
        came: i32,
        /// Counts on until the next one comes.
        clock: f32,
        slain: u32,
        is_over: bool,
    }
}

impl Siege {
    fn count(&mut self, me: &mut Me, _: &Slain) {
        self.slain += 1;
        write(me, "Slain", format!("{} slain", self.slain));
    }

    fn lose(&mut self, me: &mut Me, _: &Fallen) {
        self.end(me, "They were too many");
    }

    fn end(&mut self, me: &mut Me, title: &str) {
        if self.is_over {
            return;
        }
        self.is_over = true;
        let best = me.saved("siege best").unwrap_or(0).max(self.slain);
        me.save("siege best", &best);
        write(me, "Title", title.into());
        write(me, "Result", format!("{} slain, best {best}", self.slain));
        me.set_game_speed(0.0);
        if let Some(end) = me.child("End") {
            me.other(end).show();
        }
        if let Some(again) = me.child("Again") {
            me.other(again).focus();
        }
    }
}

fn write(me: &mut Me, name: &str, text: String) {
    if let Some(label) = me.child(name) {
        me.other(label).write(text);
    }
}

impl Script for Siege {
    fn start(&mut self, me: &mut Me) {
        me.listen(Self::count);
        me.listen(Self::lose);
        me.play_music("sounds/night.wav");
    }

    fn fixed_update(&mut self, me: &mut Me) {
        if self.is_over {
            return;
        }
        let Some(wave) = self.waves.get(self.wave) else {
            if me.all::<Monster>().is_empty() {
                me.play_sound(Sound::new("sounds/won.wav").everywhere());
                self.end(me, "The wall holds");
            }
            return;
        };
        if self.came == 0 && self.clock == 0.0 {
            // Before the first one comes.
            self.clock = -wave.pause;
            let text = format!("Wave {} of {}", self.wave + 1, self.waves.len());
            write(me, "Wave", text);
        }
        self.clock += me.delta();
        while self.clock * wave.flow >= self.came as f32 && self.came < wave.count {
            let gate = self.gates[self.came as usize % self.gates.len()];
            let aside = me.random_way().with_y(0.0) * 1.5;
            me.spawn_pattern(&wave.monster, gate + aside);
            self.came += 1;
        }
        if self.came >= wave.count {
            self.wave += 1;
            (self.came, self.clock) = (0, 0.0);
        }
    }

    fn on_click(&mut self, me: &mut Me, button: Entity) {
        if me.other(button).name() == "Again" {
            me.restart_scene();
        }
    }
}
