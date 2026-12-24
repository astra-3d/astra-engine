//! Faces: shapes that blend, such as a smile, by movements, by graphs, by scripts, and eyes that
//! blink by themselves.

use std::sync::Arc;

use astra_engine::prelude::*;

use crate::figure::Fade;
use crate::{Animator, Figure, Motions, seconds};

/// A change that is smaller than this is not seen.
const NEAR: f32 = 0.002;

/// How much of a shape is seen in the course of a movement.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Curve {
    /// How much of the movement is done, from 0 to 1, and the value there. It goes straight from
    /// one to the next.
    keys: Vec<[f32; 2]>,
}

impl Curve {
    /// A curve through values at even distances, with as few keys as it needs.
    pub fn new(values: &[f32]) -> Self {
        let last = values.len().saturating_sub(1);
        let key = |i: usize| {
            let value = if values[i].is_finite() {
                values[i]
            } else {
                0.0
            };
            [i as f32 / last.max(1) as f32, value]
        };
        let mut keys = Vec::new();
        if values.is_empty() {
            return Self { keys };
        }
        keys.push(key(0));
        // Each piece is cut where it is furthest from a straight line.
        let mut open = vec![(0, last)];
        while let Some((from, to)) = open.pop() {
            let ([a, low], [b, high]) = (key(from), key(to));
            let gap = |i: usize| {
                let [at, value] = key(i);
                (low + (high - low) * (at - a) / (b - a) - value).abs()
            };
            let worst = (from + 1..to).max_by(|x, y| gap(*x).total_cmp(&gap(*y)));
            match worst.filter(|w| gap(*w) > NEAR) {
                Some(worst) => open.extend([(worst, to), (from, worst)]),
                None if to > from => keys.push(key(to)),
                None => {}
            }
        }
        Self { keys }
    }

    /// The value at a part of the movement, from 0 to 1.
    pub fn at(&self, part: f32) -> f32 {
        let next = self.keys.partition_point(|k| k[0] <= part);
        let last = self.keys.len().saturating_sub(1);
        let (Some(from), Some(to)) = (
            self.keys.get(next.saturating_sub(1)),
            self.keys.get(next.min(last)),
        ) else {
            return 0.0;
        };
        let gap = to[0] - from[0];
        if gap <= 0.0 {
            return from[1];
        }
        from[1] + (to[1] - from[1]) * ((part - from[0]) / gap).clamp(0.0, 1.0)
    }

    /// How many bytes it needs.
    pub fn bytes(&self) -> usize {
        size_of_val(&*self.keys)
    }
}

/// What a script wants of a shape.
#[derive(Clone, Copy, Debug)]
struct Own {
    shape: usize,
    value: f32,
    /// None if the movement is to have it back.
    goal: Option<f32>,
    /// How much this counts, and not the movement.
    much: f32,
    left: f32,
}

/// When eyes blink.
#[derive(Clone, Copy, Debug)]
struct Blinks {
    eyes: [Option<usize>; 2],
    /// Seconds until the next time. Less than 0 while they are closed.
    next: f32,
    chance: u32,
}

/// How many seconds it takes to close the eyes, and to open them again.
const CLOSES: [f32; 2] = [0.07, 0.13];

impl Blinks {
    fn step(&mut self, tick: f32) -> f32 {
        self.next -= tick;
        let since = -self.next;
        if since <= 0.0 {
            return 0.0;
        }
        let [close, open] = CLOSES;
        if since < close {
            return since / close;
        }
        if since < close + open {
            return 1.0 - (since - close) / open;
        }
        self.chance = self
            .chance
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        let part = (self.chance >> 16) as f32 / 65_536.0;
        // Mostly some seconds, and now and then twice.
        self.next = if part < 0.12 { 0.12 } else { 1.5 + part * 4.5 };
        0.0
    }
}

/// The shapes of an entity with an [`Animator`] whose model has some.
///
/// First comes what its movements say, then what was [set](Self::set), and then the eyes blink.
/// It is worked out after each tick, and only while somebody is near enough to see it.
#[derive(Component, Clone, Debug)]
pub struct Face {
    motions: Arc<Motions>,
    /// After the last two ticks.
    weights: [Vec<f32>; 2],
    own: Vec<Own>,
    blinks: Option<Blinks>,
    /// What was seen when it began to do something else.
    from: Vec<f32>,
    fade: Fade,
    does: u64,
    is_watched: bool,
    is_stale: bool,
    held: Option<Vec<f32>>,
}

