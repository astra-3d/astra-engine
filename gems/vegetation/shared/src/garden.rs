//! All plants that somebody has painted, and the kinds of plants.

use std::collections::{BTreeSet, HashMap};
use std::io::Result;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use astra_engine::prelude::*;
use astra_engine::world::SECTOR_SIZE;

use crate::{PlantKind, files};

/// The length of the smallest cells, in metres.
pub(crate) const BED: i64 = 32;
/// Beds along the side of a sector.
pub(crate) const BEDS: i64 = SECTOR_SIZE as i64 / BED;
/// Squares along the side of a bed in which nothing grows by itself, if somebody wants that.
pub(crate) const BARE: usize = 8;
/// Steps of a place in a metre.
const STEPS: f64 = 64.0;
/// So many sectors stay in the memory, apart from those that are not saved.
const SECTORS: usize = 64;

/// A square of ground with a power of two times 32 m on each side, up to 256 m.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellId {
    /// The length of its sides is 32 m, times two to the power of this.
    pub size: u8,
    /// Cells of this size to the right of the corner of the sector at the origin.
    pub x: i64,
    /// Cells of this size towards the viewer.
    pub z: i64,
}

impl CellId {
    /// The cell of this size that a place is in.
    pub fn at(at: Position, size: u8) -> Self {
        let side = (BED << size) as f32;
        let along = |sector: i32, local: f32| {
            let half = SECTOR_SIZE / 2.0;
            i64::from(sector) * (BEDS >> size) + ((local + half) / side).floor() as i64
        };
        Self {
            size,
            x: along(at.sector.x, at.local.x),
            z: along(at.sector.z, at.local.z),
        }
    }

    /// The length of a side, in metres.
    pub fn side(self) -> f32 {
        (BED << self.size) as f32
    }

    /// The sector that it is in.
    pub fn sector(self) -> Sector {
        let along = |v: i64| ((v << self.size).div_euclid(BEDS)) as i32;
        Sector::new(along(self.x), along(self.z))
    }

    /// Its corner with the lowest x and z, from the corner of the sector at the origin.
    pub(crate) fn corner(self) -> [f64; 2] {
        [self.x, self.z].map(|v| ((v << self.size) * BED) as f64)
    }

    /// The beds in it.
    pub(crate) fn beds(self) -> impl Iterator<Item = (i64, i64)> {
        let side = 1_i64 << self.size;
        let (x, z) = (self.x << self.size, self.z << self.size);
        (0..side).flat_map(move |j| (0..side).map(move |i| (x + i, z + j)))
    }
}

/// A place in metres from the corner of the sector at the origin.
pub(crate) fn wide(at: Position) -> [f64; 2] {
    let along = |sector: i32, local: f32| {
        (f64::from(sector) + 0.5) * f64::from(SECTOR_SIZE) + f64::from(local)
    };
    [
        along(at.sector.x, at.local.x),
        along(at.sector.z, at.local.z),
    ]
}

pub(crate) fn bed_at([x, z]: [f64; 2]) -> (i64, i64) {
    let along = |v: f64| (v / BED as f64).floor() as i64;
    (along(x), along(z))
}

/// One that was painted. What it looks like comes from its kind and these numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plant {
    /// Steps of 1/64 m from the corner of the sector.
    pub(crate) place: [u16; 2],
    /// Its height, if it stands on something else than land.
    pub(crate) y: f32,
    /// The id of its [`PlantKind`].
    pub kind: u8,
    /// Which model, how large, and which way it looks: all by chance, or by hand.
    pub(crate) model: u8,
    pub(crate) size: u8,
    pub(crate) turn: u8,
    /// Where the ground below it looks, or [`ON_LAND`].
    pub(crate) up: [i8; 2],
}

/// This one stands on the land, wherever that is.
pub(crate) const ON_LAND: [i8; 2] = [i8::MIN; 2];

impl Plant {
    /// Puts it somewhere. The place has to be in the bed that it goes to.
    pub(crate) fn go(&mut self, [x, z]: [f64; 2]) {
        let side = f64::from(SECTOR_SIZE);
        self.place = [x, z].map(|v| (v.rem_euclid(side) * STEPS) as u16);
    }

