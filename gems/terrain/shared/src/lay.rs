//! Ways and stamps: ground that takes a form from somewhere else.

use std::collections::HashMap;
use std::io::{Error, ErrorKind, Result};
use std::path::Path;

use astra_engine::prelude::*;

use crate::raster::Raster;
use crate::sculpt::{Window, grid};
use crate::{LAYERS, LandBrush, PAGE_QUADS, SPACING, Sculptor, WEIGHT_QUADS};

/// A road, a path or the bed of a river, for [`Sculptor::way`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    /// How wide it is, in metres.
    pub width: f32,
    /// How far the ground beside it bends to meet it, in metres.
    pub side: f32,
    /// How much it goes up or down at most: the height over the length.
    pub steepest: f32,
    /// How deep its middle is below its edges, in metres, for rivers.
    pub depth: f32,
    /// One of the [`LAYERS`] that it is painted with, by its number.
    pub layer: Option<usize>,
}

impl Default for Way {
    fn default() -> Self {
        Self {
            width: 8.0,
            side: 8.0,
            steepest: 0.1,
            depth: 0.0,
            layer: None,
        }
    }
}

/// Between two points of a way, in metres.
const STEP: f64 = 4.0;
/// At most so many of them, which are 200 km.
const MOST: usize = 50_000;

/// A point on the grid, and the height in metres.
type Point = ([f64; 2], f32);

