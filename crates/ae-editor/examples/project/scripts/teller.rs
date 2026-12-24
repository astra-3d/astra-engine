use ae_gem_film_client::{Cue, FilmEnded, Filmed};
use astra_engine_client::prelude::*;

script! {
    /// Looks after the film of its object: Space skips it, and R plays it again.
    pub struct Teller {
        /// The text that says which keys there are.
        says: Target = Target::NONE,
        /// Shines brighter once the two have met.
        fire: Target = Target::NONE,
    }
}

impl Teller {
    fn say(&self, me: &mut Me, text: &str) {
        if let Some(says) = me.target(self.says) {
            me.other(says).set("text", "text", text);
        }
    }

    /// The film has come to a mark.
    fn told(&mut self, me: &mut Me, cue: &Cue) {
        if let ("met", Some(fire)) = (cue.name.as_str(), me.target(self.fire)) {
            me.other(fire).set("light", "range", 14.0);
        }
    }

    fn over(&mut self, me: &mut Me, _: &FilmEnded) {
        self.say(me, "R plays it again");
    }
}

impl Script for Teller {
    fn start(&mut self, me: &mut Me) {
        me.listen(Self::told);
        me.listen(Self::over);
        self.say(me, "Space skips the film");
    }

    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::Space) {
            me.skip_film();
        }
        if me.key_pressed(KeyCode::KeyR) && me.start_film() {
            self.say(me, "Space skips the film");
        }
    }
}
