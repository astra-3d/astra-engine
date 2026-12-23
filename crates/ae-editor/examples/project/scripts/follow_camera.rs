use astra_engine_client::prelude::*;

script! {
    /// Stays as far from another object as it is at the start, and moves after it gently.
    pub struct FollowCamera {
        /// What it follows.
        whom: Target = Target::NONE,
        /// How closely it follows. Small numbers are gentle.
        #[range(0.5..=50.0)]
        closeness: f32 = 6.0,
        way: Vec3,
    }
}

impl Script for FollowCamera {
    fn start(&mut self, me: &mut Me) {
        if let Some(whom) = me.target(self.whom) {
            self.way = me.position() - me.other(whom).position();
        }
    }

    fn late_update(&mut self, me: &mut Me) {
        let Some(whom) = me.target(self.whom) else {
            return;
        };
        let goal = me.other(whom).position() + self.way;
        // The same at any number of frames in a second.
        let part = 1.0 - (-self.closeness * me.delta()).exp();
        let new = me.position().lerp(goal, part);
        me.set_position(new);
    }
}
