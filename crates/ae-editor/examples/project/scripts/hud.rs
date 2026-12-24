use super::coin::{Coin, Found};
use super::goal::Won;
use ae_gem_audio_client::{Audible, Mix, Sound};
use ae_gem_ui_client::Interface;
use astra_engine_client::prelude::*;

script! {
    /// Shows how many coins were found and how long it took, and has the menu of the game. What
    /// it changes are the texts and buttons inside of its object.
    pub struct Hud {
        found: usize,
        all: usize,
        seconds: f32,
        is_over: bool,
    }
}

impl Hud {
    fn count(&mut self, me: &mut Me, _: &Found) {
        self.found += 1;
        self.tell(me);
    }

    fn tell(&self, me: &mut Me) {
        let text = if self.found == self.all {
            "The gate is open".into()
        } else {
            format!("Coins {} / {}", self.found, self.all)
        };
        write(me, "Counter", text);
    }

    fn win(&mut self, me: &mut Me, _: &Won) {
        if self.is_over {
            return;
        }
        self.is_over = true;
        me.play_sound(
            Sound::new("sounds/won.wav")
                .everywhere()
                .mix(Mix::Interface),
        );
        let best: Option<f32> = me.saved("hunt best");
        let is_best = best.is_none_or(|best| self.seconds < best);
        if is_best {
            me.save("hunt best", &self.seconds);
        }
        write(me, "Time", format!("{:.1} seconds", self.seconds));
        write(
            me,
            "Record",
            match best {
                _ if is_best => "That is the best so far!".into(),
                best => format!("The best is {:.1} seconds", best.unwrap_or_default()),
            },
        );
        me.set_game_speed(0.0);
        open(me, "End", "Again");
    }

    fn pause(&mut self, me: &mut Me, pause: bool) {
        me.set_game_speed(if pause { 0.0 } else { 1.0 });
        if pause {
            open(me, "Menu", "Go on");
        } else if let Some(menu) = me.child("Menu") {
            me.other(menu).hide();
        }
    }
}

fn write(me: &mut Me, name: &str, text: String) {
    if let Some(label) = me.child(name) {
        me.other(label).write(text);
    }
}

/// Shows a menu, and lets the arrow keys begin at a button.
fn open(me: &mut Me, menu: &str, button: &str) {
    if let Some(menu) = me.child(menu) {
        me.other(menu).show();
    }
    if let Some(button) = me.child(button) {
        me.other(button).focus();
    }
}

impl Script for Hud {
    fn start(&mut self, me: &mut Me) {
        self.all = me.all::<Coin>().len();
        me.listen(Self::count);
        me.listen(Self::win);
        self.tell(me);
        for menu in ["Menu", "End"] {
            if let Some(menu) = me.child(menu) {
                me.other(menu).hide();
            }
        }
        if let Some(best) = me.saved::<f32>("hunt best") {
            write(me, "Best", format!("Best {best:.1}"));
        }
        let music = me.saved("music").unwrap_or(0.6);
        me.set_volume(Mix::Music, music);
        if let Some(slider) = me.child("Music") {
            me.other(slider).set_value(music);
        }
        me.play_music("sounds/night.wav");
    }

    fn update(&mut self, me: &mut Me) {
        self.seconds += me.delta();
        write(me, "Clock", format!("{:.1}", self.seconds));
        if !self.is_over && (me.key_pressed(KeyCode::Escape) || me.key_pressed(KeyCode::KeyP)) {
            let is_paused = me.game_speed() == 0.0;
            self.pause(me, !is_paused);
        }
    }

    fn on_click(&mut self, me: &mut Me, button: Entity) {
        me.play_sound(
            Sound::new("sounds/click.wav")
                .everywhere()
                .mix(Mix::Interface),
        );
        match me.other(button).name() {
            "Go on" => self.pause(me, false),
            "Begin again" | "Again" => me.restart_scene(),
            "Quit" => me.quit(),
            _ => {}
        }
    }

    fn on_change(&mut self, me: &mut Me, _: Entity, value: f32) {
        me.set_volume(Mix::Music, value);
        me.save("music", &value);
    }
}
