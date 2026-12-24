use super::defender::Fallen;
use super::monster::{Monster, Slain};
use ae_gem_ai::{Directs, Phase};
use ae_gem_ui_client::Interface;
use astra_engine_client::prelude::*;

script! {
    /// Sends as many monsters as the director on this object wants, from where nobody looks. What
    /// it does is in the texts inside of its object.
    pub struct Lair {
        /// What comes.
        monster: Pattern = Pattern::NONE,
        /// The nearest that one comes from.
        #[range(0.0..=40.0)]
        #[unit("m")]
        near: f32 = 11.0,
        /// The furthest.
        #[range(1.0..=40.0)]
        #[unit("m")]
        far: f32 = 28.0,
        slain: u32,
    }
}

fn write(me: &mut Me, name: &str, text: String) {
    if let Some(label) = me.child(name) {
        me.other(label).write(text);
    }
}

impl Lair {
    fn send(&mut self, me: &mut Me) {
        if me.room_for_more() > 0
            && let Some(place) = me.hidden_place(self.near, self.far)
        {
            let place = place - Position::default();
            me.spawn_pattern(&self.monster, place + Vec3::Y * 0.85);
        }
        let there = me.all::<Monster>().len();
        write(
            me,
            "There",
            format!("{there} monsters, {} slain", self.slain),
        );
    }
}

impl Script for Lair {
    fn start(&mut self, me: &mut Me) {
        me.every(0.35, Self::send);
        me.listen(|lair: &mut Self, _, _: &Slain| lair.slain += 1);
        me.listen(|_: &mut Self, me, phase: &Phase| {
            let text = match phase {
                Phase::Rise => "They are coming",
                Phase::Peak => "Hold out",
                Phase::Rest => "It is quiet",
            };
            write(me, "Now", text.into());
        });
        me.listen(|_: &mut Self, me, _: &Fallen| {
            write(me, "Now", "You have fallen".into());
            me.after(3.0, |_: &mut Self, me| me.restart_scene());
        });
    }
}
