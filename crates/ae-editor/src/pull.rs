//! Handles that move and turn something in a picture of a scene, for panels.

use std::f32::consts::TAU;

use crate::lens::{LONG, Lens, far};
use crate::look;
use astra::render::Border;
use astra::ui::PaintCx;
use astra::{Color, Point, Rect, Vec2};
use astra_engine_client::math::Quat;
use astra_engine_client::prelude::Vec3;

/// How near the pointer has to be to a handle, in pixels.
const NEAR: f32 = 8.;
/// Pieces of a ring.
const ROUND: u8 = 48;
/// The steps in which one can turn.
const STEP: f32 = TAU / 24.;

/// Arrows or rings around a place of a scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handles {
    /// Rings that turn, or arrows that move.
    pub turns: bool,
    /// Where they are.
    pub at: Vec3,
    /// Along what they go.
    pub axes: [Vec3; 3],
}

/// One of the [`Handles`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    /// An arrow or a ring.
    Axis(usize),
    /// The square in the middle, which moves along the picture.
    Free,
}

/// A handle that is pulled.
#[derive(Clone, Debug)]
pub struct Pull {
    /// Which one.
    pub grip: Grip,
    turns: bool,
    from: Point,
    last: Point,
    /// Metres along two ways, for a pixel.
    by: [(Vec3, Vec2); 2],
    /// For rings: the middle, 1 or -1 for the way round, and how far it went.
    ring: (Point, f32, f32),
}

/// What pulling has done since its beginning.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pulled {
    /// It went so many metres.
    Moved(Vec3),
    /// It went around one of the axes, by radians.
    Turned(usize, f32),
}

impl Pulled {
    /// The turn around axes, which are those of the [`Handles`] or others.
    pub fn turn(self, axes: [Vec3; 3]) -> Option<Quat> {
        match self {
            Self::Moved(_) => None,
            Self::Turned(i, angle) => Some(Quat::from_axis_angle(axes[i], angle)),
        }
    }
}

fn distance(a: Point, b: Point) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

impl Handles {
    fn line(&self, lens: Lens, axis: Vec3) -> Option<Vec<Point>> {
        let reach = lens.reach(self.at) * 0.8;
        let points: Vec<Vec3> = if self.turns {
            let side = axis.any_orthonormal_vector();
            let other = axis.cross(side);
            let point = |i: u8| {
                let (s, c) = (f32::from(i) / f32::from(ROUND) * TAU).sin_cos();
                self.at + (side * c + other * s) * reach * 0.75
            };
            (0..=ROUND).map(point).collect()
        } else {
            vec![self.at, self.at + axis * reach]
        };
        points.into_iter().map(|p| lens.at(p)).collect()
    }

    /// The handle under the pointer.
    pub fn under(&self, lens: Lens, p: Point) -> Option<Grip> {
        if !self.turns && lens.at(self.at).is_some_and(|m| distance(m, p) < NEAR) {
            return Some(Grip::Free);
        }
        let all = self.axes.into_iter().enumerate();
        let all = all.filter_map(|(i, axis)| Some((far(&self.line(lens, axis)?, p), i)));
        let near = all.min_by(|a, b| a.0.total_cmp(&b.0));
        near.filter(|(far, _)| *far < NEAR)
            .map(|(_, i)| Grip::Axis(i))
    }

    /// Takes hold of a handle.
    pub fn take(&self, lens: Lens, grip: Grip, p: Point) -> Option<Pull> {
        let at = self.at;
        let middle = lens.at(at)?;
        // How far something goes in the picture along a direction, turned round.
        let small = lens.reach(at) / LONG;
        let along = |way: Vec3| {
            let seen = lens.at(at + way * small * 20.)? - middle;
            let long = (seen.x * seen.x + seen.y * seen.y).max(20.);
            Some((way, seen * (small * 20. / long)))
        };
        let none = (Vec3::ZERO, Vec2::new(0., 0.));
        let (by, axis) = match grip {
            Grip::Axis(i) => ([along(self.axes[i]).unwrap_or(none), none], i),
            Grip::Free => {
                let [right, up, _] = lens.eye.axes();
                ([along(right)?, along(up)?], 0)
            }
        };
        let is_near = (at - lens.eye.position()).dot(self.axes[axis]) < 0.;
        Some(Pull {
            grip,
            turns: self.turns,
            from: p,
            last: p,
            by,
            ring: (middle, if is_near { -1. } else { 1. }, 0.),
        })
    }

    /// Draws them. The one that is held or under the pointer is white.
    pub fn paint(&self, cx: &mut PaintCx<'_>, lens: Lens, held: Option<Grip>) {
        for (i, color) in look::AXES.into_iter().enumerate() {
            let Some(line) = self.line(lens, self.axes[i]) else {
                continue;
            };
            let is_held = held == Some(Grip::Axis(i));
            let ink = if is_held { Color::WHITE } else { color };
            cx.list().polyline(&line, 2.5, ink);
            if !self.turns {
                let ball = Rect::from_xywh(line[1].x - 5., line[1].y - 5., 10., 10.);
                cx.list().fill_rounded_rect(ball, 5., ink);
            }
        }
        if let Some(at) = lens.at(self.at).filter(|_| !self.turns) {
            let is_held = held == Some(Grip::Free);
            let ink = if is_held { Color::WHITE } else { look::TITLE };
            let square = Rect::from_xywh(at.x - 5., at.y - 5., 10., 10.);
            cx.list().fill_rounded_rect(square, 2., look::CARD);
            cx.list()
                .stroke_rounded_rect(square, 2., Border::new(1.5, ink));
        }
    }
}

impl Pull {
    /// The pointer has gone to a place. Says what has changed since the beginning.
    pub fn go(&mut self, p: Point, in_steps: bool) -> Pulled {
        let Grip::Axis(axis) = self.grip else {
            return self.moved(p);
        };
        if !self.turns {
            return self.moved(p);
        }
        let (middle, way, gone) = &mut self.ring;
        let angle = |q: Point| (q.y - middle.y).atan2(q.x - middle.x);
        let by = angle(p) - angle(self.last);
        // The short way round.
        *gone += (by + TAU / 2.).rem_euclid(TAU) - TAU / 2.;
        self.last = p;
        let mut angle = *gone * *way;
        if in_steps {
            angle = (angle / STEP).round() * STEP;
        }
        Pulled::Turned(axis, angle)
    }

    fn moved(&self, p: Point) -> Pulled {
        let gone = p - self.from;
        let along = |(way, by): (Vec3, Vec2)| way * (gone.x * by.x + gone.y * by.y);
        Pulled::Moved(along(self.by[0]) + along(self.by[1]))
    }
}
