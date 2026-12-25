//! Land on disk.
//!
//! A folder with `land.index`, which lists the sectors in rows, and files with up to 21 pages each:
//! one page, the four below it, and the sixteen below those. A table at the beginning says where
//! each is. Numbers are little-endian.
//!
//! A page that is not in its file is made from the one above it. So a file holds no more than
//! somebody knew about the ground, and land without any files is level.

use std::collections::{HashSet, VecDeque};
use std::fs::File;
use std::io::{Error, ErrorKind, Result, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use astra_engine::prelude::*;

use crate::Area;
use crate::finer::finer;
use crate::pack::{Block, pack, unpack};
use crate::page::{Page, PageId, SECTOR_LEVEL};

const MAGIC: [u8; 8] = *b"AELAND\x02\0";

/// So many sectors land can have, which is as large as Europe.
pub(crate) const MOST_SECTORS: usize = 10_000_000;
/// So many levels are in the same files.
const DEEP: u8 = 3;
/// So many coarse pages are kept to make finer ones from them.
const MEMORY: usize = 64;

/// Pages that were read or made not long ago, from this version of the land.
#[derive(Debug, Default)]
struct Memory {
    version: u64,
    pages: VecDeque<(PageId, Option<Arc<Page>>)>,
}

/// What the numbers in pages mean. It is the same in the whole world, so that pages meet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    /// The height of 0, in metres.
    pub floor: f32,
    /// The height between two numbers, in metres.
    pub step: f32,
    /// The height of the ground where there is no land, in metres.
    pub empty: f32,
}

impl Scale {
    /// The finest scale that has room for heights from `low` to `high`.
    ///
    /// The step is a power of two between 1/64 m and 1 m.
    pub fn for_range(low: f32, high: f32) -> Self {
        let floor = low.floor();
        let steps = (0..=6).rev().map(|n| 0.5_f32.powi(n));
        let step = steps
            .into_iter()
            .find(|step| (high - floor) / step <= 65_535.0);
        Self {
            floor,
            step: step.unwrap_or(1.0),
            empty: 0.0_f32.clamp(floor, high.max(floor)),
        }
    }

    /// The number for a height. Heights without a number get the nearest one that exists.
    pub fn number(&self, metres: f32) -> u16 {
        ((metres - self.floor) / self.step).round() as u16
    }

    /// The height of a number.
    pub fn metres(&self, number: u16) -> f32 {
        self.floor + f32::from(number) * self.step
    }
}

/// Adds sectors, and the pages above them.
pub(crate) fn add(pages: &mut HashSet<PageId>, sectors: impl IntoIterator<Item = Sector>) {
    for sector in sectors {
        let mut next = Some(PageId::of_sector(sector));
        while let Some(page) = next.filter(|&page| pages.insert(page)) {
            next = page.parent();
        }
    }
}

/// Land in a folder.
#[derive(Clone, Debug)]
pub struct Land {
    folder: PathBuf,
    scale: Scale,
    /// The pages that there are, and what was changed since, in all copies.
    pub(crate) edits: crate::edits::Shared,
    memory: Arc<Mutex<Memory>>,
}

impl Land {
    /// Opens land that was [cooked](crate::cook) into this folder. Reads only the index.
    ///
    /// # Errors
    ///
    /// If there is none, or if its index is damaged or of another version.
    pub fn open(folder: impl Into<PathBuf>) -> Result<Self> {
        let folder = folder.into();
        let bytes = std::fs::read(folder.join("land.index"))?;
        let bad = |what| Error::new(ErrorKind::InvalidData, format!("land.index {what}"));
        let rest = (bytes.strip_prefix(&MAGIC)).ok_or_else(|| bad("is of another version"))?;
        let (scale, sectors) = rest.split_at_checked(12).ok_or_else(|| bad("is cut off"))?;
        let number = |i: usize| f32::from_le_bytes(scale[i * 4..i * 4 + 4].try_into().unwrap());
        let scale = Scale {
            floor: number(0),
            step: number(1),
            empty: number(2),
        };
        let (rows, []) = sectors.as_chunks::<12>() else {
            return Err(bad("is cut off"));
        };
        let mut sectors = Vec::new();
        for row in rows {
            let number = |i: usize| i32::from_le_bytes(row[i..i + 4].try_into().expect("four"));
            let (x, z, count) = (number(0), number(4), number(8));
            // A sector less, as the last one has to have a number too.
            let last = x.checked_add(count - 1).filter(|_| count > 0);
            let last = last.ok_or_else(|| bad("does not make sense"))?;
            if sectors.len() + count as usize > MOST_SECTORS {
                return Err(bad("lists too much land"));
            }
            sectors.extend((x..=last).map(|x| Sector::new(x, z)));
        }
        Ok(Self::new(folder, scale, sectors))
    }

