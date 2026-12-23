//! Which pages are needed, and which parts of them are drawn.
//!
//! A page of level `l` is used up to `640 × 2^l` metres away. Closer to that limit its
//! shape turns into that of the next level, so that the two meet without a gap and nothing
//! jumps when they change places.
//!
//! All of this measures distance with one height of the camera over the ground for the whole
//! picture, and not with the height of each point. So it depends only on x and z, and steep
//! land cannot put it out of order.

use ae_gem_terrain::{LEVELS, Land, PAGE_QUADS, PageId};
use astra_engine_client::prelude::*;
use astra_engine_client::render::View;

/// How far level 0 is used, in metres. Every level doubles it.
const RANGE: f32 = 640.0;

/// The parts of the range between which the shape changes. The far corner of a quarter page
/// that is just within the range of the level below is 362 m further at level 0, which is
/// (640 + 362) / 1280 = 0.78 of the range of the next. So that one has not begun to change
/// where the two meet.
const MORPH: [f32; 2] = [0.8, 0.99];

/// Pages are loaded a little before they are needed.
const EARLY: f32 = 1.15;

fn range(level: u8) -> f32 {
    RANGE * f32::from(1_u16 << level)
}

/// From where the land is seen.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub position: Position,
    /// Its height over the ground.
    pub above: f32,
}

impl Eye {
    fn distance(self, page: PageId) -> f32 {
        let size = page.size();
        let corner = page.corner_from(self.position.sector) - self.position.local;
        let outside = |low: f32| low.max(-(low + size)).max(0.0);
        Vec3::new(outside(corner.x), self.above, outside(corner.z)).length()
    }

    /// The pages of the last level that are in reach.
    fn roots(self) -> impl Iterator<Item = PageId> {
        let last = LEVELS - 1;
        let middle = PageId::at(self.position, last);
        let steps = (range(last) * EARLY / middle.size()).ceil() as i64;
        let place = move |x| (-steps..=steps).map(move |z| (x, z));
        (-steps..=steps).flat_map(place).map(move |(x, z)| PageId {
            level: last,
            x: middle.x + x,
            z: middle.z + z,
        })
    }
}

/// Lists the pages that should be loaded, the most important last: coarse ones before fine
/// ones, and near before far.
pub fn wanted(eye: Eye, land: &Land, list: &mut Vec<PageId>) {
    fn visit(eye: Eye, land: &Land, id: PageId, list: &mut Vec<PageId>) {
        if eye.distance(id) >= range(id.level) * EARLY || !land.contains(id) {
            return;
        }
        list.push(id);
        for child in id.children().into_iter().flatten() {
            visit(eye, land, child, list);
        }
    }
    list.clear();
    for root in eye.roots() {
        visit(eye, land, root, list);
    }
    list.sort_unstable_by(|a, b| {
        let far_first = || eye.distance(*b).total_cmp(&eye.distance(*a));
        a.level.cmp(&b.level).then_with(far_first)
    });
}

/// A page that is on the GPU.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loaded {
    pub slot: u32,
    /// The lowest and the highest place, in metres.
    pub range: [f32; 2],
}

/// A quarter of a page, as the shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Patch {
    /// From the camera to the corner of the page, along x and z.
    pub corner: [f32; 2],
    /// Between two heights, in metres.
    pub spacing: f32,
    /// How deep the skirts reach.
    pub bottom: f32,
    /// The distances between which the shape changes to the next level.
    pub morph: [f32; 2],
    pub slot: u32,
    /// Which quarter: 1 is the right half, and 2 is the lower.
    pub quarter: u32,
    /// The page of the next level, whose light and layers this one turns into.
    pub next_slot: u32,
    /// Which quarter of that one this page is.
    pub next_quarter: u32,
}

/// Lists what is drawn, the nearest first. Where a page is missing, the one above stays.
///
/// Without a view, what is outside of the picture is listed as well.
pub fn select(
    eye: Eye,
    view: Option<&View>,
    loaded: &impl Fn(PageId) -> Option<Loaded>,
    list: &mut Vec<Patch>,
) {
    list.clear();
    let mut select = Select {
        eye,
        view,
        loaded,
        list,
    };
    for root in eye.roots() {
        if eye.distance(root) < range(root.level)
            && let Some(page) = loaded(root)
        {
            // The last level has nothing to turn into.
            select.page(root, page, page.range[0], [page.slot, 0]);
        }
    }
    let near = |patch: &Patch| {
        let half = patch.spacing * (PAGE_QUADS / 4) as f32;
        let [right, down] = [patch.quarter & 1, patch.quarter >> 1].map(|n| n as f32);
        let middle = |corner: f32, side: f32| corner + half * (1.0 + 2.0 * side);
        middle(patch.corner[0], right).hypot(middle(patch.corner[1], down)) - half
    };
    list.sort_unstable_by(|a, b| near(a).total_cmp(&near(b)));
}

