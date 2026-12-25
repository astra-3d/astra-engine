//! The brushes.

use std::collections::HashMap;
use std::io::Result;
use std::sync::Arc;

use ae_gem_terrain::Land;
use astra_engine::prelude::*;
use astra_engine::world::SECTOR_SIZE;

use crate::footing::{Foot, Footing};
use crate::garden::{BARE, BED, Bed, ON_LAND, bed_at, wide};
use crate::grow::{Chance, square_at};
use crate::{Garden, Plant, PlantKind};

/// At most so many plants come with one touch of a brush.
const MOST: usize = 20_000;
/// Strokes that can be undone.
const STEPS: usize = 100;

/// What plants are put on.
pub enum Onto<'a> {
    /// The land. They follow it when it is shaped later.
    Land,
    /// Whatever is there. The function gets a place and says what that is.
    Any(&'a mut dyn FnMut(Position) -> Option<Surface>),
}

/// What is at a place, for [`Onto::Any`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Surface {
    /// The land. Plants follow it when it is shaped later.
    Land,
    /// Something else.
    Other {
        /// How high it is there.
        y: f32,
        /// Where it looks.
        up: Vec3,
    },
}

impl std::fmt::Debug for Onto<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Land => "Land",
            Self::Any(_) => "Any",
        })
    }
}

/// A plant in somebody's hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Taken(Plant);

type Id = (i64, i64);
type Beds = HashMap<Id, Option<Arc<Bed>>>;
/// How beds were before and after a stroke.
type Step = Vec<(Id, Arc<Bed>, Arc<Bed>)>;

/// Paints plants into a [`Garden`], and takes them away again.
#[derive(Debug)]
pub struct Gardener {
    garden: Garden,
    footing: Option<Footing>,
    /// How the beds were before the stroke that goes on.
    before: Beds,
    steps: Vec<Step>,
    undone: Vec<Step>,
    chance: Chance,
}

impl std::fmt::Debug for Chance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Chance")
    }
}

fn is_near(a: [f64; 2], b: [f64; 2], far: f64) -> bool {
    let [x, z] = [a[0] - b[0], a[1] - b[1]];
    x * x + z * z <= far * far
}

fn position(at: [f64; 2], y: f32) -> Position {
    let side = f64::from(SECTOR_SIZE);
    let sector = at.map(|v| (v / side).floor());
    let local = [0, 1].map(|i| (at[i] - (sector[i] + 0.5) * side) as f32);
    Position::new(
        Sector::new(sector[0] as i32, sector[1] as i32),
        Vec3::new(local[0], y, local[1]),
    )
}

/// The beds that a circle touches.
fn around(at: [f64; 2], radius: f64) -> impl Iterator<Item = Id> {
    let (left, top) = bed_at(at.map(|v| v - radius));
    let (right, bottom) = bed_at(at.map(|v| v + radius));
    (top..=bottom).flat_map(move |z| (left..=right).map(move |x| (x, z)))
}

impl Gardener {
    /// For a garden, and the land that it is on if there is one.
    pub fn new(garden: Garden, land: Option<Land>) -> Self {
        Self {
            chance: Chance::new(0, garden.version().0 as i64, 1),
            garden,
            footing: land.map(Footing::new),
            before: HashMap::new(),
            steps: Vec::new(),
            undone: Vec::new(),
        }
    }

    /// What it works on.
    pub fn garden(&self) -> &Garden {
        &self.garden
    }

    /// The land that it knows.
    pub fn land(&self) -> Option<&Land> {
        self.footing.as_ref().map(|footing| &footing.land)
    }

    fn beds(&self, at: [f64; 2], radius: f64) -> Result<Beds> {
        Ok(self.garden.beds(around(at, radius))?.into_iter().collect())
    }

    /// Puts changed beds into the garden, and remembers how they were.
    fn put(&mut self, new: HashMap<Id, Bed>) -> Result<()> {
        let old = self.garden.beds(new.keys().copied())?;
        for (id, bed) in old {
            self.before.entry(id).or_insert(bed);
        }
        self.garden
            .put(new.into_iter().map(|(id, bed)| (id, Arc::new(bed))));
        Ok(())
    }