impl Face {
    /// The face of a model, at rest.
    pub fn new(motions: Arc<Motions>) -> Self {
        let none = vec![0.0; motions.shapes.len()];
        Self {
            weights: [none.clone(), none.clone()],
            from: none,
            own: Vec::new(),
            blinks: None,
            fade: Fade::default(),
            does: 0,
            is_watched: true,
            is_stale: true,
            held: None,
            motions,
        }
    }

    /// Lets the eyes blink by themselves, or no longer. `chance` is another number for everybody,
    /// so that not all blink at once. False if it has no shapes that close the eyes.
    pub fn set_blinks(&mut self, chance: Option<u32>) -> bool {
        let find = |names: &[&str]| {
            let mut all = names.iter().flat_map(|name| self.motions.shape(name));
            all.next()
        };
        let left = find(&["eyeBlinkLeft", "blinkLeft", "eyesClosed", "blink"]);
        let right = find(&["eyeBlinkRight", "blinkRight"]).filter(|r| Some(*r) != left);
        self.blinks = chance.map(|chance| Blinks {
            eyes: [left, right],
            next: (chance % 509) as f32 / 100.0,
            chance: chance.wrapping_mul(2_654_435_761),
        });
        left.is_some()
    }

    /// Shows so much of a shape, from 0 to 1, whatever the movements say. It goes there in some
    /// seconds. [`Motions::shape`] says which names are the same. False if there is none.
    pub fn set(&mut self, name: &str, value: f32, seconds: f32) -> bool {
        let shapes = self.motions.shape(name);
        for &shape in &shapes {
            self.put(shape, value, seconds);
        }
        !shapes.is_empty()
    }

    /// The same for one of [`Motions::shapes`].
    pub(crate) fn put(&mut self, shape: usize, value: f32, seconds: f32) {
        if value.is_finite() && shape < self.weights[1].len() {
            let now = self.weights[1][shape];
            let known = self.own.iter().position(|o| o.shape == shape);
            let place = known.unwrap_or_else(|| {
                self.own.push(Own {
                    shape,
                    value: now,
                    goal: None,
                    much: 1.0,
                    left: 0.0,
                });
                self.own.len() - 1
            });
            let own = &mut self.own[place];
            if own.much < 1.0 {
                (own.value, own.much) = (now, 1.0);
            }
            own.goal = Some(value.clamp(-1.0, 2.0));
            own.left = seconds.max(0.0);
        }
    }

    /// Gives a shape back to the movements, in some seconds. All of them, if the name is empty.
    pub fn free(&mut self, name: &str, seconds: f32) {
        let shapes = self.motions.shape(name);
        for own in &mut self.own {
            if name.is_empty() || shapes.contains(&own.shape) {
                (own.goal, own.left) = (None, seconds.max(0.0));
            }
        }
    }

    /// Shows so much of each of [`Motions::shapes`] and nothing else, until it is called with
    /// None. That is for tools in which a face is made.
    pub fn hold(&mut self, weights: Option<&[f32]>) {
        self.held = weights
            .filter(|w| w.len() == self.motions.shapes.len())
            .map(<[f32]>::to_vec);
    }

    /// How much of a shape is seen. None if there is none with this name.
    pub fn get(&self, name: &str) -> Option<f32> {
        let shape = *self.motions.shape(name).first()?;
        Some(self.weights[1][shape])
    }

    /// How much of each of [`Motions::shapes`] was seen after the last two ticks.
    pub fn weights(&self) -> [&[f32]; 2] {
        self.weights.each_ref().map(Vec::as_slice)
    }

    /// The names of its shapes, with the movements.
    pub fn motions(&self) -> &Arc<Motions> {
        &self.motions
    }

    /// Whether it is worked out.
    pub fn is_watched(&self) -> bool {
        self.is_watched
    }

    /// Says whether anybody is near enough to see the face. A server never is.
    pub fn set_watched(&mut self, is_watched: bool) {
        self.is_watched = is_watched;
    }

