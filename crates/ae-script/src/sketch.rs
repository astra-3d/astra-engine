//! Lines that scripts draw to see what they think.

use std::sync::{Mutex, PoisonError};

use ae_app::{App, FixedUpdate, TickTime, Update};
use ae_ecs::prelude::*;
use ae_world::Position;
use ae_world::glam::{Quat, Vec3};

use crate::run::Rings;
use crate::{Hue, Me, One};

/// More would only be a mistake, such as a line in every frame that never goes.
const MOST: usize = 50_000;
/// How many lines make a circle.
const ROUND: u8 = 24;

/// A line in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SketchLine {
    /// Its two ends.
    pub ends: [Position; 2],
    /// Its colour.
    pub color: Hue,
}

/// When a line goes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Until {
    /// With the next frame.
    Frame,
    /// Before this tick.
    Tick(u64),
}

/// The lines that scripts have drawn. It is only there if somebody shows them, as the editor
/// does. In a finished game nobody does, and drawing costs next to nothing.
#[derive(Resource, Debug, Default)]
pub struct Sketch {
    // Scripts of a crowd draw at the same time.
    lines: Mutex<Vec<(SketchLine, Until)>>,
    /// What is selected, for scripts that draw more on that. Whoever shows the lines sets it.
    pub selected: Vec<Entity>,
}

impl Sketch {
    /// All lines of this moment.
    pub fn lines(&self) -> Vec<SketchLine> {
        let lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        lines.iter().map(|(line, _)| *line).collect()
    }

    /// Takes all lines away.
    pub(crate) fn wipe(&mut self) {
        self.keep(|_| false);
    }

    fn keep(&mut self, is_kept: impl Fn(Until) -> bool) {
        let lines = self.lines.get_mut().unwrap_or_else(PoisonError::into_inner);
        lines.retain(|(_, until)| is_kept(*until));
    }

    fn add(&self, new: impl IntoIterator<Item = (SketchLine, Until)>) {
        let mut lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        let room = MOST.saturating_sub(lines.len());
        let new = new.into_iter().filter(|(line, _)| {
            let [a, b] = line.ends;
            a.local.is_finite() && b.local.is_finite()
        });
        lines.extend(new.take(room));
    }
}

fn until(world: &World, seconds: f32, is_tick: bool) -> Until {
    let time = world.resource::<TickTime>();
    let ticks = (seconds.max(0.0) / time.delta.as_secs_f32()).ceil() as u64;
    if ticks == 0 && !is_tick {
        Until::Frame
    } else {
        Until::Tick(time.tick + ticks.max(1))
    }
}

/// Draws lines between places, if somebody shows them. For gems that show what they do.
pub fn sketch(
    world: &World,
    lines: impl IntoIterator<Item = [Position; 2]>,
    color: Hue,
    seconds: f32,
    is_tick: bool,
) {
    let Some(sketch) = world.get_resource::<Sketch>() else {
        return;
    };
    let until = until(world, seconds, is_tick);
    let line = |ends| (SketchLine { ends, color }, until);
    sketch.add(lines.into_iter().map(line));
}

/// Three circles that look like a ball.
fn ball(middle: Position, radius: f32) -> impl Iterator<Item = [Position; 2]> {
    let axes = [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)];
    axes.into_iter().flat_map(move |(a, b)| {
        let at = move |i: u8| {
            let (sin, cos) = (f32::from(i) / f32::from(ROUND) * std::f32::consts::TAU).sin_cos();
            middle + (a * cos + b * sin) * radius
        };
        (0..ROUND).map(move |i| [at(i), at(i + 1)])
    })
}

/// The twelve edges of a box.
fn edges(middle: Vec3, turn: Quat, size: Vec3) -> impl Iterator<Item = [Position; 2]> {
    let corner = move |i: u8| {
        let side = |bit: u8| if i >> bit & 1 == 0 { -0.5 } else { 0.5 };
        at(middle + turn * (size * Vec3::new(side(0), side(1), side(2))))
    };
    let from = (0..8_u8).flat_map(|i| [1, 2, 4].map(|bit| (i, i | bit)));
    let from = from.filter(|(a, b)| a != b);
    from.map(move |(a, b)| [corner(a), corner(b)])
}

/// A line with a tip.
fn arrow(from: Vec3, to: Vec3) -> [[Position; 2]; 5] {
    let way = to - from;
    let back = to - way * 0.2;
    let (side, up) = way.try_normalize().map_or((Vec3::ZERO, Vec3::ZERO), |w| {
        let (side, up) = w.any_orthonormal_pair();
        (side * way.length() * 0.08, up * way.length() * 0.08)
    });
    let tip = [side, -side, up, -up].map(|s| [at(to), at(back + s)]);
    [[at(from), at(to)], tip[0], tip[1], tip[2], tip[3]]
}

