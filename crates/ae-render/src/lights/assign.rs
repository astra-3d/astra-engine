//! Which lamps a picture is made with, and where in it they are.
//!
//! The picture has [`TILES`] parts, and the distance from the nearest to the farthest lamp has
//! [`SLABS`], each a little thicker than the one before it. For each part and each slab there
//! are bits for the lamps that may reach into it. A pixel takes those that are set in both.
//!
//! - The bits have no limit for the number of lamps at a place, so the only limit is that of
//!   the whole picture, and that one is met without jumps.
//! - Lamps are sorted by distance and then by place in the picture, so the bits of lamps that
//!   are close to each other are in the same words. One more word for each part and each slab
//!   says which of its words are not 0.

use ae_world::Position;
use ae_world::glam::Vec3;
use bytemuck::{Pod, Zeroable};

use super::LocalLights;
use super::store::{Ball, Lamps};
use crate::View;

/// Parts of the picture, across and down.
const TILES: [u32; 2] = [48, 27];
/// Slabs of distance.
const SLABS: u32 = 128;
/// Words of bits with the word that says which of them are used.
const MOST_STRIDE: usize = LocalLights::MOST.div_ceil(32) + 1;
/// Words for all slabs and all parts.
pub const MOST_WORDS: usize = (SLABS + TILES[0] * TILES[1]) as usize * MOST_STRIDE;

/// Parts and slabs are this much wider for a lamp, as the GPU rounds in other ways.
const MARGIN: f32 = 0.01;

/// Light that is smaller than a pixel is spread over this many pixels to each side.
const SPREAD: f32 = 0.7;

/// Light that is spread needs room. The square of the range grows by this many squares of the
/// spread.
const ROOM: f32 = 4.0;

/// A cone whose end is less than this many times as wide as the spread is stretched like the
/// light of other lamps, where a surface is seen from the side. Then it can leave its small
/// ball, so it gets that of its whole range before that begins.
const WIDE: f32 = 1_000.0;

/// The square of the range of a lamp, in squares of the spread at its distance, at which it is
/// left out. It gets darker from twice as much on.
const SMALLEST: f32 = 1.0 / 32.0;

/// A lamp that counts this many times as much as the first one that is left out is as bright as
/// it should be.
const FULLY: f32 = 1.5;

/// Luck decides which lamps are left out if one in the middle of the order counts less than
/// `ALIKE[0]` times as much as the first one that is left out, and fully from `ALIKE[1]` on. Lamps
/// on level ground have about 2, and a city seen from far away 1.
const ALIKE: [f32; 2] = [1.8, 1.2];

/// `Lights` in `lights.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Uniform {
    across: Vec3,
    spread: f32,
    down: Vec3,
    stride: u32,
    ahead: Vec3,
    slab_scale: f32,
    middle: [f32; 2],
    slab_start: f32,
    count: u32,
}

/// `Lamp` in `lights.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Record {
    place: Vec3,
    range: f32,
    color: Vec3,
    /// See [`pack`].
    radius: u32,
    cone: Vec3,
    cone_start: f32,
}

/// Puts how much the light is stretched, from 0 to 1, in the last 8 bits of the square of the
/// radius, which does not need them.
fn pack(radius: f32, stretch: f32) -> u32 {
    (radius * radius).to_bits() & !0xff | (stretch * 255.0).round() as u32
}

/// A lamp that is in view.
#[derive(Clone, Copy, Debug)]
struct Seen {
    lamp: u32,
    /// For the order.
    key: u32,
    /// The middle of its ball relative to the camera.
    way: Vec3,
    radius: f32,
    /// The way from there to the lamp.
    to_lamp: Vec3,
    stretch: f32,
    /// How much it matters for the picture.
    weight: f32,
}

/// What an assignment was made for.
#[derive(Clone, Copy, PartialEq)]
struct Made {
    version: u64,
    size: [u32; 2],
    from: Position,
    rays: [Vec3; 3],
}

/// The axes of the picture. Something at a distance of 1 along `ahead` is in the picture up to
/// `half` to each side.
#[derive(Clone, Copy)]
struct Axes {
    across: Vec3,
    down: Vec3,
    ahead: Vec3,
    half: [f32; 2],
}