fn length([a, b]: [[f64; 2]; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The mean of the values around each, so that corners get round. The ends stay.
fn even<const N: usize>(all: &[[f64; N]], reach: usize) -> Vec<[f64; N]> {
    let mean = |i: usize| {
        // As many before as after, or the ends would be pulled along.
        let reach = reach.min(i).min(all.len() - 1 - i);
        let near = &all[i - reach..=i + reach];
        let mut sum = [0.0; N];
        for own in near {
            for (sum, own) in sum.iter_mut().zip(own) {
                *sum += own;
            }
        }
        sum.map(|v| v / near.len() as f64)
    };
    (0..all.len()).map(mean).collect()
}

/// A piece of a way.
#[derive(Clone, Copy)]
struct Piece {
    from: Point,
    to: Point,
}

impl Piece {
    /// How far a place on the grid is away, in metres, and how high the way is there.
    fn near(&self, [x, z]: [f64; 2]) -> (f32, f32) {
        let [a, b] = [self.from.0, self.to.0];
        let way = [b[0] - a[0], b[1] - a[1]];
        let long = way[0] * way[0] + way[1] * way[1];
        let [x, z] = [x - a[0], z - a[1]];
        let along = if long > 0.0 {
            ((x * way[0] + z * way[1]) / long).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let far = (x - way[0] * along).hypot(z - way[1] * along) as f32 * SPACING;
        (far, self.from.1 + (self.to.1 - self.from.1) * along as f32)
    }
}

/// The pieces that can reach into each square of a grid, with `side` places on each side.
fn squares(pieces: &[Piece], reach: f64, side: i64) -> HashMap<[i64; 2], Vec<Piece>> {
    let mut all: HashMap<[i64; 2], Vec<Piece>> = HashMap::new();
    for piece in pieces {
        let [a, b] = [piece.from.0, piece.to.0];
        let span = |i: usize| {
            let low = (a[i].min(b[i]) - reach).ceil() as i64;
            let high = (a[i].max(b[i]) + reach).floor() as i64;
            low.div_euclid(side)..=high.div_euclid(side)
        };
        for z in span(1) {
            for x in span(0) {
                all.entry([x, z]).or_default().push(*piece);
            }
        }
    }
    all
}

/// The nearest piece: how far away it is, and how high.
fn nearest(pieces: &[Piece], place: [f64; 2]) -> (f32, f32) {
    let all = pieces.iter().map(|piece| piece.near(place));
    all.min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or((f32::MAX, 0.0))
}

impl Sculptor {
    /// Lays a way along these places. Corners get round, and it goes up and down evenly, so it
    /// cuts through hills and fills valleys as far as [`Way::steepest`] asks for that.
    ///
    /// # Errors
    ///
    /// If a page cannot be read. What was done before that is still part of the stroke.
    pub fn way(&mut self, places: &[Position], way: &Way) -> Result<()> {
        let half = way.width / 2.0;
        let is_sound = [half, way.side, way.steepest, way.depth]
            .iter()
            .all(|v| v.is_finite() && *v >= 0.0);
        if !is_sound || half <= 0.0 {
            return Ok(());
        }
        let pieces = self.pieces(places, way)?;
        let brush = LandBrush {
            radius: 1.0,
            soft: 1.0,
            strength: 1.0,
            ..LandBrush::default()
        };
        // From 1 on the way to 0 where the ground beside it stays as it is.
        let part = |far: f32, side: f32| brush.fade(((far - half) / side.max(1e-3)).max(0.0));
        let reach = f64::from((half + way.side) / SPACING);
        let side = PAGE_QUADS as i64;
        let all = squares(&pieces, reach, side);
        let mut order: Vec<_> = all.keys().copied().collect();
        order.sort_unstable();
        for square in order {
            let own = &all[&square];
            let first = square.map(|v| v * side);
            self.shape([first, first.map(|v| v + side - 1)], |old| {
                let mut new = old.values.clone();
                for (i, new) in new.iter_mut().enumerate() {
                    let Some(height) = new else { continue };
                    let (far, goal) = nearest(own, old.place(i).map(|v| v as f64));
                    let bed = (1.0 - (far / half) * (far / half)).max(0.0) * way.depth;
                    *height += (goal - bed - *height) * part(far, way.side);
                }
                new
            })?;
        }
        let Some(layer) = way.layer else {
            return Ok(());
        };
        // Weights have a coarser grid.
        let times = (PAGE_QUADS / WEIGHT_QUADS) as i64;
        let side = WEIGHT_QUADS as i64;
        // The paint ends softly within a few metres.
        let soft = way.side.min(4.0);
        let reach = f64::from((half + soft) / SPACING);
        let all = squares(&pieces, reach, side * times);
        let mut order: Vec<_> = all.keys().copied().collect();
        order.sort_unstable();
        for square in order {
            let own = &all[&square];
            let first = square.map(|v| v * side);
            let layer = layer.min(LAYERS.len() - 1);
            self.cover([first, first.map(|v| v + side - 1)], layer, |place| {
                let place = place.map(|v| (v * times) as f64);
                part(nearest(own, place).0, soft)
            })?;
        }
        Ok(())
    }

    /// Points with the same distance on a smooth line through these places.
    fn pieces(&self, places: &[Position], way: &Way) -> Result<Vec<Piece>> {
        let places = places.iter().filter(|at| at.local.is_finite());
        let mut corners: Vec<[f64; 2]> = places.map(|at| grid(*at)).collect();
        corners.dedup();
        let step = STEP / f64::from(SPACING);
        let mut line: Vec<[f64; 2]> = corners.first().copied().into_iter().collect();
        // What is left from the last corner to the next point.
        let mut left = step;
        for pair in corners.windows(2) {
            let long = length([pair[0], pair[1]]);
            let mut at = left;
            while at <= long && line.len() < MOST {
                line.push([0, 1].map(|i| pair[0][i] + (pair[1][i] - pair[0][i]) * at / long));
                at += step;
            }
            left = at - long;
        }
        if line.len() < 2 {
            return Ok(Vec::new());
        }
        if let Some(last) = corners.last()
            && line.len() < MOST
        {
            line.push(*last);
        }
        // Twice, as one mean alone leaves edges.
        let bend = (f64::from(way.width) / STEP).ceil().clamp(2.0, 50.0) as usize;
        let line = even(&even(&line, bend), bend);
        let mut heights = Vec::with_capacity(line.len());
        let mut last = 0.0;
        for place in &line {
            let at = crate::sculpt::place(*place);
            last = self.height(at)?.unwrap_or(last);
            heights.push([f64::from(last)]);
        }
        let heights = even(&even(&heights, bend * 2), bend * 2);
        let most = f64::from(way.steepest);
        let far = |i: usize| length([line[i], line[i + 1]]) * f64::from(SPACING) * most;
        // Once from each end, so that a hill is cut on both sides and a valley filled.
        let mut there: Vec<f64> = heights.iter().map(|[h]| *h).collect();
        let mut back = there.clone();
        for i in 1..line.len() {
            there[i] = there[i].clamp(there[i - 1] - far(i - 1), there[i - 1] + far(i - 1));
        }
        for i in (0..line.len() - 1).rev() {
            back[i] = back[i].clamp(back[i + 1] - far(i), back[i + 1] + far(i));
        }
        let all = line.iter().zip(there.iter().zip(&back));
        let all: Vec<Point> = all
            .map(|(place, (a, b))| (*place, f64::midpoint(*a, *b) as f32))
            .collect();
        let pairs = all.windows(2);
        Ok(pairs
            .map(|p| Piece {
                from: p[0],
                to: p[1],
            })
            .collect())
    }
}

/// A form of the ground in a square, from land or from a picture, for [`Sculptor::stamp`].
#[derive(Clone, Debug, PartialEq)]
pub struct Stamp {
    /// Heights along each side.
    side: usize,
    /// From -1 to 1, where 1 is [`Stamp::height`] metres.
    values: Vec<f32>,
    /// How many metres high it was where it comes from. None for a picture.
    pub height: Option<f32>,
}

impl Stamp {
    /// The largest side of a picture.
    const LARGEST: usize = 4096;

    /// A picture in grey, where black changes nothing and white is highest. PNG, TIFF and raw
    /// numbers, as in an [`Import`](crate::Import).
    ///
    /// # Errors
    ///
    /// If it cannot be read or has more than 4096 pixels on a side.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let picture = Raster::open(path.as_ref())?;
        let size = picture.size();
        let side = size[0].max(size[1]);
        if side > Self::LARGEST {
            let text = format!("a stamp has at most {} pixels on a side", Self::LARGEST);
            return Err(Error::new(ErrorKind::InvalidData, text));
        }
        let [low, high] = picture.range()?;
        let mut part = picture.part([0; 2], size.map(|v| v as i64 - 1))?;
        part.fill(low);
        // It lies in the middle of the square, if it is not one itself.
        let off = size.map(|v| (side - v) / 2);
        let span = (high - low).max(f32::MIN_POSITIVE);
        let value = |i: usize| {
            let [x, z] = [i % side, i / side];
            let is_in = |v: usize, k: usize| (off[k]..off[k] + size[k]).contains(&v);
            if !is_in(x, 0) || !is_in(z, 1) {
                return 0.0;
            }
            (part.at((x - off[0]) as i64, (z - off[1]) as i64) - low) / span
        };
        Ok(Self {
            side,
            values: (0..side * side).map(value).collect(),
            height: None,
        })
    }

    /// The value at a place from -1 to 1 on both axes.
    fn at(&self, place: [f32; 2]) -> f32 {
        let last = (self.side - 1) as f32;
        let place = place.map(|v| (v + 1.0) / 2.0 * last);
        if place.iter().any(|v| !(0.0..=last).contains(v)) {
            return 0.0;
        }
        let [x, z] = place.map(|v| (v as usize).min(self.side.saturating_sub(2)));
        let [a, b] = [place[0] - x as f32, place[1] - z as f32];
        let get = |x: usize, z: usize| {
            let [x, z] = [x, z].map(|v| v.min(self.side - 1));
            self.values[z * self.side + x]
        };
        let row = |z| get(x, z) * (1.0 - a) + get(x + 1, z) * a;
        row(z) * (1.0 - b) + row(z + 1) * b
    }
}

/// How a [`Stamp`] is put on land.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Press {
    /// How high its highest place gets, in metres. Less than 0 presses it into the ground.
    pub height: f32,
    /// How far it is turned, in radians.
    pub turn: f32,
    /// Left and right change places.
    pub is_mirrored: bool,
}

impl Sculptor {
    /// Takes the form of the ground in a square around a place. It counts from the mean height at
    /// the edge, so it fits on other ground. None where there is no land.
    ///
    /// # Errors
    ///
    /// If a page cannot be read.
    pub fn copy(&mut self, at: Position, radius: f32) -> Result<Option<Stamp>> {
        if !(SPACING..=4000.0).contains(&radius) || !at.local.is_finite() {
            return Ok(None);
        }
        let middle = grid(at).map(|v| v.round() as i64);
        let reach = (radius / SPACING).round() as i64;
        let window = self.heights([middle.map(|v| v - reach), middle.map(|v| v + reach)])?;
        let side = window.size[0];
        let is_edge = |i: usize| {
            let [x, z] = [i % side, i / side];
            x == 0 || z == 0 || x == side - 1 || z == side - 1
        };
        let edge = window.values.iter().enumerate();
        let edge = edge.filter(|(i, _)| is_edge(*i));
        let (sum, count) = edge
            .filter_map(|(_, height)| *height)
            .fold((0.0, 0.0), |(sum, count), h| {
                (sum + f64::from(h), count + 1.0)
            });
        if count <= 0.0 {
            return Ok(None);
        }
        let base = (sum / count) as f32;
        let mut values: Vec<f32> = (window.values.iter())
            .map(|height| height.map_or(0.0, |height| height - base))
            .collect();
        let most = values.iter().fold(0.0_f32, |most, v| most.max(v.abs()));
        if most > 0.0 {
            values.iter_mut().for_each(|v| *v /= most);
        }
        Ok(Some(Stamp {
            side,
            values,
            height: Some(most),
        }))
    }

    /// Adds a stamp to the ground, as large as the brush, which also says how it ends at the
    /// edge.
    ///
    /// # Errors
    ///
    /// If a page cannot be read. Nothing has changed then.
    pub fn stamp(
        &mut self,
        at: Position,
        brush: &LandBrush,
        stamp: &Stamp,
        press: Press,
    ) -> Result<()> {
        let Some((middle, area)) = brush.area(at) else {
            return Ok(());
        };
        let (sin, cos) = press.turn.sin_cos();
        self.shape(area, |old| {
            let mut new = old.values.clone();
            for (i, new) in new.iter_mut().enumerate() {
                let Some(height) = new else { continue };
                let place = old.place(i);
                let part = brush.on(old, middle, place);
                if part <= 0.0 {
                    continue;
                }
                let [x, z] = [0, 1].map(|i| {
                    let far = (place[i] as f64 - middle[i]) * f64::from(SPACING);
                    far as f32 / brush.radius
                });
                let turned = [x * cos + z * sin, z * cos - x * sin];
                let turned = [
                    turned[0] * if press.is_mirrored { -1.0 } else { 1.0 },
                    turned[1],
                ];
                *height += stamp.at(turned) * press.height * part;
            }
            new
        })
    }
}

/// Ground that a brush is bound to, for [`LandBrush::only`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Only {
    /// From the most level to the steepest ground, in degrees.
    pub slope: [f32; 2],
    /// From the lowest to the highest ground, in metres.
    pub height: [f32; 2],
}

impl Only {
    /// How much of the brush is left at a place, from 0 to 1. It ends softly.
    pub(crate) fn part(&self, heights: &Window<f32>, [x, z]: [i64; 2]) -> f32 {
        /// In degrees and in metres.
        const SOFT: [f32; 2] = [2.0, 1.0];
        let Some(height) = heights.get(x, z) else {
            return 0.0;
        };
        let up = |dx: i64, dz: i64| {
            let [a, b] = [-1, 1].map(|s| heights.get(x + dx * s, z + dz * s).unwrap_or(height));
            (b - a) / (2.0 * SPACING)
        };
        let slope = up(1, 0).hypot(up(0, 1)).atan().to_degrees();
        let part = |v: f32, [low, high]: [f32; 2], soft: f32| {
            let inside = (v - low).min(high - v);
            (inside / soft + 1.0).clamp(0.0, 1.0)
        };
        part(slope, self.slope, SOFT[0]) * part(height, self.height, SOFT[1])
    }
}