    /// Its place, from the corner of the sector at the origin.
    pub(crate) fn at(&self, bed: (i64, i64)) -> [f64; 2] {
        let along = |bed: i64, own: u16| {
            (bed.div_euclid(BEDS) * SECTOR_SIZE as i64) as f64 + f64::from(own) / STEPS
        };
        [along(bed.0, self.place[0]), along(bed.1, self.place[1])]
    }
}

/// What is in a square of 32 m.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Bed {
    pub plants: Vec<Plant>,
    /// For squares of 4 m, a bit for each of the first 32 kinds that does not grow there by
    /// itself. Empty if all do.
    pub bare: Vec<u32>,
}

impl Bed {
    pub fn is_empty(&self) -> bool {
        self.plants.is_empty() && self.bare.iter().all(|bits| *bits == 0)
    }
}

/// A place, and what is there.
pub(crate) type Found = ((i64, i64), Option<Arc<Bed>>);
pub(crate) type Beds = HashMap<(i64, i64), Arc<Bed>>;

#[derive(Debug, Default)]
struct Loaded {
    beds: Beds,
    used: u64,
    is_unsaved: bool,
}

#[derive(Debug, Default)]
struct State {
    kinds: Arc<Vec<PlantKind>>,
    /// Goes up when a kind changes.
    kinds_version: u64,
    are_kinds_unsaved: bool,
    sectors: HashMap<Sector, Loaded>,
    clock: u64,
    version: u64,
    /// Beds that have changed while the program ran, with the version.
    changed: HashMap<(i64, i64), u64>,
}

/// The plants of a world, in a folder. All copies of it are the same one.
#[derive(Clone, Debug)]
pub struct Garden {
    folder: Arc<PathBuf>,
    state: Arc<RwLock<State>>,
}

impl Garden {
    /// Makes one without plants, in a folder that is empty or not there yet.
    ///
    /// # Errors
    ///
    /// If there is one already, or the folder cannot be written.
    pub fn create(folder: impl AsRef<Path>, kinds: Vec<PlantKind>) -> Result<Self> {
        let folder = folder.as_ref();
        std::fs::create_dir_all(folder)?;
        if folder.read_dir()?.next().is_some() {
            return Err(std::io::ErrorKind::DirectoryNotEmpty.into());
        }
        let own = Self::new(folder, kinds);
        files::write_kinds(folder, &own.kinds())?;
        Ok(own)
    }

    /// Opens one. Only the kinds are read now.
    ///
    /// # Errors
    ///
    /// If it is not there, or damaged.
    pub fn open(folder: impl AsRef<Path>) -> Result<Self> {
        let folder = folder.as_ref();
        Ok(Self::new(folder, files::read_kinds(folder)?))
    }

    fn new(folder: &Path, kinds: Vec<PlantKind>) -> Self {
        let mut all = Vec::new();
        let mut known = BTreeSet::new();
        for kind in kinds {
            if known.insert(kind.id) {
                all.push(kind.sound());
            }
        }
        let state = State {
            kinds: Arc::new(all),
            ..State::default()
        };
        Self {
            folder: Arc::new(folder.into()),
            state: Arc::new(RwLock::new(state)),
        }
    }

