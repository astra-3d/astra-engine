//! Everything that somebody can walk to from where they are.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::PoisonError;

use ae_gem_physics::{Character, Collider, Footing, Physics};
use astra_engine::prelude::*;

use crate::goal::{Found, Spot};
use crate::tile::{Size, Tile, TileId};
use crate::walk::size_of;
use crate::{Paths, Traveller};

/// Nobody looks further, in metres, as that takes four times as long for twice as far.
const MOST: f32 = 40.0;

/// A place that somebody can walk to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nearby {
    /// A place on the ground.
    pub place: Position,
    /// How far it is to walk there, in metres. In an [`Area`](crate::Area) that costs more, it
    /// is more than that.
    pub walk: f32,
}

/// A tile in which it looks around.
struct Known<'a> {
    id: TileId,
    corner: Position,
    tile: &'a Tile,
    far: Vec<f32>,
}

impl Paths {
    /// All places up to some metres away that somebody can walk to, the nearest first, about
    /// one for each half metre. Passages do not count. Nothing for whoever has no character or
    /// does not stand, and as long as the ground is not known yet, which takes some ticks.
    pub fn around(&self, world: &World, who: Entity, reach: f32) -> Option<Vec<Nearby>> {
        let character = world.get::<Character>(who)?;
        let [low, high] = world.get_resource::<Physics>()?.bounds(who)?;
        let collider = world.get::<Collider>(who)?;
        let skills = world.get::<Traveller>(who).copied().unwrap_or_default();
        let lower = world.get::<Footing>(who).map_or(0.0, Footing::low);
        let size = size_of(high - low + Vec3::Y * lower, character, collider, skills);
        let feet = low + (high - low).with_y(0.0) * 0.5;
        self.flood(size, feet, reach.clamp(0.0, MOST))
    }

    /// Asks for ground that is not known yet.
    fn ask(&self, tile: TileId) {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        if !asked.contains(&tile) {
            asked.push(tile);
        }
    }

    fn flood(&self, size: Size, feet: Position, reach: f32) -> Option<Vec<Nearby>> {
        let start = match self.tiles.find(size, feet, 3, 1.0) {
            Found::Spot(spot) => spot,
            Found::Missing(tile) => {
                self.ask(tile);
                return None;
            }
            Found::Nothing => return None,
        };
        // For each tile that it gets to, how far everything in it is.
        let mut known: Vec<Known> = Vec::with_capacity(9);
        let begin = |id: TileId| {
            let tile = self.tiles.get(id)?;
            Some(Known {
                id,
                corner: id.corner(),
                tile,
                far: vec![f32::INFINITY; tile.floors.len()],
            })
        };
        known.push(begin(start.tile)?);
        known[0].far[usize::from(start.floor)] = 0.0;
        let cell = size.cell();
        let mut open = BinaryHeap::with_capacity(256);
        open.push(Reverse((0_u32, 0, start.floor)));
        let mut found = Vec::with_capacity(1024);
        let mut is_whole = true;
        while let Some(Reverse((bits, i, floor))) = open.pop() {
            let walk = f32::from_bits(bits);
            let Known {
                id, corner, tile, ..
            } = known[i];
            if walk > known[i].far[usize::from(floor)] {
                continue;
            }
            found.push(Nearby {
                place: corner + tile.floor(floor).at,
                walk,
            });
            for way in 0..8 {
                // Most of the time it stays in its tile, where nothing has to be looked up.
                let (at, next) = if let Some(next) = tile.next(floor, way) {
                    (i, next)
                } else {
                    let spot = Spot { tile: id, floor };
                    let next = match self.tiles.next(spot, way) {
                        Ok(next) => next,
                        Err(missing) => {
                            if let Some(tile) = missing {
                                is_whole = false;
                                self.ask(tile);
                            }
                            continue;
                        }
                    };
                    let at = known.iter().position(|known| known.id == next.tile);
                    let Some(at) = at.or_else(|| {
                        known.push(begin(next.tile)?);
                        Some(known.len() - 1)
                    }) else {
                        continue;
                    };
                    (at, next.floor)
                };
                let step = if way < 4 {
                    cell
                } else {
                    cell * std::f32::consts::SQRT_2
                };
                let there = &mut known[at];
                let new = walk + step * there.tile.floor(next).cost;
                let far = &mut there.far[usize::from(next)];
                if new <= reach && new < *far {
                    *far = new;
                    open.push(Reverse((new.to_bits(), at, next)));
                }
            }
        }
        is_whole.then_some(found)
    }
}