    /// The ground at a place, and how a plant notes where that looks.
    fn foot(&mut self, at: [f64; 2], y: f32, on: &mut Onto<'_>) -> Result<Option<(Foot, [i8; 2])>> {
        let surface = match on {
            Onto::Land => Some(Surface::Land),
            Onto::Any(find) => find(position(at, y)),
        };
        Ok(match (surface, &mut self.footing) {
            (Some(Surface::Land), Some(footing)) => footing.at(at)?.map(|foot| (foot, ON_LAND)),
            (Some(Surface::Other { y, up }), _) => {
                let layers = [255; _];
                // Never the number that stands for land.
                let way = [up.x, up.z].map(|v| (v * 127.0).round() as i8);
                Some((Foot { y, up, layers }, way))
            }
            _ => None,
        })
    }

    fn plant(&mut self, kind: &PlantKind, at: [f64; 2], y: f32, up: [i8; 2]) -> Plant {
        let mut plant = Plant {
            place: [0; 2],
            y,
            kind: kind.id,
            model: self.chance.byte(),
            size: self.chance.byte(),
            turn: self.chance.byte(),
            up,
        };
        plant.go(at);
        plant
    }

    /// Adds plants in a circle until they are as dense as their kinds say, only where they like
    /// the ground. `strength` is the part of the missing ones that comes at once.
    ///
    /// # Errors
    ///
    /// If something cannot be read from the disk.
    pub fn paint(
        &mut self,
        at: Position,
        radius: f32,
        kinds: &[PlantKind],
        strength: f32,
        mut on: Onto<'_>,
    ) -> Result<()> {
        let middle = wide(at);
        let far = f64::from(radius);
        if let Some(footing) = &mut self.footing {
            footing.refresh();
        }
        let mut new: HashMap<Id, Vec<Plant>> = HashMap::new();
        for kind in kinds {
            let gap = f64::from(kind.gap);
            let old = self.beds(middle, far + gap)?;
            // Those that are there, in squares as large as the gap, so that few are compared.
            let square = gap.max(0.05);
            let key = |at: [f64; 2]| at.map(|v| (v / square).floor() as i64);
            let mut near: HashMap<[i64; 2], Vec<[f64; 2]>> = HashMap::new();
            let mut count = 0;
            for (id, bed) in old.iter().filter_map(|(id, bed)| Some((id, bed.as_ref()?))) {
                for plant in bed.plants.iter().filter(|plant| plant.kind == kind.id) {
                    let place = plant.at(*id);
                    count += usize::from(is_near(place, middle, far));
                    if is_near(place, middle, far + gap) {
                        near.entry(key(place)).or_default().push(place);
                    }
                }
            }
            let space = std::f32::consts::PI * radius * radius;
            let wanted = f64::from(space / 100.0 * kind.density);
            // Less than one plant in the brush is one now and then.
            let wanted =
                wanted as usize + usize::from(f64::from(self.chance.share()) < wanted.fract());
            let missing = wanted.saturating_sub(count) as f32;
            let tries = (missing * strength.clamp(0.0, 1.0)).ceil() as usize;
            for _ in 0..tries.min(MOST) {
                let way = self.chance.share() * std::f32::consts::TAU;
                let out = f64::from(self.chance.share()).sqrt() * far;
                let (sin, cos) = f64::from(way).sin_cos();
                let place = [middle[0] + cos * out, middle[1] + sin * out];
                let [x, z] = key(place);
                let is_free = gap <= 0.0
                    || (-1..=1).all(|j| {
                        (-1..=1).all(|i| {
                            let others = near.get(&[x + i, z + j]);
                            others.is_none_or(|all| all.iter().all(|o| !is_near(*o, place, gap)))
                        })
                    });
                if !is_free {
                    continue;
                }
                let Some((foot, up)) = self.foot(place, at.local.y, &mut on)? else {
                    continue;
                };
                if !kind.likes(place, &foot, self.chance.share()) {
                    continue;
                }
                let plant = self.plant(kind, place, foot.y, up);
                new.entry(bed_at(place)).or_default().push(plant);
                near.entry([x, z]).or_default().push(place);
            }
        }
        self.add(new)
    }

