//! From places in a scene to places in the window, and back.

use crate::eye::Eye;
use astra::{Point, Rect};
use astra_engine_client::prelude::Vec3;

/// How long handles are, in pixels.
pub const LONG: f32 = 90.;

/// How a scene is seen in a part of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// From where.
    pub eye: Eye,
    /// In which part of the window.
    pub area: Rect,
}

impl Lens {
    /// Its width as a share of its height.
    pub fn shape(self) -> f32 {
        self.area.width() / self.area.height().max(1.)
    }
    /// Where a place of the scene is in the window. None if it is behind the eye, or far outside.
    pub fn at(self, p: Vec3) -> Option<Point> {
        let [x, y] = self.eye.project(p, self.shape())?;
        let c = self.area.center();
        let (w, h) = (self.area.width() / 2., self.area.height() / 2.);
        // Far outside, lines would only cost time.
        let is_near = x.abs() < 50. && y.abs() < 50.;
        is_near.then(|| Point::new(c.x + x * w, c.y - y * h))
    }
    /// The direction from the eye through a place of the window.
    pub fn ray(self, p: Point) -> Vec3 {
        let c = self.area.center();
        let x = (p.x - c.x) * 2. / self.area.width().max(1.);
        let y = (c.y - p.y) * 2. / self.area.height().max(1.);
        self.eye.ray([x, y], self.shape())
    }
    /// How far ahead of the eye a place is.
    pub fn depth(self, p: Vec3) -> f32 {
        (p - self.eye.position()).dot(self.eye.axes()[2])
    }
    /// How long something at a place has to be to look as long as a handle, which is [`LONG`].
    pub fn reach(self, p: Vec3) -> f32 {
        self.depth(p).max(0.) * Eye::SPREAD * 2. * LONG / self.area.height().max(1.)
    }
}

/// How far a place of the window is from a line of several points.
pub fn far(line: &[Point], p: Point) -> f32 {
    let pieces = line.windows(2).map(|w| {
        let (v, to) = (w[1] - w[0], p - w[0]);
        let along = (v.x * to.x + v.y * to.y) / (v.x * v.x + v.y * v.y).max(f32::EPSILON);
        let off = p - (w[0] + v * along.clamp(0., 1.));
        off.x.hypot(off.y)
    });
    pieces.fold(f32::INFINITY, f32::min)
}
