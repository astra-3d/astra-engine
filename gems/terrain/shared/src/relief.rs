//! Questions about land that is loaded.

use std::collections::HashMap;
use std::sync::Arc;

use astra_engine::prelude::*;

use crate::page::HEIGHT_SIDE;
use crate::{PAGE_QUADS, Page, PageId, Scale};

/// The heights of the pages that are loaded.
///
/// Answers come from the finest page there is at a place, and from the same triangles that
/// are drawn close by. Load level 0 where the rules of a game depend on them: a client may
/// have less detail than a server, and get other answers.
#[derive(Resource, Clone, Debug)]
pub struct Relief {
    scale: Scale,
    pages: HashMap<PageId, Heights>,
}

#[derive(Clone, Debug)]
struct Heights {
    range: [u16; 2],
    numbers: Arc<[u16]>,
}

impl Relief {
    /// No land yet.
    pub fn new(scale: Scale) -> Self {
        Self {
            scale,
            pages: HashMap::new(),
        }
    }

    /// Adds a page, or replaces it.
    pub fn insert(&mut self, id: PageId, page: &Page) {
        let heights = Heights {
            range: page.range,
            numbers: page.heights.as_slice().into(),
        };
        self.pages.insert(id, heights);
    }

    /// Forgets a page. Returns whether it was there.
    pub fn remove(&mut self, id: PageId) -> bool {
        self.pages.remove(&id).is_some()
    }

    /// The finest page at a place.
    fn finest(&self, position: Position) -> Option<(PageId, &Heights)> {
        let mut id = Some(PageId::at(position, 0));
        while let Some(page) = id {
            if let Some(heights) = self.pages.get(&page) {
                return Some((page, heights));
            }
            id = page.parent();
        }
        None
    }

    /// The height of the ground in metres. None where nothing is loaded.
    pub fn height(&self, position: Position) -> Option<f32> {
        let (id, heights) = self.finest(position)?;
        let spacing = id.size() / PAGE_QUADS as f32;
        let place = (position.local - id.corner_from(position.sector)) / spacing;
        let quad = [place.x, place.z].map(|v| (v as usize).min(PAGE_QUADS - 1));
        let (x, z) = (place.x - quad[0] as f32, place.z - quad[1] as f32);
        let [a, b, c, d] = self.corners(heights, quad);
        Some(if x > z {
            a + (b - a) * x + (d - b) * z
        } else {
            a + (c - a) * z + (d - c) * x
        })
    }

    /// The heights at the corners of a quad: by x, then by z. The first and the last are
    /// joined by the edge between its two triangles.
    fn corners(&self, heights: &Heights, [x, z]: [usize; 2]) -> [f32; 4] {
        let first = z * HEIGHT_SIDE + x;
        [
            first,
            first + 1,
            first + HEIGHT_SIDE,
            first + HEIGHT_SIDE + 1,
        ]
        .map(|i| self.scale.metres(heights.numbers[i]))
    }

    /// The first place where a ray meets the ground, at most `reach` metres away. A ray that
    /// starts below the ground does not meet it from there.
    ///
    /// For what is under the pointer, take the direction from `Camera::ray`.
    pub fn cast(&self, from: Position, direction: Vec3, reach: f32) -> Option<Position> {
        let direction = direction.try_normalize()?;
        let mut at = 0.0;
        while at < reach {
            let here = from + direction * at;
            let (id, heights) = match self.finest(here) {
                Some((id, heights)) => (id, Some(heights)),
                // Nothing is loaded here, so nothing finer than this is worth looking at.
                None => (PageId::at(here, 0), None),
            };
            let corner = id.corner_from(from.sector) - from.local;
            let end = leave(corner, id.size(), direction, at).min(reach);
            if let Some(heights) = heights {
                let y = |t: f32| from.local.y + direction.y * t;
                let [low, high] = heights.range.map(|n| self.scale.metres(n));
                let is_above = y(at).min(y(end)) > high;
                let is_below = y(at).max(y(end)) < low;
                if !is_above && !is_below {
                    let ray = Ray {
                        corner,
                        direction,
                        from: from.local.y,
                    };
                    if let Some(t) = self.walk(id, heights, ray, [at, end]) {
                        return Some(from + direction * t);
                    }
                }
            }
            at = end;
        }
        None
    }