    fn add(&mut self, new: HashMap<Id, Vec<Plant>>) -> Result<()> {
        if new.is_empty() {
            return Ok(());
        }
        let old: Beds = self.garden.beds(new.keys().copied())?.into_iter().collect();
        let beds = new.into_iter().map(|(id, plants)| {
            let mut bed = old[&id].as_deref().cloned().unwrap_or_default();
            bed.plants.extend(plants);
            (id, bed)
        });
        self.put(beds.collect())
    }

    /// Puts one plant exactly there, whether it likes the ground or not.
    ///
    /// # Errors
    ///
    /// If something cannot be read from the disk.
    pub fn put_one(&mut self, at: Position, kind: &PlantKind, mut on: Onto<'_>) -> Result<()> {
        let place = wide(at);
        if let Some(footing) = &mut self.footing {
            footing.refresh();
        }
        let Some((foot, up)) = self.foot(place, at.local.y, &mut on)? else {
            return Ok(());
        };
        let plant = self.plant(kind, place, foot.y, up);
        self.add(HashMap::from([(bed_at(place), vec![plant])]))
    }

    /// Changes the plants in a circle. The function says what becomes of one: None if it goes.
    fn each(
        &mut self,
        at: Position,
        radius: f32,
        mut change: impl FnMut(&mut Chance, Plant) -> Option<Plant>,
    ) -> Result<()> {
        let (middle, far) = (wide(at), f64::from(radius));
        let mut new = HashMap::new();
        for (id, bed) in self.beds(middle, far)? {
            let Some(bed) = bed else { continue };
            let chance = &mut self.chance;
            let plants = bed.plants.iter().filter_map(|plant| {
                if is_near(plant.at(id), middle, far) {
                    change(chance, *plant)
                } else {
                    Some(*plant)
                }
            });
            let plants: Vec<_> = plants.collect();
            if plants != bed.plants {
                let bare = bed.bare.clone();
                new.insert(id, Bed { plants, bare });
            }
        }
        if new.is_empty() {
            return Ok(());
        }
        self.put(new)
    }

    /// Takes away the plants of some kinds in a circle. `strength` is the part of them that goes.
    /// Those that grow by themselves do not come back there until they may
    /// [`grow`](Self::let_grow) again.
    ///
    /// # Errors
    ///
    /// If something cannot be read from the disk.
    pub fn erase(
        &mut self,
        at: Position,
        radius: f32,
        kinds: &[PlantKind],
        strength: f32,
    ) -> Result<()> {
        self.each(at, radius, |chance, plant| {
            let is_meant = kinds.iter().any(|kind| kind.id == plant.kind);
            let goes = is_meant && chance.share() < strength;
            (!goes).then_some(plant)
        })?;
        self.bare(at, radius, kinds, true)
    }

    /// Lets kinds that grow by themselves do that again in a circle.
    ///
    /// # Errors
    ///
    /// If something cannot be read from the disk.
    pub fn let_grow(&mut self, at: Position, radius: f32, kinds: &[PlantKind]) -> Result<()> {
        self.bare(at, radius, kinds, false)
    }

    fn bare(
        &mut self,
        at: Position,
        radius: f32,
        kinds: &[PlantKind],
        is_bare: bool,
    ) -> Result<()> {
        let ids = kinds.iter().filter(|kind| kind.grows && kind.id < 32);
        let bits = ids.fold(0_u32, |bits, kind| bits | 1 << kind.id);
        if bits == 0 {
            return Ok(());
        }
        let (middle, far) = (wide(at), f64::from(radius));
        let mut new = HashMap::new();
        let side = (BED / BARE as i64) as f64;
        for (id, bed) in self.beds(middle, far)? {
            let mut bed = bed.as_deref().cloned().unwrap_or_default();
            let before = bed.bare.clone();
            if bed.bare.is_empty() {
                bed.bare = vec![0; BARE * BARE];
            }
            for (i, own) in bed.bare.iter_mut().enumerate() {
                let corner = [id.0, id.1].map(|v| (v * BED) as f64);
                let square = [i % BARE, i / BARE].map(|v| (v as f64 + 0.5) * side);
                let place = [corner[0] + square[0], corner[1] + square[1]];
                debug_assert_eq!(square_at(place), i);
                // A small brush reaches at least the square that it is in.
                if is_near(place, middle, far.max(side * 0.71)) {
                    *own = if is_bare { *own | bits } else { *own & !bits };
                }
            }
            if bed.bare.iter().all(|bits| *bits == 0) {
                bed.bare.clear();
            }
            if bed.bare != before {
                new.insert(id, bed);
            }
        }
        if new.is_empty() {
            return Ok(());
        }
        self.put(new)
    }

