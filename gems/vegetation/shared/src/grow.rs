//! Which plants stand in a cell, and how.

use std::io::Result;

use ae_gem_terrain::Land;
use astra_engine::math::Affine3A;
use astra_engine::prelude::*;
use astra_engine::world::SECTOR_SIZE;

use crate::footing::{Foot, Footing};
use crate::garden::{BARE, BED, ON_LAND, bed_at};
use crate::{CellId, Garden, PlantKind};

/// A plant that stands somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Which of the models of its kind.
    pub model: usize,
    /// From the middle of the sector of its cell.
    pub matrix: Affine3A,
}

/// Numbers that look like chance and are the same everywhere.
#[derive(Clone, Copy)]
pub(crate) struct Chance(u64);

impl Chance {
    pub fn new(kind: u8, x: i64, z: i64) -> Self {
        let mut own = Self(u64::from(kind) ^ (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        own.0 = own.bits() ^ (z as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        own
    }

    pub fn bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut n = self.0;
        n = (n ^ (n >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        n ^ (n >> 31)
    }

    /// From 0 to 1, without 1.
    pub fn share(&mut self) -> f32 {
        (self.bits() >> 40) as f32 / (1 << 24) as f32
    }

    pub fn byte(&mut self) -> u8 {
        (self.bits() >> 56) as u8
    }
}

/// Hills between 0 and 1 without any order, one unit wide.
fn hills(kind: u8, x: f64, z: f64) -> f32 {
    let (left, top) = (x.floor(), z.floor());
    let smooth = |v: f64| (v * v * (3.0 - 2.0 * v)) as f32;
    let (across, down) = (smooth(x - left), smooth(z - top));
    let at = |i: i64, j: i64| {
        let mut chance = Chance::new(kind, left as i64 + i, top as i64 + j);
        // Not the numbers that say where plants stand.
        chance.bits();
        chance.share()
    };
    let row = |j| at(0, j) + (at(1, j) - at(0, j)) * across;
    row(0) + (row(1) - row(0)) * down
}

impl PlantKind {
    /// Whether it likes the ground at a place. `chance` decides where layers meet.
    pub(crate) fn likes(&self, at: [f64; 2], foot: &Foot, chance: f32) -> bool {
        let slope = foot.up.y.clamp(-1.0, 1.0).acos().to_degrees();
        let is_within = |v: f32, [low, high]: [f32; 2]| v >= low && v <= high;
        if !is_within(slope, self.slope) || !is_within(foot.y, self.height) {
            return false;
        }
        if !self.layers.is_empty() {
            let own = self
                .layers
                .iter()
                .filter_map(|i| foot.layers.get(usize::from(*i)));
            let own: u32 = own.map(|share| u32::from(*share)).sum();
            if chance * 255.0 >= own as f32 {
                return false;
            }
        }
        if self.clumps > 0.0 {
            let [x, z] = at.map(|v| v / f64::from(self.clump_size));
            // Hills are seldom very low or high, so this spreads them.
            let hill = ((hills(self.id, x, z) - 0.5) * 1.6 + 0.5).clamp(0.0, 0.999);
            if hill < self.clumps {
                return false;
            }
        }
        true
    }

    /// From one possible place to the next, and the part of that in which it is by chance.
    fn raster(&self) -> (f64, f32) {
        let step = (100.0 / self.density.max(1e-3)).sqrt().max(self.gap);
        (f64::from(step), 1.0 - self.gap / step)
    }

    fn place(&self, look: [u8; 3], at: [f32; 3], up: Vec3, mut chance: Chance) -> Placed {
        let [model, size, turn] = look;
        let part = |v: u8| f32::from(v) / 255.0;
        let size = self.size[0] + (self.size[1] - self.size[0]) * part(size);
        let up = Vec3::Y.lerp(up, self.align).normalize_or(Vec3::Y);
        let mut turned = Quat::from_rotation_arc(Vec3::Y, up);
        if self.lean > 0.0 {
            let way = chance.share() * std::f32::consts::TAU;
            let lean = (chance.share() * self.lean).to_radians();
            turned *= Quat::from_axis_angle(Vec3::new(way.cos(), 0.0, way.sin()), lean);
        }
        if self.turns {
            turned *= Quat::from_rotation_y(f32::from(turn) / 256.0 * std::f32::consts::TAU);
        }
        let place = Vec3::from(at) - up * self.sink;
        Placed {
            model: usize::from(model) % self.models.len().max(1),
            matrix: Affine3A::from_scale_rotation_translation(Vec3::splat(size), turned, place),
        }
    }
}

/// Says which plants stand where. It reads the disk, so it belongs into a thread.
#[derive(Debug)]
pub struct Grower {
    garden: Garden,
    footing: Option<Footing>,
}

impl Grower {
    /// For a garden, and the land that it is on if there is one.
    pub fn new(garden: Garden, land: Option<Land>) -> Self {
        Self {
            garden,
            footing: land.map(Footing::new),
        }
    }

    /// All plants of a kind in a cell: those that were painted, and those that grow there.
    ///
    /// # Errors
    ///
    /// If a file cannot be read.
    pub fn cell(&mut self, kind: &PlantKind, cell: CellId) -> Result<Vec<Placed>> {
        let mut all = Vec::new();
        let sector = cell.sector();
        let side = f64::from(SECTOR_SIZE);
        let middle = [sector.x, sector.z].map(|v| (f64::from(v) + 0.5) * side);
        let own =
            |at: [f64; 2], y: f32| [(at[0] - middle[0]) as f32, y, (at[1] - middle[1]) as f32];
        if let Some(footing) = &mut self.footing {
            footing.refresh();
        }
        let beds = self.garden.beds(cell.beds())?;
        for (id, bed) in &beds {
            let Some(bed) = bed else { continue };
            for plant in bed.plants.iter().filter(|plant| plant.kind == kind.id) {
                let at = plant.at(*id);
                let (mut y, mut up) = (plant.y, Vec3::Y);
                if plant.up == ON_LAND {
                    // One over a hole, or beside the land, stays where the ground was.
                    if let Some(footing) = &mut self.footing
                        && let Some(foot) = footing.at(at)?
                    {
                        (y, up) = (foot.y, foot.up);
                    }
                } else {
                    let [x, z] = plant.up.map(|v| f32::from(v) / 127.0);
                    up = Vec3::new(x, (1.0 - x * x - z * z).max(0.0).sqrt(), z);
                }
                let [x, z] = plant.place;
                let chance = Chance::new(kind.id, x.into(), z.into());
                let look = [plant.model, plant.size, plant.turn];
                all.push(kind.place(look, own(at, y), up, chance));
            }
        }
        let Some(footing) = self.footing.as_mut().filter(|_| kind.grows) else {
            return Ok(all);
        };
        if kind.density <= 0.0 {
            return Ok(all);
        }
        let (step, loose) = kind.raster();
        let first = cell.corner();
        let last = first.map(|v| v + f64::from(cell.side()));
        let [xs, zs] = [0, 1].map(|i| {
            let span = [first[i], last[i]].map(|v| (v / step).floor() as i64);
            span[0]..=span[1]
        });
        let width = 1_i64 << cell.size;
        for j in zs {
            for i in xs.clone() {
                let mut chance = Chance::new(kind.id, i, j);
                let at = [i, j].map(|v| (v as f64 + f64::from(chance.share() * loose)) * step);
                if (0..2).any(|i| at[i] < first[i] || at[i] >= last[i]) {
                    continue;
                }
                let (x, z) = bed_at(at);
                let bed = (z - (cell.z << cell.size)) * width + x - (cell.x << cell.size);
                if let Some((_, Some(bed))) = beds.get(bed as usize)
                    && is_bare(&bed.bare, at, kind.id)
                {
                    continue;
                }
                let Some(foot) = footing.at(at)? else {
                    continue;
                };
                if !kind.likes(at, &foot, chance.share()) {
                    continue;
                }
                let look = [chance.byte(), chance.byte(), chance.byte()];
                all.push(kind.place(look, own(at, foot.y), foot.up, chance));
            }
        }
        Ok(all)
    }
}

/// The square of a bed that a place is in.
pub(crate) fn square_at(at: [f64; 2]) -> usize {
    let bed = BED as f64;
    let [x, z] = at.map(|v| (v.rem_euclid(bed) / bed * BARE as f64) as usize);
    z.min(BARE - 1) * BARE + x.min(BARE - 1)
}

fn is_bare(bare: &[u32], at: [f64; 2], kind: u8) -> bool {
    let bits = bare.get(square_at(at)).copied().unwrap_or(0);
    kind < 32 && bits >> kind & 1 == 1
}