    /// Goes through the quads of a page that lie under a ray.
    fn walk(
        &self,
        id: PageId,
        heights: &Heights,
        ray: Ray,
        [mut at, end]: [f32; 2],
    ) -> Option<f32> {
        let spacing = id.size() / PAGE_QUADS as f32;
        while at < end {
            // A little ahead, so that rounding at an edge does not look back.
            let ahead = ray.direction * at.next_up() - ray.corner;
            let quad = [(ahead.x, ray.direction.x), (ahead.z, ray.direction.z)].map(|(v, step)| {
                let v = v / spacing;
                let near = v.round();
                let is_edge = (v - near).abs() < 1e-3;
                let v = if is_edge && step < 0.0 {
                    near - 1.0
                } else if is_edge {
                    near
                } else {
                    v.floor()
                };
                v.clamp(0.0, (PAGE_QUADS - 1) as f32) as usize
            });
            let corner = ray.corner + Vec3::new(quad[0] as f32, 0.0, quad[1] as f32) * spacing;
            let next = leave(corner, spacing, ray.direction, at).min(end);
            let heights = self.corners(heights, quad);
            if let Some(t) = meet(corner, spacing, heights, ray, [at, next]) {
                return Some(t);
            }
            at = next;
        }
        None
    }
}

/// A ray from the place at 0, `from` metres high. `corner` is that of the page.
#[derive(Clone, Copy)]
struct Ray {
    corner: Vec3,
    direction: Vec3,
    from: f32,
}

/// How far along a ray from 0 a square ends. Always beyond `at`.
fn leave(corner: Vec3, size: f32, direction: Vec3, at: f32) -> f32 {
    let along = |corner: f32, step: f32| match step {
        0.0 => f32::INFINITY,
        step if step > 0.0 => (corner + size) / step,
        step => corner / step,
    };
    let end = along(corner.x, direction.x).min(along(corner.z, direction.z));
    // A thousandth of the square, if rounding would keep it on the spot.
    if end > at {
        end
    } else {
        at + (size * 1e-3).max(at * 1e-6)
    }
}

/// Where a ray goes from above to below the two triangles of a quad.
fn meet(
    corner: Vec3,
    spacing: f32,
    [a, b, c, d]: [f32; 4],
    ray: Ray,
    [at, end]: [f32; 2],
) -> Option<f32> {
    // How high the ray is over the plane of a triangle.
    let over = |is_right: bool, t: f32| {
        let place = (ray.direction * t - corner) / spacing;
        let ground = if is_right {
            a + (b - a) * place.x + (d - b) * place.z
        } else {
            a + (c - a) * place.z + (d - c) * place.x
        };
        ray.from + ray.direction.y * t - ground
    };
    // Where it goes from one triangle to the other.
    let side = |t: f32| {
        let place = ray.direction * t - corner;
        place.x - place.z
    };
    let (first, last) = (side(at), side(end));
    let mut parts = [(at, end, first + last > 0.0), (end, end, false)];
    if first * last < 0.0 {
        let middle = at + (end - at) * first / (first - last);
        parts = [(at, middle, first > 0.0), (middle, end, last > 0.0)];
    }
    parts.into_iter().find_map(|(at, end, is_right)| {
        let (before, after) = (over(is_right, at), over(is_right, end));
        // On an edge two planes agree only up to rounding.
        (before >= -1e-3 * spacing.max(1.0) && after < 0.0).then(|| {
            let part = (before / (before - after)).clamp(0.0, 1.0);
            at + (end - at) * part
        })
    })
}