    fn step(&mut self, animator: &Animator, figure: Option<&Figure>, now: f64, tick: f32) {
        if let Some(held) = &self.held {
            for weights in &mut self.weights {
                weights.copy_from_slice(held);
            }
            return;
        }
        for own in &mut self.own {
            let part = if own.left <= tick {
                1.0
            } else {
                tick / own.left
            };
            own.left -= tick;
            match own.goal {
                Some(goal) => own.value += (goal - own.value) * part,
                None => own.much -= own.much * part,
            }
        }
        self.own.retain(|own| own.much > 0.0);
        let closed = self.blinks.as_mut().map_or(0.0, |b| b.step(tick));
        if !self.is_watched {
            self.is_stale = true;
            return;
        }
        self.weights.swap(0, 1);
        let [before, weights] = &mut self.weights;
        weights.fill(0.0);
        let figure = figure.filter(|f| f.plan().motions().shapes.len() == weights.len());
        let has_graph = figure.is_some_and(|f| !f.plan().is_empty());
        let (mut does, mut fade) = (0, 0.0);
        if !has_graph && let Some(motion) = animator.motions().all.get(animator.motion()) {
            let part = animator.part(now) as f32;
            for (shape, curve) in &motion.shapes {
                weights[*shape] = curve.at(part);
            }
            let (changed, seconds) = animator.fade();
            (does, fade) = (changed.to_bits(), seconds);
        }
        if let Some(figure) = figure {
            let (state, seconds) = figure.shapes(weights);
            if has_graph {
                (does, fade) = (state, seconds);
            }
        }
        if does != self.does && !self.is_stale {
            self.from.copy_from_slice(before);
            self.fade = Fade::new(fade);
        }
        self.does = does;
        if self.fade.left > 0.0 {
            self.fade.left -= tick;
            let done = self.fade.done();
            for (weight, from) in weights.iter_mut().zip(&self.from) {
                *weight = from + (*weight - from) * done;
            }
        }
        for own in &self.own {
            let weight = &mut weights[own.shape];
            *weight += (own.value - *weight) * own.much;
        }
        if closed > 0.0 {
            let eyes = self.blinks.iter().flat_map(|b| b.eyes).flatten();
            for eye in eyes {
                weights[eye] = weights[eye].max(closed);
            }
        }
        if std::mem::take(&mut self.is_stale) {
            before.copy_from_slice(weights);
        }
    }
}

/// From so many on, the cores share the work.
const MANY: usize = 64;

type Faces<'a> = (&'a mut Face, &'a Animator, Option<&'a Figure>);

pub(crate) fn step(time: Res<TickTime>, mut all: Query<Faces<'_>>) {
    let (now, tick) = (seconds(&time), time.delta.as_secs_f32());
    if tick <= 0.0 {
        return;
    }
    let step = |(mut face, animator, figure): (Mut<'_, Face>, &Animator, Option<&Figure>)| {
        face.step(animator, figure, now, tick);
    };
    if all.iter().len() < MANY {
        all.iter_mut().for_each(step);
    } else {
        all.par_iter_mut().for_each(step);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_has_as_few_keys_as_it_needs() {
        let values: Vec<f32> = (0..=100).map(|i| (i as f32 / 50.0 - 1.0).abs()).collect();
        let curve = Curve::new(&values);
        assert_eq!(curve.keys, [[0.0, 1.0], [0.5, 0.0], [1.0, 1.0]]);
        assert!((curve.at(0.25) - 0.5).abs() < 1e-6);
        assert_eq!((curve.at(-1.0), curve.at(2.0)), (1.0, 1.0));
        assert_eq!(Curve::new(&[0.5]).at(0.3), 0.5);
        assert_eq!(Curve::default().at(0.3), 0.0);
    }

    #[test]
    fn eyes_blink_some_times_in_a_minute() {
        let mut blinks = Blinks {
            eyes: [None; 2],
            next: 1.0,
            chance: 7,
        };
        let all: Vec<f32> = (0..3600).map(|_| blinks.step(1.0 / 60.0)).collect();
        let times = all.windows(2).filter(|w| w[0] == 0.0 && w[1] > 0.0).count();
        assert!((10..40).contains(&times), "{times}");
        assert!(all.iter().any(|v| *v > 0.8));
    }
}
