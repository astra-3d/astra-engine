//! What the ground is like at a place, from the finest pages of land.

use std::collections::HashMap;
use std::io::{ErrorKind, Result};
use std::sync::Arc;

use ae_gem_terrain::{LAYERS, Land, PAGE_QUADS, Page, PageId, SPACING, WEIGHT_QUADS};
use astra_engine::prelude::*;

/// Pages that are kept, with about 100 KB each.
const PAGES: usize = 48;

/// The ground below a plant.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Foot {
    pub y: f32,
    pub up: Vec3,
    pub layers: [u8; LAYERS.len()],
}

/// Land, with the pages that were needed last.
#[derive(Debug)]
pub(crate) struct Footing {
    pub land: Land,
    version: u64,
    pages: HashMap<(i64, i64), Option<Arc<Page>>>,
}

impl Footing {
    pub fn new(land: Land) -> Self {
        Self {
            version: land.version(),
            land,
            pages: HashMap::new(),
        }
    }

    /// Takes over what was shaped since then.
    pub fn refresh(&mut self) {
        let version = self.land.version();
        if version != self.version {
            for (id, page) in self.land.changes_since(self.version) {
                if id.level == 0 {
                    self.pages.insert((id.x, id.z), Some(page));
                }
            }
            self.version = version;
        }
    }

    fn page(&mut self, x: i64, z: i64) -> Result<Option<&Page>> {
        if !self.pages.contains_key(&(x, z)) {
            if self.pages.len() >= PAGES {
                self.pages.clear();
            }
            let page = match self.land.read(PageId { level: 0, x, z }) {
                Ok(page) => Some(Arc::new(page)),
                Err(error) if error.kind() == ErrorKind::NotFound => None,
                Err(error) => return Err(error),
            };
            self.pages.insert((x, z), page);
        }
        Ok(self.pages.get(&(x, z)).and_then(|page| page.as_deref()))
    }

    /// None where there is no land, or a hole.
    pub fn at(&mut self, place: [f64; 2]) -> Result<Option<Foot>> {
        let side = PAGE_QUADS as f64 * f64::from(SPACING);
        let id = place.map(|v| (v / side).floor() as i64);
        let scale = self.land.scale();
        let Some(page) = self.page(id[0], id[1])? else {
            return Ok(None);
        };
        let own = [0, 1].map(|i| ((place[i] - id[i] as f64 * side) / f64::from(SPACING)) as f32);
        let quad = own.map(|v| (v as usize).min(PAGE_QUADS - 1));
        let [x, z] = [0, 1].map(|i| own[i] - quad[i] as f32);
        let row = PAGE_QUADS + 1;
        let first = quad[1] * row + quad[0];
        let corners = [first, first + 1, first + row, first + row + 1];
        if corners.iter().any(|i| page.is_hole(*i)) {
            return Ok(None);
        }
        // The same two triangles as in the picture.
        let [a, b, c, d] = corners.map(|i| scale.metres(page.heights[i]));
        let (across, down) = if x > z {
            (b - a, d - b)
        } else {
            (d - c, c - a)
        };
        let layer = own.map(|v| (v / 2.0).round() as usize);
        let layer = layer[1] * (WEIGHT_QUADS + 1) + layer[0];
        let mut layers = [0; LAYERS.len()];
        layers[..4].copy_from_slice(&page.weights[0][layer]);
        layers[4..].copy_from_slice(&page.weights[1][layer]);
        Ok(Some(Foot {
            y: a + across * x + down * z,
            up: Vec3::new(-across, SPACING, -down).normalize(),
            layers,
        }))
    }
}