#[derive(Default)]
pub struct Assignment {
    pub uniform: Uniform,
    pub records: Vec<Record>,
    /// The slabs and then the parts of the picture, `stride` words for each.
    pub masks: Vec<u32>,
    seen: Vec<Seen>,
    weights: Vec<f32>,
    made: Option<Made>,
}

impl Assignment {
    /// Makes the assignment for a view. Returns false if it still has that one.
    pub fn update(&mut self, lamps: &Lamps, view: &View, size: [u32; 2]) -> bool {
        let rays = view.rays();
        let made = Made {
            version: lamps.version,
            size,
            from: view.position(),
            rays: [rays.corner, rays.across, rays.down],
        };
        if self.made == Some(made) {
            return false;
        }
        self.made = Some(made);
        self.seen.clear();
        self.records.clear();
        if lamps.balls.is_empty() {
            return true;
        }
        let half = [rays.across.length() / 2.0, rays.down.length() / 2.0];
        let axes = Axes {
            across: rays.across / (2.0 * half[0]),
            down: rays.down / (2.0 * half[1]),
            ahead: rays.corner + (rays.across + rays.down) / 2.0,
            half,
        };
        let pixel = SPREAD * 2.0 * half[1] / size[1].max(1) as f32;
        let spread = pixel * pixel;
        self.look(lamps, view, spread);
        let left_out = self.first_left_out(&lamps.balls);
        self.sort(&axes);
        for seen in &self.seen {
            let ball = &lamps.balls[seen.lamp as usize];
            let glow = &lamps.glows[seen.lamp as usize];
            let part = if left_out > 0.0 {
                let part = (seen.weight / left_out - 1.0) / (FULLY - 1.0);
                let part = part.clamp(0.0, 1.0);
                part * part * (3.0 - 2.0 * part)
            } else {
                1.0
            };
            let range = ball.range * ball.range;
            let place = seen.way + seen.to_lamp;
            let pixel = spread * place.length_squared();
            let small = (range / (pixel * SMALLEST) - 1.0).clamp(0.0, 1.0);
            self.records.push(Record {
                place,
                range: 1.0 / (range + ROOM * pixel),
                color: glow.color * (part * small),
                radius: pack(glow.radius, seen.stretch),
                cone: glow.cone,
                cone_start: glow.cone_start,
            });
        }
        if !self.seen.is_empty() {
            self.assign(&axes, rays.near, spread);
        }
        true
    }

    /// Finds the lamps in view.
    fn look(&mut self, lamps: &Lamps, view: &View, spread: f32) {
        let Position { sector, local } = view.position();
        let planes = view.planes();
        let pixel_size = spread.sqrt();
        for (lamp, ball) in (0..).zip(&lamps.balls) {
            let mut way = ball.sector.way_from(sector) + (ball.middle - local);
            let mut radius = ball.radius;
            let mut to_lamp = Vec3::ZERO;
            let mut stretch = 1.0;
            if ball.wide > 0.0 {
                to_lamp = lamps.glows[lamp as usize].to_lamp;
                let size = pixel_size * way.length();
                let narrow = WIDE * size / ball.wide;
                // First the ball grows, and then the light is stretched.
                let grown = (2.0 * narrow - 1.0).clamp(0.0, 1.0);
                stretch = (2.0 * narrow - 2.0).clamp(0.0, 1.0);
                // Every ball between the two holds the cone. The edge of a cone is spread too.
                way += to_lamp * grown;
                to_lamp *= 1.0 - grown;
                let edge = 4.0 * (size + pixel_size * 2.0 * ball.range);
                radius += (ball.range - radius) * grown + edge * (1.0 - grown);
            }
            let mut inside = f32::MAX;
            for plane in planes {
                inside = inside.min(plane.dot(way.extend(1.0)));
            }
            let far = way.length_squared();
            let range = ball.range * ball.range;
            let pixel = far * spread;
            let is_small = range < pixel * SMALLEST;
            radius += (range + ROOM * pixel).sqrt() - ball.range;
            if inside <= -radius || is_small || ball.power <= 0.0 {
                continue;
            }
            // What only just reaches into the picture hardly changes it. So nothing jumps when
            // a lamp comes into view.
            let edge = ((inside + radius) / (0.5 * radius)).min(1.0);
            self.seen.push(Seen {
                lamp,
                key: 0,
                way,
                radius,
                to_lamp,
                stretch,
                weight: ball.power / (far + range) * edge * edge,
            });
        }
    }