fn at(place: Vec3) -> Position {
    Position::default() + place
}

impl Me<'_> {
    /// Whether it is selected in the editor, for lines that would be too many on all objects:
    /// `if me.is_selected()` in [`on_sketch`](crate::Script::on_sketch). Never in a game.
    pub fn is_selected(&self) -> bool {
        let sketch = self.peek().get_resource::<Sketch>();
        sketch.is_some_and(|s| s.selected.contains(&self.entity()))
    }

    /// Draws a line that the editor shows over the running game, for so many seconds, or only
    /// now with 0. To see what a script does; players never see it.
    pub fn draw_line(&self, from: Vec3, to: Vec3, color: Hue, seconds: f32) {
        let ends = [[at(from), at(to)]];
        sketch(self.peek(), ends, color, seconds, self.is_tick());
    }

    /// Draws a ball of lines, as [`draw_line`](Self::draw_line) does.
    pub fn draw_ball(&self, middle: Vec3, radius: f32, color: Hue, seconds: f32) {
        let lines = ball(at(middle), radius);
        sketch(self.peek(), lines, color, seconds, self.is_tick());
    }

    /// Draws the edges of a box with a middle, a turn and a size.
    pub fn draw_box(&self, middle: Vec3, turn: Quat, size: Vec3, color: Hue, seconds: f32) {
        let lines = edges(middle, turn, size);
        sketch(self.peek(), lines, color, seconds, self.is_tick());
    }

    /// Draws an arrow, such as for a speed.
    pub fn draw_arrow(&self, from: Vec3, to: Vec3, color: Hue, seconds: f32) {
        sketch(self.peek(), arrow(from, to), color, seconds, self.is_tick());
    }

    /// Draws lines from each place to the next, such as for a way.
    pub fn draw_path(&self, places: &[Vec3], color: Hue, seconds: f32) {
        let lines = places.windows(2).map(|p| [at(p[0]), at(p[1])]);
        sketch(self.peek(), lines, color, seconds, self.is_tick());
    }
}

impl One<'_> {
    /// Draws a line that the editor shows, as [`Me::draw_line`] does.
    pub fn draw_line(&self, from: Vec3, to: Vec3, color: Hue, seconds: f32) {
        sketch(self.peek(), [[at(from), at(to)]], color, seconds, true);
    }

    /// Draws a ball of lines, as [`Me::draw_ball`] does.
    pub fn draw_ball(&self, middle: Vec3, radius: f32, color: Hue, seconds: f32) {
        sketch(self.peek(), ball(at(middle), radius), color, seconds, true);
    }

    /// Draws the edges of a box with a middle, a turn and a size.
    pub fn draw_box(&self, middle: Vec3, turn: Quat, size: Vec3, color: Hue, seconds: f32) {
        let lines = edges(middle, turn, size);
        sketch(self.peek(), lines, color, seconds, true);
    }

    /// Draws an arrow, such as for a speed.
    pub fn draw_arrow(&self, from: Vec3, to: Vec3, color: Hue, seconds: f32) {
        sketch(self.peek(), arrow(from, to), color, seconds, true);
    }

    /// Draws lines from each place to the next, such as for a way.
    pub fn draw_path(&self, places: &[Vec3], color: Hue, seconds: f32) {
        let lines = places.windows(2).map(|p| [at(p[0]), at(p[1])]);
        sketch(self.peek(), lines, color, seconds, true);
    }
}

fn wipe_tick(sketch: Option<ResMut<Sketch>>, time: Res<TickTime>) {
    if let Some(mut sketch) = sketch {
        sketch.keep(|until| match until {
            Until::Frame => true,
            Until::Tick(tick) => tick > time.tick,
        });
    }
}

fn wipe_frame(sketch: Option<ResMut<Sketch>>) {
    if let Some(mut sketch) = sketch {
        sketch.keep(|until| until != Until::Frame);
    }
}

pub(crate) fn add(app: &mut App) {
    app.add_systems(FixedUpdate, wipe_tick.before(Rings))
        .add_systems(Update, wipe_frame.before(Rings));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_have_all_their_lines() {
        let all: Vec<_> = edges(Vec3::Y, Quat::IDENTITY, Vec3::new(1.0, 2.0, 3.0)).collect();
        assert_eq!(all.len(), 12);
        let long: f32 = all.iter().map(|[a, b]| (a.local - b.local).length()).sum();
        assert!((long - 24.0).abs() < 1e-4);
        assert!(
            arrow(Vec3::ONE, Vec3::ONE)
                .iter()
                .flatten()
                .all(|p| p.local.is_finite())
        );
    }
}
