use astra_engine_client::prelude::*;

script! {
    /// Can be pulled over the ground with the mouse. It needs a collider.
    pub struct Draggable {
        /// How far from its first place it can go.
        #[range(0.0..=100.0)]
        #[unit("m")]
        reach: f32 = 3.0,
        home: Vec3,
        /// From where it was taken to its middle.
        grip: Vec3,
    }
}

impl Draggable {
    /// Where the pointer is, at the height of the object.
    fn pointed(me: &mut Me) -> Option<Vec3> {
        let height = me.position().y;
        let (from, way) = me.pointer_ray()?;
        let from = from - Position::default();
        let far = (height - from.y) / way.y;
        // Not above the horizon.
        (far.is_finite() && far > 0.0).then(|| from + way * far)
    }
}

impl Script for Draggable {
    fn start(&mut self, me: &mut Me) {
        self.home = me.position();
    }

    fn on_mouse_down(&mut self, me: &mut Me) {
        if let Some(there) = Self::pointed(me) {
            self.grip = me.position() - there;
        }
    }

    fn on_mouse_drag(&mut self, me: &mut Me) {
        if let Some(there) = Self::pointed(me) {
            let way = there + self.grip - self.home;
            me.set_position(self.home + way.clamp_length_max(self.reach));
        }
    }

    fn on_sketch(&self, me: &Me) {
        // Before the game has started, it is still at its first place.
        let home = if self.home == Vec3::ZERO {
            me.position()
        } else {
            self.home
        };
        if me.is_selected() {
            me.draw_ball(home, self.reach, Hue::hex(0x4D_A3FF), 0.0);
        }
    }
}
