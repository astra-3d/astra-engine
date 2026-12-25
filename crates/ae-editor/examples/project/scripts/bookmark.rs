use astra_engine_client::prelude::*;

script! {
    /// Saves the whole game with F5, and goes back to that with F9.
    pub struct Bookmark {}
}

impl Script for Bookmark {
    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::F5) {
            me.save_game("Bookmark", "");
        }
        if me.key_pressed(KeyCode::F9) {
            me.load_game("Bookmark");
        }
    }
}
