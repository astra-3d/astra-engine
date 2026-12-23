//! Keep camera policy out of the solver. No GPU counts or camera-dependent births.

use super::{Player, VfxStats};
use astra_engine_client::prelude::*;
use astra_engine_client::render::View;
use vfx_spark::{Appearance, Extent, Instance};

/// Override the window dimensions for off-screen playback. Use physical pixels
/// and update this before Render when the off-screen target changes.
#[derive(Clone, Copy, Debug, Resource)]
pub struct VfxViewport(pub [u32; 2]);

/// Soft limits for the submitted scene. The fixed GPU pools remain the hard limits.
#[derive(Clone, Copy, Debug, Resource)]
pub struct VfxBudget {
    primitives: u32,
    screens: f32,
}

impl VfxBudget {
    /// Count each point, trail segment or bolt piece once. One screen means
    /// as many covered pixels as the picture has, counting overlap.
    #[must_use]
    pub fn new(primitives: u32, screens: f32) -> Option<Self> {
        ((1..=2_000_000).contains(&primitives) && (0.01..=16.).contains(&screens)).then_some(Self {
            primitives,
            screens,
        })
    }
}

impl Default for VfxBudget {
    fn default() -> Self {
        Self {
            primitives: 512_000,
            screens: 2.,
        }
    }
}

pub(super) struct Lens {
    view: View,
    forward: Vec3,
    focal: f32,
    pixels: f32,
}

impl Lens {
    fn new(view: View, [width, height]: [u32; 2]) -> Self {
        let rays = view.rays();
        Self {
            view,
            forward: rays.corner + (rays.across + rays.down) * 0.5,
            focal: height as f32 / rays.down.length(),
            pixels: width as f32 * height as f32,
        }
    }

    fn depth(&self, at: Position) -> f32 {
        (at - self.view.position())
            .dot(self.forward)
            .max(self.view.rays().near)
    }

    // Wake just outside the picture. A wider exit margin avoids repeatedly
    // giving up pages while the eye moves back and forth across an edge.
    pub(super) fn keep(&self, at: Position, extent: Extent, active: bool) -> bool {
        let margin = if active { 0.24 } else { 0.12 };
        let extra = self.depth(at) * (margin + 2. / self.focal);
        self.view.sees(at.sector, at.local, extent.radius + extra)
    }

    fn cost(&self, at: Position, extent: Option<Extent>, look: Appearance) -> (f32, Vec2) {
        let scale = self.focal / self.depth(at);
        let rows = look.rows.max(1) as f32;
        let pieces = look.count as f32 * rows;
        let (detail, width, strip) = if let Some(e) = extent {
            let diameter = 2. * e.radius * scale;
            let t = ((diameter - 2.) / 14.).clamp(0., 1.);
            // Smoothly thin small effects. The same families survive at every distance.
            let detail = 0.125 + 0.875 * t * t * (3. - 2. * t);
            // Bolt pieces are shorter than the entire span of a strike.
            let segments = if look.size == 0. { 256. } else { rows };
            (detail, e.diameter * scale, e.length * scale / segments)
        } else {
            // No rejection for moving shapes. Charge their current width.
            (1., look.size.max(0.05) * scale * 2.2, 0.)
        };
        let width = width.clamp(2., 256.);
        let pixels = (width * (width + strip)).min(self.pixels);
        (detail, Vec2::new(pieces, pieces * pixels) * detail)
    }
}

/// Capture the same interpolated camera the scene uses. A headless caller
/// without dimensions gets full detail and no speculative rejection.
#[derive(Default)]
pub(super) struct Screen {
    pub lens: Option<Lens>,
    pub hidden: bool,
}

