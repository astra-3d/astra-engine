//! Who does which movement.

use std::sync::Arc;

use astra_engine::prelude::*;

use crate::{Motions, Spot};

/// The seconds of the game after the last tick.
pub fn seconds(time: &TickTime) -> f64 {
    time.tick as f64 * time.delta.as_secs_f64()
}

/// What an entity goes back to.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Usual {
    motion: usize,
    speed: f32,
}

/// One that stands still goes on so slowly that nobody sees it, and so keeps its place.
fn moving(speed: f32) -> f32 {
    if speed.abs() < 1e-4 { 1e-4 } else { speed }
}

/// The movement of an entity.
#[derive(Component, Clone, Debug)]
pub struct Animator {
    motions: Arc<Motions>,
    motion: usize,
    /// When it was at its beginning, in seconds of the game.
    start: f64,
    speed: f32,
    is_loop: bool,
    fade: f32,
    /// When it began to fade in.
    changed: f64,
    usual: Option<Usual>,
}

impl Animator {
    /// Does the first movement of a file again and again, from `now` on, in [`seconds`].
    pub fn new(motions: Arc<Motions>, now: f64) -> Self {
        Self {
            motions,
            motion: 0,
            start: now,
            speed: 1.0,
            is_loop: true,
            fade: 0.0,
            changed: now,
            usual: None,
        }
    }

    /// Its skeleton and all that it can do.
    pub fn motions(&self) -> &Arc<Motions> {
        &self.motions
    }

    /// The number of the movement that it does.
    pub fn motion(&self) -> usize {
        self.motion
    }

    /// How fast the movement is. 1 is as in the file, and less than 0 is backwards.
    pub fn speed(&self) -> f32 {
        self.speed
    }

    /// Whether the movement begins again at its end.
    pub fn is_loop(&self) -> bool {
        self.is_loop
    }

    /// When the movement began, in [`seconds`].
    pub fn start(&self) -> f64 {
        self.start
    }

    /// Since when it goes over to this movement, and how many seconds that takes.
    pub fn fade(&self) -> (f64, f32) {
        (self.changed, self.fade)
    }

    fn length(&self, motion: usize) -> f64 {
        let motion = self.motions.all.get(motion);
        motion.map_or(0.0, |m| f64::from(m.length))
    }

    /// Does a movement again and again. `fade` is how many seconds it takes to go over to it.
    /// Nothing happens if it does that already.
    pub fn repeat(&mut self, motion: usize, now: f64, speed: f32, fade: f32) {
        if self.is_loop && self.motion == motion {
            self.set_speed(speed, now);
            return;
        }
        self.begin(motion, now, speed, fade);
        self.is_loop = true;
        self.usual = None;
    }

    /// Does a movement once, and then what it did before.
    pub fn once(&mut self, motion: usize, now: f64, speed: f32, fade: f32) {
        let usual = Usual {
            motion: self.motion,
            speed: self.speed,
        };
        self.usual = self.usual.or(self.is_loop.then_some(usual));
        self.begin(motion, now, speed, fade);
        self.is_loop = false;
    }

    pub(crate) fn begin(&mut self, motion: usize, now: f64, speed: f32, fade: f32) {
        self.motion = motion.min(self.motions.all.len().saturating_sub(1));
        self.speed = moving(if speed.is_finite() { speed } else { 1.0 });
        self.start = now;
        self.changed = now;
        self.fade = fade.max(0.0);
    }

    /// Like [`repeat`](Self::repeat), but the feet stay in step: it goes on at the same part of
    /// the new movement.
    pub fn go_over(&mut self, motion: usize, now: f64, speed: f32, fade: f32) {
        let part = self.part(now);
        self.repeat(motion, now, speed, fade);
        self.start = now - part * self.length(self.motion) / f64::from(self.speed.abs().max(1e-3));
    }

    /// Sets when the movement began, in [`seconds`], so that many who begin together do not all
    /// move as one.
    pub fn begin_at(&mut self, start: f64) {
        self.start = start;
    }

    /// Changes how fast the movement is, from the part at which it is now.
    pub fn set_speed(&mut self, speed: f32, now: f64) {
        let speed = moving(speed);
        if speed == self.speed || !speed.is_finite() {
            return;
        }
        let done = (now - self.start) * f64::from(self.speed.abs());
        self.speed = speed;
        self.start = now - done / f64::from(speed.abs());
    }

    /// How much of the movement is done, from 0 to 1.
    pub fn part(&self, now: f64) -> f64 {
        let length = self.length(self.motion);
        if length <= 0.0 {
            return 0.0;
        }
        let done = (now - self.start).max(0.0) * f64::from(self.speed.abs()) / length;
        let done = if self.is_loop {
            done.fract()
        } else {
            done.min(1.0)
        };
        if self.speed < 0.0 { 1.0 - done } else { done }
    }

    /// How many seconds are left of a movement that is done once. None for one that repeats.
    pub fn left(&self, now: f64) -> Option<f64> {
        let length = self.length(self.motion) / f64::from(self.speed.abs().max(1e-6));
        (!self.is_loop).then(|| (self.start + length - now).max(0.0))
    }

    /// The places of all joints at a time, seen from the model, without the short time in which
    /// it goes over from the movement before. `into` is emptied first.
    pub fn pose(&self, now: f64, into: &mut Vec<Spot>) {
        self.motions
            .sample(self.motion, self.part(now) as f32, into);
        self.motions.stand(into);
    }
}

/// Lets those go back who did something once.
pub(crate) fn finish(time: Res<TickTime>, mut all: Query<&mut Animator>) {
    let now = seconds(&time);
    for mut animator in &mut all {
        let Some(usual) = animator.usual else {
            continue;
        };
        // It begins to go back a little before the end, so that nobody freezes there.
        if animator.left(now).is_some_and(|left| left <= 0.2) {
            animator.repeat(usual.motion, now, usual.speed, 0.2);
        }
    }
}
