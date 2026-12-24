use ae_gem_animation_client::Animated;
use astra_engine_client::prelude::*;

/// Shapes of the face, and how much of each is seen.
type Look = &'static [(&'static str, f32)];

const LOOKS: [Look; 5] = [
    &[],
    &[
        ("mouthSmile", 0.8),
        ("cheekSquint", 0.6),
        ("eyeSquint", 0.3),
    ],
    &[("browDown", 0.9), ("noseSneer", 0.6), ("mouthFrown", 0.5)],
    &[("browInnerUp", 0.9), ("eyeWide", 0.8), ("jawOpen", 0.45)],
    &[
        ("browInnerUp", 0.8),
        ("mouthFrown", 0.8),
        ("eyeBlink", 0.35),
    ],
];

script! {
    /// Shows a feeling: calm, glad, angry, surprised or sad. 1 to 5 choose one, and T talks.
    pub struct Mood {
        /// How long it shows one, if nobody chooses.
        #[range(0.5..=60.0)]
        #[unit("s")]
        lasts: f32 = 2.5,
        now: u32,
        since: f32,
        talks: f32,
    }
}

impl Mood {
    fn show(&mut self, me: &mut Me, look: u32) {
        me.free_shape("", 0.35);
        for (shape, much) in LOOKS[look as usize] {
            me.set_shape(shape, *much, 0.35);
        }
        (self.now, self.since) = (look, 0.0);
    }
}

impl Script for Mood {
    fn update(&mut self, me: &mut Me) {
        let keys = [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
        ];
        self.since += me.delta();
        if let Some(i) = keys.into_iter().position(|key| me.key_pressed(key)) {
            self.show(me, i as u32);
            // Whoever chooses wants to look at it.
            self.since = -6.0;
        } else if self.since > self.lasts {
            self.show(me, (self.now + 1) % LOOKS.len() as u32);
        }
        if me.key_pressed(KeyCode::KeyT) {
            self.talks = 2.5;
        }
        if self.talks > 0.0 {
            self.talks -= me.delta();
            let sound = (self.talks * 17.0).sin() * (self.talks * 7.3).sin();
            let open = if self.talks > 0.0 {
                sound.abs() * 0.4
            } else {
                0.0
            };
            me.set_shape("jawOpen", open, 0.05);
        }
    }
}