pub(super) fn capture(world: &World) -> Screen {
    if world.resource::<super::Playback>().is_empty() {
        return Screen::default();
    }
    let Some(size) = world
        .get_resource::<VfxViewport>()
        .map(|s| s.0)
        .or_else(|| world.get_resource::<MainWindow>().map(MainWindow::size))
    else {
        return Screen::default();
    };
    let lens = if size.contains(&0) {
        None
    } else {
        View::of_frame(world, size).map(|view| Lens::new(view, size))
    };
    Screen {
        hidden: lens.is_none(),
        lens,
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Level {
    serial: u64,
    step: u32,
    target: f32,
    pub(super) weight: f32,
}

impl Level {
    // Match the start of the fade in contribution() in draw.wgsl.
    pub(super) fn shows(self, part: u32, bolt: bool) -> bool {
        if part == 0 {
            return self.weight > 0.;
        }
        let age = if bolt { 1. } else { part.min(24) as f32 / 24. };
        self.weight > 0.5 * age
    }

    fn approach(&mut self, request: Instance, desired: f32) {
        if self.serial != request.serial || request.target < self.step {
            self.weight = desired;
        } else {
            let limit = (request.target - self.step).min(8) as f32 * 0.125;
            self.weight += (desired - self.weight).clamp(-limit, limit);
        }
        self.step = request.target;
        self.serial = request.serial;
    }
}

fn reserve(left: &mut Vec2, cost: Vec2) -> f32 {
    let share = (*left / cost.max(Vec2::ONE)).min_element().clamp(0., 1.);
    *left = (*left - cost * share).max(Vec2::ZERO);
    share
}

impl Player {
    pub(super) fn distribute(
        &mut self,
        lens: Option<&Lens>,
        budget: VfxBudget,
        stats: &mut VfxStats,
    ) {
        self.only_dots = true;
        stats.reduced = 0;
        stats.warming = 0;
        stats.visible = 0;
        let mut left = Vec2::new(
            budget.primitives as f32,
            lens.map_or(f32::MAX, |l| l.pixels * budget.screens),
        );
        // Admissions are already sorted by decreasing priority. Share the
        // remainder across an entire priority group so slot order is irrelevant.
        let priority = |r: &Instance| self.priorities[r.slot as usize];
        for group in self.last.chunk_by(|a, b| priority(a) == priority(b)) {
            let mut total = Vec2::ZERO;
            for request in group {
                let slot = request.slot as usize;
                let level = &mut self.levels[slot];
                level.target = 0.;
                let Some(look) = self.batch.appearance(request.slot) else {
                    continue;
                };
                if look.step != request.target {
                    stats.warming += 1;
                    continue;
                }
                if look.count == 0 {
                    continue;
                }
                self.only_dots &= look.size > 0.
                    && look.trail == 0.
                    && look.rows == 0
                    && !self.lit[request.asset as usize];
                let (detail, cost) = lens.map_or((1., Vec2::ZERO), |l| {
                    l.cost(
                        self.placed[slot].at,
                        self.placed[slot].extent,
                        Appearance {
                            size: look.size * self.placed[slot].parameters.size(),
                            ..look
                        },
                    )
                });
                level.target = detail;
                total += cost;
            }
            let share = reserve(&mut left, total);
            for &request in group {
                let level = &mut self.levels[request.slot as usize];
                if level.target == 0. {
                    // A sleeping emitter may resume at the same frozen tick.
                    // Its previous fade cannot advance until time moves again.
                    *level = Level::default();
                    continue;
                }
                level.approach(request, level.target * share);
                stats.reduced += u32::from(level.weight < 1.);
                stats.visible += u32::from(level.weight > 0.);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn costs_share_both_limits_and_the_highest_priority_goes_first() {
        for screens in [0., f32::NAN, f32::INFINITY, 17.] {
            assert!(VfxBudget::new(40, screens).is_none());
        }
        assert!(VfxBudget::new(0, 1.).is_none());
        let mut left = Vec2::new(120., 1000.);
        assert_eq!(reserve(&mut left, Vec2::new(40., 600.)), 1.);
        assert_eq!(reserve(&mut left, Vec2::new(60., 800.)), 0.5);
        assert_eq!(reserve(&mut left, Vec2::ONE), 0.);
        assert_eq!(left, Vec2::new(50., 0.));
    }

    #[test]
    fn a_fade_follows_ticks_and_does_not_leak_to_a_reused_slot() {
        let mut level = Level::default();
        let mut request = Instance {
            serial: 1,
            slot: 0,
            asset: 0,
            target: 1,
        };
        level.approach(request, 1.);
        for tick in 1..=8 {
            request.target += 1;
            level.approach(request, 0.);
            level.approach(request, 0.);
            assert_eq!(level.weight, 1. - tick as f32 / 8.);
            assert_eq!(level.shows(1, true), tick < 4);
            assert_eq!(level.shows(0, true), tick < 8);
        }
        request.serial += 1;
        level.approach(request, 1.);
        assert_eq!(level.weight, 1.);
    }

    #[test]
    fn the_wake_margin_is_stable_across_sector_edges() {
        let sector = Sector::new(1_000_000, -1_000_000);
        let eye = Position::new(
            sector,
            Vec3::X * (astra_engine_client::world::SECTOR_SIZE / 2. - 1.),
        );
        let camera = Camera {
            fov_y: std::f32::consts::FRAC_PI_2,
            ..Camera::default()
        };
        let size = [400, 400];
        let view = View::new(
            &camera,
            (eye.sector, &Transform::at(eye.local)),
            &Sun::default(),
            size,
        );
        let lens = Lens::new(view, size);
        let bound = Extent {
            radius: 0.5,
            diameter: 0.1,
            length: 0.,
        };
        let at = |x| eye + Vec3::new(x, 0., -100.);
        assert_ne!(at(2.).sector, eye.sector);
        assert!(lens.keep(at(2.), bound, false));
        assert!(!lens.keep(at(125.), bound, false));
        assert!(lens.keep(at(125.), bound, true));
        assert!(!lens.keep(at(150.), bound, true));
        assert!(!lens.keep(eye + Vec3::Z * 10., bound, true));
        let look = Appearance {
            count: 20,
            size: 0.1,
            ..Default::default()
        };
        let detail = |z| lens.cost(eye + Vec3::NEG_Z * z, Some(bound), look).0;
        assert!(detail(5.) > detail(30.) && detail(30.) > detail(200.));
    }
}