    pub(crate) fn new(
        folder: PathBuf,
        scale: Scale,
        sectors: impl IntoIterator<Item = Sector>,
    ) -> Self {
        let mut pages = HashSet::new();
        add(&mut pages, sectors);
        Self {
            folder,
            scale,
            edits: Arc::new(crate::edits::Edits::new(pages).into()),
            memory: Arc::default(),
        }
    }

    /// Writes the index. Without it the folder cannot be opened, so this comes last.
    pub(crate) fn write_index(&self) -> Result<()> {
        let Scale { floor, step, empty } = self.scale;
        let mut bytes = MAGIC.to_vec();
        bytes.extend([floor, step, empty].iter().flat_map(|v| v.to_le_bytes()));
        let mut sectors: Vec<PageId> = self.level(SECTOR_LEVEL).collect();
        sectors.sort_unstable_by_key(|page| (page.z, page.x));
        for row in sectors.chunk_by(|a, b| a.z == b.z && a.x + 1 == b.x) {
            let numbers = [row[0].x as i32, row[0].z as i32, row.len() as i32];
            bytes.extend(numbers.iter().flat_map(|n| n.to_le_bytes()));
        }
        // A crash in the middle leaves the old one.
        let new = self.folder.join("land.new");
        std::fs::write(&new, bytes)?;
        std::fs::rename(new, self.folder.join("land.index"))
    }

    /// The smallest rectangle with all sectors. None if there are none.
    pub fn bounds(&self) -> Option<Area> {
        let mut all = self.level(SECTOR_LEVEL);
        let first = all.next()?;
        let start = ([first.x, first.z], [first.x, first.z]);
        let (low, high) = all.fold(start, |(low, high), page| {
            let low = [low[0].min(page.x), low[1].min(page.z)];
            (low, [high[0].max(page.x), high[1].max(page.z)])
        });
        Some(Area {
            first: Sector::new(low[0] as i32, low[1] as i32),
            size: [0, 1].map(|i| (high[i] - low[i] + 1) as u32),
        })
    }

