//! Which squares of water are drawn.
//!
//! The water is cut into squares that stay where they are in the world. Those of level `l`
//! have points `0.25 × 2^l` metres apart and are used up to at least `27 × 2^l` metres away.
//! Closer to that limit, every second point moves onto its neighbour, so that a square fits to
//! the next level when that takes over.
//!
//! From above, water is not foreshortened, and more points are worth their cost. There levels
//! are used further away; see [`Reach`].

use astra_engine_client::prelude::*;
use astra_engine_client::render::View;
use astra_engine_client::world::SECTOR_SIZE;

/// Quads along a side of a square.
pub const QUADS: u32 = 16;
/// The distance between points at level 0, in metres. The water of `wash.wgsl` has cells of the
/// same size, and only that water uses this level. All other begins with level 1.
pub const SPACING: f64 = 0.25;
/// Level 0 is only for an eye that is less high over the water than this, in metres. From the
/// first height on it is used less and less far away.
const LOW: [f64; 2] = [3.0, 8.0];
/// How far level 0 is used, in metres. Farther away one does not see the difference.
const CLOSE: f64 = 16.0;
/// Points are at least this part of their distance apart. With less than 52, levels no longer
/// fit together at every height. As in `water.wgsl`.
const COARSE: f64 = 54.0;
/// The same for looking straight down. As in `water.wgsl`.
const FINE: f64 = 108.0;
/// The last one ends 442 km away. The horizon is that far from a height of 15 km.
const LAST: u8 = 14;
/// From this part of its range on, a level changes into the next. As in `water.wgsl`.
#[cfg(test)]
const MORPH: f64 = 0.85;
/// Closer than this, the world is drawn flat. As in `water.wgsl`.
const FLAT: f64 = 20_000.0;
const EARTH: f64 = 6_360_000.0;

/// A square of water, as the shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Square {
    /// Relative to the camera, along x and z.
    pub corner: [f32; 2],
    pub spacing: f32,
    /// How far this level is used.
    pub range: f32,
}

/// How far each level is used.
///
/// At a distance `d` points should be `d / 54` apart, or `(d / 108) × √(d / h)` if that is less,
/// where `h` is the height of the camera over the water. The latter gives every triangle about
/// the same part of the picture.
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    /// `108 × √h`.
    pub root: f64,
    /// How far level 0 is used at most.
    finest: f64,
}

impl Reach {
    /// For a camera this far over or under the water. `flowing` is how much of the water of
    /// `wash.wgsl` is shown, from 0 to 1.
    pub fn new(above: f64, flowing: f32) -> Self {
        let low = ((LOW[1] - above) / (LOW[1] - LOW[0])).clamp(0.0, 1.0);
        Self {
            root: FINE * above.max(1.0).sqrt(),
            // Its points move onto those of level 1 at the end of its range. So it can grow and
            // shrink, and nothing jumps.
            finest: CLOSE * low * f64::from(flowing),
        }
    }

    fn of(self, level: u8) -> f64 {
        // Counted in half metres, as `water.wgsl` does.
        let apart = SPACING * 2.0 * f64::from(1_u32 << level);
        let reach = (apart * COARSE).max((apart * self.root).powf(2.0 / 3.0));
        if level == 0 {
            reach.min(self.finest)
        } else {
            reach
        }
    }
}

struct Selection<'a> {
    reach: Reach,
    view: &'a View,
    /// The camera, in metres from the middle of the world.
    eye: [f64; 2],
    /// Its height over the water at rest.
    above: f64,
    /// How high waves can get.
    waves: f64,
    level: f32,
    /// Nothing beyond is over the horizon.
    horizon: f64,
    list: &'a mut Vec<(f64, Square)>,
}

/// The way down to round water, seen from a flat world.
fn drop(away: f64) -> f64 {
    (away - FLAT).max(0.0).powi(2) / (2.0 * EARTH)
}

/// Finds the squares that are in the picture, the closest first. See [`Reach::new`] for `flowing`.
pub fn select(view: &View, level: f32, waves: f32, flowing: f32, list: &mut Vec<(f64, Square)>) {
    list.clear();
    let position = view.position();
    let along =
        |sector: i32, local: f32| f64::from(sector) * f64::from(SECTOR_SIZE) + f64::from(local);
    let above = f64::from(position.local.y - level).abs();
    let reach = Reach::new(above, flowing);
    let mut selection = Selection {
        reach,
        view,
        eye: [
            along(position.sector.x, position.local.x),
            along(position.sector.z, position.local.z),
        ],
        above,
        waves: f64::from(waves),
        level,
        horizon: FLAT + 1.2 * (2.0 * EARTH * (above + f64::from(waves))).sqrt(),
        list,
    };
    let size = node_size(LAST);
    let [x, z] = selection.eye.map(|eye| (eye / size).floor() as i64);
    let steps = (reach.of(LAST) / size).ceil() as i64;
    for i in x - steps..=x + steps {
        for j in z - steps..=z + steps {
            if selection.away(size, [i, j]) <= reach.of(LAST) {
                selection.node(LAST, [i, j]);
            }
        }
    }
    list.sort_by(|a, b| a.0.total_cmp(&b.0));
}

/// A node is four squares.
fn node_size(level: u8) -> f64 {
    square_size(level) * 2.0
}