    /// Leaves out what is too much, and returns how much the first one of it matters.
    ///
    /// That number changes smoothly when lamps and the camera move, also when lamps change
    /// places in the order. Lamps that matter as little are dark, so nobody sees which of them
    /// are left out.
    ///
    /// If all lamps matter alike, as in a city that is seen from high up, all of them would be
    /// nearly dark. So the more alike they are, the more the luck of each lamp counts.
    fn first_left_out(&mut self, balls: &[Ball]) -> f32 {
        let most = LocalLights::MOST;
        if self.seen.len() <= most {
            return 0.0;
        }
        let limit = self.weight_at(most);
        let alike = (ALIKE[0] - self.weight_at(most / 2) / limit) / (ALIKE[0] - ALIKE[1]);
        let alike = alike.clamp(0.0, 1.0);
        let limit = if alike > 0.0 {
            for seen in &mut self.seen {
                seen.weight *= 1.0 + alike * (balls[seen.lamp as usize].luck - 1.0);
            }
            self.weight_at(most)
        } else {
            limit
        };
        self.seen.retain(|seen| seen.weight > limit);
        limit
    }

    /// How much the lamp at this place of the order matters.
    fn weight_at(&mut self, place: usize) -> f32 {
        self.weights.clear();
        self.weights
            .extend(self.seen.iter().map(|seen| seen.weight));
        let (_, &mut weight, _) = self
            .weights
            .select_nth_unstable_by(place, |a, b| b.total_cmp(a));
        weight
    }

    fn sort(&mut self, axes: &Axes) {
        for seen in &mut self.seen {
            let depth = seen.way.dot(axes.ahead).max(0.1);
            let place = |side: Vec3, half: f32| {
                let at = seen.way.dot(side) / (depth * half) * 0.5 + 0.5;
                (at.clamp(0.0, 1.0) * 31.0) as u32
            };
            let [x, y] = [
                place(axes.across, axes.half[0]),
                place(axes.down, axes.half[1]),
            ];
            // Two steps for each doubling of the distance, and in them the bits of both places
            // in turns, which keeps neighbours together.
            let step = ((depth.log2() + 4.0) * 2.0) as u32;
            seen.key = step << 10 | spaced(x) | spaced(y) << 1;
        }
        self.seen.sort_unstable_by_key(|seen| (seen.key, seen.lamp));
    }

    fn assign(&mut self, axes: &Axes, camera_near: f32, spread: f32) {
        let stride = self.seen.len().div_ceil(32) as u32 + 1;
        let depths = self.seen.iter().map(|seen| {
            let depth = seen.way.dot(axes.ahead);
            [depth - seen.radius, depth + seen.radius]
        });
        let all = [f32::MAX, camera_near];
        let [near, far] = depths.fold(all, |all, [near, far]| [all[0].min(near), all[1].max(far)]);
        // Nothing nearer than this is drawn.
        let near = near.max(camera_near * 0.99);
        let far = far.max(near * 1.01) * 1.0001;
        let slab_scale = SLABS as f32 / (far / near).log2();
        let slab_start = -near.log2() * slab_scale;
        let [width, height] = TILES;
        let middle = [width as f32 / 2.0, height as f32 / 2.0];
        self.uniform = Uniform {
            across: axes.across * middle[0] / axes.half[0],
            spread,
            down: axes.down * middle[1] / axes.half[1],
            stride,
            ahead: axes.ahead,
            slab_scale,
            middle,
            slab_start,
            count: self.seen.len() as u32,
        };
        self.masks.clear();
        self.masks
            .resize(((SLABS + width * height) * stride) as usize, 0);
        for (i, seen) in (0..).zip(&self.seen) {
            let (word, bit) = (i / 32, 1_u32 << (i % 32));
            let mut set = |first: usize| {
                self.masks[first] |= 1 << word;
                self.masks[first + 1 + word as usize] |= bit;
            };
            let ball = Flat {
                across: seen.way.dot(axes.across),
                down: seen.way.dot(axes.down),
                ahead: seen.way.dot(axes.ahead),
                radius: seen.radius,
            };
            let slab = |depth: f32| depth.max(near).log2() * slab_scale + slab_start;
            let first = (slab(ball.ahead - ball.radius) - MARGIN).max(0.0) as u32;
            let last = (slab(ball.ahead + ball.radius) + MARGIN) as u32;
            for slab in first..=last.min(SLABS - 1) {
                set((slab * stride) as usize);
            }
            ball.tiles(axes.half, |row, columns| {
                let first = SLABS + row * width;
                for column in columns {
                    set(((first + column) * stride) as usize);
                }
            });
        }
    }
}