    /// Turns all plants in a circle into some of these kinds.
    ///
    /// # Errors
    ///
    /// If something cannot be read from the disk.
    pub fn change(&mut self, at: Position, radius: f32, kinds: &[PlantKind]) -> Result<()> {
        if kinds.is_empty() {
            return Ok(());
        }
        self.each(at, radius, |chance, mut plant| {
            if kinds.iter().all(|kind| kind.id != plant.kind) {
                plant.kind = kinds[usize::from(chance.byte()) % kinds.len()].id;
            }
            Some(plant)
        })
    }

    /// Takes the nearest plant in a circle into the hand.
    ///
    /// # Errors
    ///
    /// If something cannot be read from the disk.
    pub fn take(&mut self, at: Position, radius: f32) -> Result<Option<Taken>> {
        let middle = wide(at);
        let mut nearest: Option<(f64, Id, usize)> = None;
        let beds = self.beds(middle, f64::from(radius))?;
        for (id, bed) in &beds {
            let plants = bed.iter().flat_map(|bed| bed.plants.iter().enumerate());
            for (i, plant) in plants {
                let [x, z] = plant.at(*id);
                let far = (x - middle[0]).hypot(z - middle[1]);
                if far <= nearest.map_or(f64::from(radius), |(far, ..)| far) {
                    nearest = Some((far, *id, i));
                }
            }
        }
        let Some((_, id, i)) = nearest else {
            return Ok(None);
        };
        let mut bed = beds[&id].as_deref().cloned().unwrap_or_default();
        let taken = bed.plants.remove(i);
        self.put(HashMap::from([(id, bed)]))?;
        Ok(Some(Taken(taken)))
    }

    /// Puts a plant down again, which looks as before.
    ///
    /// # Errors
    ///
    /// If something cannot be read from the disk.
    pub fn put_back(&mut self, taken: Taken, at: Position, mut on: Onto<'_>) -> Result<()> {
        let place = wide(at);
        let mut plant = taken.0;
        if let Some((foot, up)) = self.foot(place, at.local.y, &mut on)? {
            (plant.y, plant.up) = (foot.y, up);
        }
        plant.go(place);
        self.add(HashMap::from([(bed_at(place), vec![plant])]))
    }

    /// Ends a stroke, which is one step to undo. Returns whether something has changed.
    pub fn finish(&mut self) -> bool {
        let before = std::mem::take(&mut self.before);
        let Ok(now) = self.garden.beds(before.keys().copied()) else {
            return false;
        };
        let step: Step = now
            .into_iter()
            .map(|(id, now)| {
                let then = before[&id].clone().unwrap_or_default();
                (id, then, now.unwrap_or_default())
            })
            .filter(|(_, then, now)| then != now)
            .collect();
        if step.is_empty() {
            return false;
        }
        self.undone.clear();
        self.steps.push(step);
        if self.steps.len() > STEPS {
            self.steps.remove(0);
        }
        true
    }

    /// Takes the last stroke back, or does it again. False if there is none.
    pub fn step(&mut self, is_back: bool) -> bool {
        self.finish();
        let (from, to) = if is_back {
            (&mut self.steps, &mut self.undone)
        } else {
            (&mut self.undone, &mut self.steps)
        };
        let Some(step) = from.pop() else {
            return false;
        };
        let beds = step.iter().map(|(id, then, now)| {
            let bed = if is_back { then } else { now };
            (*id, Arc::clone(bed))
        });
        // They can have left the memory since then.
        if self.garden.beds(step.iter().map(|(id, ..)| *id)).is_err() {
            return false;
        }
        self.garden.put(beds);
        to.push(step);
        true
    }
}