struct Select<'a, F> {
    eye: Eye,
    view: Option<&'a View>,
    loaded: &'a F,
    list: &'a mut Vec<Patch>,
}

impl<F: Fn(PageId) -> Option<Loaded>> Select<'_, F> {
    fn page(&mut self, id: PageId, page: Loaded, bottom: f32, next: [u32; 2]) {
        let Position { sector, local } = self.eye.position;
        let from_sector = id.corner_from(sector);
        let corner = from_sector - local;
        let half = id.size() / 2.0;
        let children = id.children();
        for quarter in 0..4_u32 {
            let way = Vec3::new((quarter & 1) as f32, 0.0, (quarter >> 1) as f32) * half;
            let [low, high] = page.range;
            let size = Vec3::new(half, high - low, half);
            let middle = (from_sector + way).with_y(low) + size / 2.0;
            let is_seen = |view: &View| view.sees(sector, middle, size.length() / 2.0);
            if !self.view.is_none_or(is_seen) {
                continue;
            }
            let child = children.map(|children| children[quarter as usize]);
            let child = child.filter(|&id| self.eye.distance(id) < range(id.level));
            if let Some((id, child)) = child.and_then(|id| Some((id, (self.loaded)(id)?))) {
                self.page(id, child, bottom, [page.slot, quarter]);
                continue;
            }
            // The last level has nothing to turn into.
            let is_last = id.level + 1 == LEVELS;
            let morph = MORPH.map(|part| {
                if is_last {
                    f32::MAX
                } else {
                    part * range(id.level)
                }
            });
            self.list.push(Patch {
                corner: [corner.x, corner.z],
                spacing: id.size() / PAGE_QUADS as f32,
                bottom,
                morph,
                slot: page.slot,
                quarter,
                next_slot: next[0],
                next_quarter: next[1],
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOADED: Loaded = Loaded {
        slot: 0,
        range: [0.0, 900.0],
    };

    struct Square {
        low: [f32; 2],
        size: f32,
        patch: Patch,
    }

    fn squares(eye: Eye) -> Vec<Square> {
        let mut list = Vec::new();
        select(eye, None, &|_| Some(LOADED), &mut list);
        let square = |patch: Patch| {
            let size = patch.spacing * 64.0;
            let side = [patch.quarter & 1, patch.quarter >> 1];
            Square {
                low: [0, 1].map(|i| patch.corner[i] + side[i] as f32 * size),
                size,
                patch,
            }
        };
        list.into_iter().map(square).collect()
    }

    /// How far a place has changed to the next level, as in the shader.
    fn morph(patch: &Patch, [x, z]: [f32; 2], above: f32) -> f32 {
        let distance = Vec3::new(x, above, z).length();
        let [start, end] = patch.morph;
        ((distance - start) / (end - start)).clamp(0.0, 1.0)
    }

    #[test]
    fn patches_cover_the_ground_once_and_meet() {
        let eyes = [
            (0.0, 0.0, 2.0),
            (511.9, -300.0, 150.0),
            (77.7, 401.3, 900.0),
            (-255.5, 13.0, 5_000.0),
            (-64.0, 256.0, 20_000.0),
        ];
        for (x, z, above) in eyes {
            let position = Position::new(Sector::new(976_563, -5), Vec3::new(x, 0.0, z));
            let squares = squares(Eye { position, above });
            assert!(squares.len() < 2_000, "{}", squares.len());
            let at = |x: f32, z: f32| {
                let has = |low: f32, size: f32, v: f32| (low..low + size).contains(&v);
                let mut found = (squares.iter())
                    .filter(|s| has(s.low[0], s.size, x) && has(s.low[1], s.size, z));
                let first = found.next();
                assert!(found.next().is_none(), "covered twice at {x} {z}");
                first
            };
            let mut changes = 0;
            for square in squares
                .iter()
                .filter(|s| s.low[0].hypot(s.low[1]) < 20_000.0)
            {
                for i in 0..=64 {
                    let place = [
                        square.low[0] + square.size,
                        square.low[1] + i as f32 * square.patch.spacing,
                    ];
                    // On both sides of the edge on the right.
                    let z = place[1].clamp(square.low[1] + 0.1, square.low[1] + square.size - 0.1);
                    let next = at(place[0] + 0.5, z).expect("there is ground");
                    let [one, two] = [&square.patch, &next.patch];
                    let (fine, coarse) = if one.spacing < two.spacing {
                        (one, two)
                    } else {
                        (two, one)
                    };
                    if fine.spacing == coarse.spacing {
                        continue;
                    }
                    changes += 1;
                    assert_eq!(fine.spacing * 2.0, coarse.spacing);
                    assert_eq!(morph(fine, place, above), 1.0, "{place:?} {above}");
                    assert_eq!(morph(coarse, place, above), 0.0, "{place:?} {above}");
                }
            }
            assert!(changes > 0);
        }
    }
}
