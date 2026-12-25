use astra_engine_client::prelude::*;
use std::ops::RangeInclusive;

script! {
    /// Goes up and down in a way that can be chosen, and changes its colour and size with it.
    pub struct Mover {
        /// How it goes.
        way: Ease = Ease::Gentle,
        /// How far up.
        #[unit("m")]
        height: f32 = 3.0,
        /// How long it takes.
        #[range(0.1..=20.0)]
        #[unit("s")]
        time: f32 = 1.2,
        /// How long it rests, any time between these.
        #[range(0.0..=20.0)]
        #[unit("s")]
        pause: RangeInclusive<f32> = 0.5..=0.9,
        /// Its colours from the bottom to the top.
        colors: Gradient = Gradient::new(&[
            (0.0, Hue::hex(0x2B5C8A)),
            (0.6, Hue::hex(0xE0A030)),
            (1.0, Hue::hex(0xD8402A)),
        ]),
        /// How large it is, from the bottom to the top.
        size: Curve = Curve::new(&[(0.0, 1.0), (0.5, 0.6), (1.0, 1.2)]),
        #[saved]
        bottom: Option<Vec3>,
        #[saved]
        is_up: bool,
    }
}

impl Mover {
    fn show(&self, me: &mut Me, part: f32) {
        let bottom = self.bottom.unwrap_or(me.position());
        me.set_position(bottom + Vec3::Y * self.height * part);
        me.set_scale(Vec3::splat(self.size.at(part)));
        me.set("shape", "color", self.colors.at(part));
    }
}

impl Script for Mover {
    fn start(&mut self, me: &mut Me) {
        // A saved game may have it at the top.
        self.bottom.get_or_insert(me.position());
        self.show(me, f32::from(u8::from(self.is_up)));
        me.steps(|it: Steps<Self>| async move {
            loop {
                let pause = it.act(|m, me| me.random_in(m.pause.clone())).await;
                it.wait(pause).await;
                let time = it.act(|m, _| m.time).await;
                it.over(time, |m, me, part| {
                    let part = m.way.at(part);
                    m.show(me, if m.is_up { 1.0 - part } else { part });
                })
                .await;
                it.act(|m, _| m.is_up = !m.is_up).await;
            }
        });
    }
}