    /// Where its files are.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Whether this is a copy of another one.
    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.state, &other.state)
    }

    fn state(&self) -> RwLockReadGuard<'_, State> {
        self.state.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn state_mut(&self) -> RwLockWriteGuard<'_, State> {
        self.state.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// All kinds of plants, in the order in which people see them.
    pub fn kinds(&self) -> Arc<Vec<PlantKind>> {
        Arc::clone(&self.state().kinds)
    }

    /// Changes the kinds. All plants of a kind follow its values.
    pub fn set_kinds(&self, kinds: Vec<PlantKind>) {
        let kinds: Vec<_> = kinds.into_iter().map(PlantKind::sound).collect();
        let mut state = self.state_mut();
        if *state.kinds != kinds {
            state.kinds = Arc::new(kinds);
            state.kinds_version += 1;
            state.are_kinds_unsaved = true;
        }
    }

    /// A number for a new kind. None if there are 256 already.
    pub fn free_id(&self) -> Option<u8> {
        let kinds = self.kinds();
        (0..=u8::MAX).find(|id| kinds.iter().all(|kind| kind.id != *id))
    }

    /// Goes up with every plant that comes or goes while the program runs, and the second number
    /// with every change of a kind.
    pub fn version(&self) -> (u64, u64) {
        let state = self.state();
        (state.version, state.kinds_version)
    }

    /// The cells of a size in which plants have come or gone since a version.
    pub fn changes_since(&self, version: u64, size: u8) -> BTreeSet<CellId> {
        let state = self.state();
        let new = state.changed.iter().filter(|(_, then)| **then > version);
        new.map(|((x, z), _)| CellId {
            size,
            x: x >> size,
            z: z >> size,
        })
        .collect()
    }

    fn sector_of((x, z): (i64, i64)) -> Sector {
        Sector::new(x.div_euclid(BEDS) as i32, z.div_euclid(BEDS) as i32)
    }

    /// Beds, which are read from the disk if they are not here. None for those without anything.
    pub(crate) fn beds(&self, ids: impl Iterator<Item = (i64, i64)>) -> Result<Vec<Found>> {
        let mut all = Vec::new();
        for id in ids {
            let sector = Self::sector_of(id);
            let known = {
                let state = self.state();
                let sector = state.sectors.get(&sector);
                sector.map(|sector| sector.beds.get(&id).cloned())
            };
            let bed = match known {
                Some(bed) => bed,
                None => {
                    self.load(sector)?;
                    let state = self.state();
                    let sector = state.sectors.get(&sector);
                    sector.and_then(|sector| sector.beds.get(&id).cloned())
                }
            };
            all.push((id, bed));
        }
        Ok(all)
    }

    fn load(&self, sector: Sector) -> Result<()> {
        // Nobody waits for the disk while the lock is held.
        let beds = files::read_sector(&self.folder, sector)?;
        let mut state = self.state_mut();
        state.clock += 1;
        let used = state.clock;
        state.sectors.entry(sector).or_insert(Loaded {
            beds,
            used,
            is_unsaved: false,
        });
        while state.sectors.len() > SECTORS {
            let saved = state.sectors.iter().filter(|(_, own)| !own.is_unsaved);
            let Some((oldest, _)) = saved.min_by_key(|(_, own)| own.used) else {
                break;
            };
            let oldest = *oldest;
            if oldest == sector {
                break;
            }
            state.sectors.remove(&oldest);
        }
        Ok(())
    }

    /// Puts beds in place of those that are there. Their sectors have to be loaded.
    pub(crate) fn put(&self, beds: impl IntoIterator<Item = ((i64, i64), Arc<Bed>)>) {
        let mut state = self.state_mut();
        state.version += 1;
        let version = state.version;
        for (id, bed) in beds {
            let own = state.sectors.entry(Self::sector_of(id)).or_default();
            own.is_unsaved = true;
            if bed.is_empty() {
                own.beds.remove(&id);
            } else {
                own.beds.insert(id, bed);
            }
            state.changed.insert(id, version);
        }
    }

    /// Whether something has changed that is not in the files yet.
    pub fn is_unsaved(&self) -> bool {
        let state = self.state();
        state.are_kinds_unsaved || state.sectors.values().any(|own| own.is_unsaved)
    }

    /// Writes what has changed. A crash in the middle leaves each file as it was or as it should
    /// be.
    ///
    /// # Errors
    ///
    /// If a file cannot be written. What is not written stays unsaved.
    pub fn save(&self) -> Result<()> {
        let (kinds, sectors) = {
            let mut state = self.state_mut();
            let kinds = std::mem::take(&mut state.are_kinds_unsaved);
            let kinds = kinds.then(|| Arc::clone(&state.kinds));
            let all = state.sectors.iter_mut().filter(|(_, own)| own.is_unsaved);
            let all = all.map(|(id, own)| {
                own.is_unsaved = false;
                (*id, own.beds.clone())
            });
            (kinds, all.collect::<Vec<_>>())
        };
        let mut result = Ok(());
        if let Some(kinds) = kinds
            && let Err(error) = files::write_kinds(&self.folder, &kinds)
        {
            self.state_mut().are_kinds_unsaved = true;
            result = Err(error);
        }
        for (sector, beds) in sectors {
            if let Err(error) = files::write_sector(&self.folder, sector, &beds) {
                self.state_mut()
                    .sectors
                    .entry(sector)
                    .or_default()
                    .is_unsaved = true;
                result = Err(error);
            }
        }
        result
    }
}