    /// The folder with its files.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Whether another one is a copy of this, so that both have the same changes.
    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.edits, &other.edits)
    }

    /// How many sectors there are, of a bit more than a square kilometre each.
    pub fn sectors(&self) -> usize {
        let pages = self.edits().sectors();
        pages.iter().filter(|p| p.level == SECTOR_LEVEL).count()
    }

    /// What the numbers in its pages mean.
    pub fn scale(&self) -> Scale {
        self.scale
    }

    /// Whether there is any land in a page.
    pub fn contains(&self, mut page: PageId) -> bool {
        while page.level < SECTOR_LEVEL {
            page = page.parent().expect("not the last level");
        }
        self.edits().has(page)
    }

    /// All pages of a level.
    pub(crate) fn level(&self, level: u8) -> impl Iterator<Item = PageId> {
        let within = 1 << SECTOR_LEVEL.saturating_sub(level);
        let place = move |z| (0..within).map(move |x| (x, z));
        let pages = self.edits().sectors();
        let mut pages: Vec<_> = pages.iter().copied().collect();
        pages.retain(|page| page.level == level.max(SECTOR_LEVEL));
        pages.into_iter().flat_map(move |page| {
            (0..within).flat_map(place).map(move |(x, z)| PageId {
                level,
                x: page.x * within + x,
                z: page.z * within + z,
            })
        })
    }

    /// Reads a page, as it is after all changes. This waits for the disk, so it has no place in a
    /// tick or a frame.
    ///
    /// # Errors
    ///
    /// If the page is not in the land, or its file is damaged.
    pub fn read(&self, page: PageId) -> Result<Page> {
        if !self.contains(page) {
            let text = format!("there is no land in {page:?}");
            return Err(Error::new(ErrorKind::NotFound, text));
        }
        let known = self.known(page)?;
        Ok(known.map_or_else(|| self.untouched(), Arc::unwrap_or_clone))
    }

    /// A page from changes, a file, or the page above. None if nobody has said anything about the
    /// ground there, on any level.
    fn known(&self, id: PageId) -> Result<Option<Arc<Page>>> {
        if let Some(page) = self.changed(id) {
            return Ok(Some(page));
        }
        if let Some(page) = self.stored(id)? {
            return Ok(Some(Arc::new(page)));
        }
        let Some(parent) = id.parent() else {
            return Ok(None);
        };
        let version = self.version();
        let memory = || self.memory.lock().unwrap_or_else(PoisonError::into_inner);
        let remembered = {
            let mut memory = memory();
            if memory.version != version {
                memory.pages.clear();
                memory.version = version;
            }
            let found = memory.pages.iter().find(|(id, _)| *id == parent);
            found.map(|(_, page)| page.clone())
        };
        let coarse = match remembered {
            Some(page) => page,
            None => {
                let page = self.known(parent)?;
                let mut memory = memory();
                if memory.version == version {
                    memory.pages.push_back((parent, page.clone()));
                    if memory.pages.len() > MEMORY {
                        memory.pages.pop_front();
                    }
                }
                page
            }
        };
        Ok(coarse.map(|coarse| Arc::new(finer(id, &coarse, self.scale))))
    }

    /// A page from its file. None if it is not in there.
    fn stored(&self, id: PageId) -> Result<Option<Page>> {
        let (path, place) = self.place(id);
        let mut file = match File::open(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            file => file?,
        };
        let packed = Block::read_one(&mut file, place)?;
        packed
            .map(|packed| unpack(&packed, self.scale, id.level))
            .transpose()
    }

    /// Whether a page is not made from the one above it.
    pub(crate) fn has_file(&self, id: PageId) -> Result<bool> {
        if self.changed(id).is_some() {
            return Ok(true);
        }
        let (path, place) = self.place(id);
        match File::open(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
            file => Ok(Block::read_one(&mut file?, place)?.is_some()),
        }
    }

    /// Level ground, as it is where nothing is known.
    fn untouched(&self) -> Page {
        Page::flat(self.scale.number(self.scale.empty))
    }

    /// The path of the file of a page, and its place among the pages in there.
    pub(crate) fn place(&self, page: PageId) -> (PathBuf, usize) {
        let PageId { level, x, z } = block_of(page);
        let mut place = 0;
        // As in a heap: the children of the page at `i` are at `4 i + 1` and after.
        for up in (0..level - page.level).rev() {
            let side = |v: i64| (v >> up & 1) as usize;
            place = place * 4 + 1 + side(page.x) + 2 * side(page.z);
        }
        let name = format!("{level}_{x}_{z}.land");
        (self.folder.join(name), place)
    }

    /// Reads a page if there is one.
    pub(crate) fn find(&self, page: PageId) -> Result<Option<Page>> {
        self.contains(page).then(|| self.read(page)).transpose()
    }

    /// Writes pages into the file that they share, whose others stay.
    pub(crate) fn write<'a>(
        &self,
        pages: impl IntoIterator<Item = (PageId, &'a Page)>,
    ) -> Result<()> {
        let mut block = Block::default();
        let mut file = None;
        for (id, page) in pages {
            let (path, place) = self.place(id);
            if file.is_none() {
                match std::fs::read(&path) {
                    Ok(bytes) => block = Block::from_bytes(&bytes)?,
                    Err(e) if e.kind() == ErrorKind::NotFound => {}
                    Err(e) => return Err(e),
                }
                file = Some(path);
            }
            block.0[place] = pack(page, self.scale, id.level)?;
        }
        let Some(path) = file else { return Ok(()) };
        // A crash in the middle leaves the old one.
        let new = path.with_extension("new");
        let mut file = File::create(&new)?;
        file.write_all(&block.to_bytes())?;
        file.sync_data()?;
        drop(file);
        std::fs::rename(&new, &path)
    }
}

/// The page that a file has its name from. Its level may be one that no land has.
pub(crate) fn block_of(page: PageId) -> PageId {
    let level = page.level / DEEP * DEEP + DEEP - 1;
    let up = level - page.level;
    PageId {
        level,
        x: page.x >> up,
        z: page.z >> up,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_of_a_sector_has_its_own_place() {
        let land = Land::new(
            PathBuf::new(),
            Scale::for_range(0.0, 1.0),
            [Sector::new(-3, 7)],
        );
        let ids = (0..=SECTOR_LEVEL).flat_map(|level| land.level(level));
        let mut places: Vec<usize> = ids.map(|id| land.place(id).1).collect();
        places.sort_unstable();
        assert_eq!(places, (0..21).collect::<Vec<_>>());
    }

    #[test]
    fn scales_are_as_fine_as_there_is_room_for() {
        let low = Scale::for_range(-20.5, 900.0);
        assert_eq!((low.floor, low.step, low.empty), (-21.0, 1.0 / 64.0, 0.0));
        let high = Scale::for_range(100.0, 9_000.0);
        assert_eq!((high.step, high.empty), (0.25, 100.0));
        for scale in [low, high] {
            let metres = scale.metres(scale.number(777.3));
            assert!((metres - 777.3).abs() <= scale.step / 2.0);
        }
        assert_eq!((low.number(-1e6), low.number(1e6)), (0, u16::MAX));
    }
}