/// Puts a 0 between the bits of a number below 32.
fn spaced(n: u32) -> u32 {
    (0..5).fold(0, |all, bit| all | (n >> bit & 1) << (2 * bit))
}

/// The ball of a lamp as the camera sees it.
#[derive(Clone, Copy, Debug)]
struct Flat {
    across: f32,
    down: f32,
    ahead: f32,
    radius: f32,
}

impl Flat {
    /// Calls `each` with every row of parts of the picture that the ball is in, and the columns
    /// there.
    fn tiles(self, half: [f32; 2], mut each: impl FnMut(u32, std::ops::Range<u32>)) {
        let [width, height] = TILES;
        let (down, ahead, radius) = (self.down, self.ahead, self.radius);
        for row in parts(slopes(down, ahead, radius), half[1], height) {
            // A row is between two planes through the camera. If the middle of the ball is not
            // between them, only the piece behind the nearer plane counts. The ball around that
            // piece has the middle of the cut as its own.
            let slope = |row: u32| (row as f32 / height as f32 * 2.0 - 1.0) * half[1];
            let edge = slope(row).max(slope(row + 1).min(down / ahead.max(1e-6)));
            let (mut ahead, mut radius) = (ahead, radius);
            if ahead > 0.0 {
                // `away` times (-edge, 1) is the way from the plane to the middle.
                let away = (down - edge * ahead) / (1.0 + edge * edge);
                let left = radius * radius - away * away * (1.0 + edge * edge);
                if left <= 0.0 {
                    // Only the margin brought it here.
                    continue;
                }
                ahead += away * edge;
                radius = left.sqrt();
            }
            each(
                row,
                parts(slopes(self.across, ahead, radius), half[0], width),
            );
        }
    }
}

/// The parts of the picture between two slopes.
fn parts([start, end]: [f32; 2], half: f32, count: u32) -> std::ops::Range<u32> {
    let place = |slope: f32| (slope / half * 0.5 + 0.5) * count as f32;
    let most = count as f32;
    let first = (place(start) - MARGIN).clamp(0.0, most) as u32;
    let end = (place(end) + MARGIN).clamp(0.0, most).ceil() as u32;
    first..end
}

/// The slopes, as metres to the side for each one ahead, between which one sees a circle. Its
/// middle is at `side` and `ahead`.
fn slopes(side: f32, ahead: f32, radius: f32) -> [f32; 2] {
    const ALL: [f32; 2] = [f32::NEG_INFINITY, f32::INFINITY];
    let outside = side * side + ahead * ahead - radius * radius;
    if outside <= 0.0 {
        return ALL;
    }
    // Where lines through the camera touch the circle: a quadratic equation for the slope.
    let (root, both) = (radius * outside.sqrt(), side * ahead);
    let below = ahead * ahead - radius * radius;
    if ahead > radius && below > 1e-6 * radius * radius {
        return [(both - root) / below, (both + root) / below];
    }
    // The circle reaches behind the camera, so only one of the lines goes ahead.
    let touch = |sum: f32| (side * side - radius * radius) / sum;
    if side > 0.0 && both + root > 0.0 {
        [touch(both + root), f32::INFINITY]
    } else if side < 0.0 && root - both > 0.0 {
        [f32::NEG_INFINITY, -touch(root - both)]
    } else {
        ALL
    }
}