fn square_size(level: u8) -> f64 {
    SPACING * f64::from(QUADS) * f64::from(1_u32 << level)
}

impl Selection<'_> {
    /// From the camera to the closest point.
    fn away(&self, size: f64, place: [i64; 2]) -> f64 {
        let [x, z] = [0, 1].map(|axis| {
            let low = place[axis] as f64 * size - self.eye[axis];
            low.max(-(low + size)).max(0.0)
        });
        (x * x + z * z + self.above * self.above).sqrt()
    }

    fn node(&mut self, level: u8, place: [i64; 2]) {
        let size = node_size(level);
        let away = self.away(size, place);
        if away > self.horizon || !self.sees(size, place) {
            return;
        }
        for quarter in 0..4 {
            let child = [place[0] * 2 + (quarter & 1), place[1] * 2 + (quarter >> 1)];
            let half = square_size(level);
            if level > 0 && self.away(half, child) <= self.reach.of(level - 1) {
                self.node(level - 1, child);
            } else if self.sees(half, child) {
                let corner = [0, 1].map(|axis| (child[axis] as f64 * half - self.eye[axis]) as f32);
                let square = Square {
                    corner,
                    spacing: (half / f64::from(QUADS)) as f32,
                    range: self.reach.of(level) as f32,
                };
                self.list.push((self.away(half, child), square));
            }
        }
    }

    fn sees(&self, size: f64, place: [i64; 2]) -> bool {
        let [x, z] = [0, 1].map(|axis| (place[axis] as f64 + 0.5) * size - self.eye[axis]);
        let away = x.hypot(z);
        let round = size * std::f64::consts::FRAC_1_SQRT_2;
        let (low, high) = (drop(away + round), drop(away - round));
        let camera = self.view.position();
        let center = camera.local
            + Vec3::new(
                x as f32,
                self.level - camera.local.y - ((low + high) / 2.0) as f32,
                z as f32,
            );
        let radius = round + self.waves * 2.0 + (low - high) / 2.0;
        self.view.sees(camera.sector, center, radius as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn squares(height: f32, up: f32, flowing: f32) -> Vec<(f64, Square)> {
        let place = Transform {
            rotation: Quat::from_rotation_y(0.7) * Quat::from_rotation_x(up),
            ..Transform::at(Vec3::new(37.0, height, -411.0))
        };
        let sector = Sector::new(4_000, -90_000);
        let view = View::new(
            &Camera::default(),
            (sector, &place),
            &Sun::default(),
            [2560, 1440],
        );
        let mut list = Vec::new();
        select(&view, 0.0, 3.0, flowing, &mut list);
        list
    }

    #[test]
    fn there_are_few_enough_squares() {
        for height in [1.8, 30.0, 500.0, 5_000.0, 20_000.0] {
            for up in [-1.5, -0.8, -0.3, 0.0] {
                let count = squares(height, up, 1.0).len();
                assert!(
                    (1..crate::draw::MOST_SQUARES).contains(&count),
                    "{height} {up} {count}"
                );
            }
        }
    }

    /// No place is covered twice, and what one looks at is covered.
    #[test]
    fn squares_leave_no_holes() {
        for (height, flowing) in [
            (1.8_f64, 1.0),
            (1.8, 0.4),
            (1.8, 0.0),
            (5.0, 1.0),
            (30.0, 1.0),
            (500.0, 0.0),
            (20_000.0, 0.0),
        ] {
            let list = squares(height as f32, -0.4, flowing);
            for i in 0..2_000 {
                let ahead = height * (1.1 + f64::from(i % 50) * 0.11);
                let side = ahead * (f64::from(i / 50) - 20.0) / 40.0;
                let (sin, cos) = 0.7_f64.sin_cos();
                let (x, z) = (-sin * ahead + cos * side, -cos * ahead - sin * side);
                let covers = list.iter().filter(|(_, square)| {
                    let size = f64::from(square.spacing) * f64::from(QUADS);
                    let inside =
                        |at: f64, low: f32| at >= f64::from(low) && at < f64::from(low) + size;
                    inside(x, square.corner[0]) && inside(z, square.corner[1])
                });
                assert_eq!(covers.count(), 1, "{height}: {x} {z}");
            }
        }
    }

    /// Only water that flows, seen from close by, needs points this close to each other.
    #[test]
    fn the_finest_level_is_for_flowing_water() {
        let has_finest = |height, flowing| {
            let list = squares(height, -0.4, flowing);
            list.iter().any(|(_, square)| square.spacing < 0.4)
        };
        assert!(has_finest(1.8, 1.0));
        assert!(!has_finest(1.8, 0.0));
        assert!(!has_finest(9.0, 1.0));
    }

    /// Where two levels meet, the finer one has fully changed and the coarser has not begun.
    #[test]
    fn levels_fit_together() {
        for i in 0..4_000 {
            let height = 20_000_f64.powf(f64::from(i) / 3_999.0);
            for flowing in [0.0, 0.3, 1.0] {
                let reach = Reach::new(height, flowing);
                for level in 1..=LAST {
                    let far = reach.of(level - 1) + square_size(level) * 1.42;
                    assert!(far < reach.of(level) * MORPH, "{height} {level} {flowing}");
                }
            }
        }
    }
}
