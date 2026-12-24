//! Land on disk.
//!
//! A folder with `land.index`, one file for each sector with its pages of levels 0 to 2, and
//! one for each page of the levels above. In the file of a sector a page comes before the four
//! below it. Numbers are little-endian. All pages have the same
//! size, so the place of a page in a file follows from its name.

use std::collections::HashSet;
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use astra_engine::prelude::*;

use crate::page::{HEIGHT_SIDE, Page, PageId, SECTOR_LEVEL, WEIGHT_SIDE};

const MAGIC: [u8; 8] = *b"AELAND\x01\0";

const PAGE_BYTES: usize = 4 + HEIGHT_SIDE * HEIGHT_SIDE * 4 + WEIGHT_SIDE * WEIGHT_SIDE * 8;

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

/// Land in a folder.
#[derive(Clone, Debug)]
pub struct Land {
    folder: PathBuf,
    scale: Scale,
    /// Every page there is, of the level of sectors and above.
    pages: Arc<HashSet<PageId>>,
    /// What was changed since, in all copies.
    pub(crate) edits: crate::edits::Shared,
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
        let (sectors, []) = sectors.as_chunks::<8>() else {
            return Err(bad("is cut off"));
        };
        let sectors = sectors.iter().map(|&[a, b, c, d, e, f, g, h]| {
            Sector::new(
                i32::from_le_bytes([a, b, c, d]),
                i32::from_le_bytes([e, f, g, h]),
            )
        });
        Ok(Self::new(folder, scale, sectors))
    }

    pub(crate) fn new(
        folder: PathBuf,
        scale: Scale,
        sectors: impl IntoIterator<Item = Sector>,
    ) -> Self {
        let mut pages = HashSet::new();
        for sector in sectors {
            let mut next = Some(PageId::of_sector(sector));
            while let Some(page) = next.filter(|&page| pages.insert(page)) {
                next = page.parent();
            }
        }
        Self {
            folder,
            scale,
            pages: Arc::new(pages),
            edits: Default::default(),
        }
    }

    /// Writes the index. Without it the folder cannot be opened, so this comes last.
    pub(crate) fn write_index(&self) -> Result<()> {
        let Scale { floor, step, empty } = self.scale;
        let mut bytes = MAGIC.to_vec();
        bytes.extend([floor, step, empty].iter().flat_map(|v| v.to_le_bytes()));
        let mut sectors: Vec<PageId> = self.level(SECTOR_LEVEL).collect();
        sectors.sort_unstable();
        for page in sectors {
            bytes.extend((page.x as i32).to_le_bytes());
            bytes.extend((page.z as i32).to_le_bytes());
        }
        std::fs::write(self.folder.join("land.index"), bytes)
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
        self.pages.contains(&page)
    }

    /// All pages of a level.
    pub(crate) fn level(&self, level: u8) -> impl Iterator<Item = PageId> {
        let within = 1 << SECTOR_LEVEL.saturating_sub(level);
        let place = move |z| (0..within).map(move |x| (x, z));
        let pages = self
            .pages
            .iter()
            .filter(move |page| page.level == level.max(SECTOR_LEVEL));
        pages.flat_map(move |page| {
            (0..within).flat_map(place).map(move |(x, z)| PageId {
                level,
                x: page.x * within + x,
                z: page.z * within + z,
            })
        })
    }

    /// Reads a page, as it is after all changes. This waits for the disk, so it has no place in a tick or a frame.
    ///
    /// # Errors
    ///
    /// If the page is not in the land, or its file is damaged.
    pub fn read(&self, page: PageId) -> Result<Page> {
        if let Some(page) = self.edits().get(page) {
            return Ok((**page).clone());
        }
        let (path, place) = self.place(page);
        let mut file = match File::open(path) {
            // Nothing has been changed there yet.
            Err(e) if e.kind() == ErrorKind::NotFound && self.contains(page) => {
                return Ok(self.untouched());
            }
            file => file?,
        };
        file.seek(SeekFrom::Start(place * PAGE_BYTES as u64))?;
        let mut bytes = vec![0; PAGE_BYTES];
        file.read_exact(&mut bytes)?;
        Ok(decode(&bytes))
    }

    /// Level ground, as it is in a page without a file.
    fn untouched(&self) -> Page {
        Page::flat(self.scale.number(self.scale.empty))
    }

    /// The path of the file of a page, and how many pages come before it.
    pub(crate) fn place(&self, page: PageId) -> (PathBuf, u64) {
        place(&self.folder, page)
    }

    /// A new file for a page and those that share it.
    pub(crate) fn level_file(&self, page: PageId) -> Vec<u8> {
        let count = if page.level > SECTOR_LEVEL { 1 } else { 21 };
        let mut one = Vec::with_capacity(PAGE_BYTES);
        encode(&self.untouched(), &mut one);
        one.repeat(count)
    }

    /// Writes a page into the bytes of its file.
    pub(crate) fn put_into(bytes: &mut [u8], place: u64, page: &Page) {
        let mut own = Vec::with_capacity(PAGE_BYTES);
        encode(page, &mut own);
        let from = place as usize * PAGE_BYTES;
        if let Some(to) = bytes.get_mut(from..from + PAGE_BYTES) {
            to.copy_from_slice(&own);
        }
    }

    /// Reads a page if there is one.
    pub(crate) fn find(&self, page: PageId) -> Result<Option<Page>> {
        self.contains(page).then(|| self.read(page)).transpose()
    }

    /// Writes a page to its place. The others in the same file stay.
    pub(crate) fn write(&self, id: PageId, page: &Page) -> Result<()> {
        let (path, place) = place(&self.folder, id);
        let mut bytes = Vec::with_capacity(PAGE_BYTES);
        encode(page, &mut bytes);
        let mut options = File::options();
        let mut file = options
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        file.seek(SeekFrom::Start(place * PAGE_BYTES as u64))?;
        file.write_all(&bytes)
    }
}

/// The file of a page, and how many pages come before it.
fn place(folder: &Path, page: PageId) -> (PathBuf, u64) {
    let mut place = 0;
    let mut file = page;
    // As in a heap: the children of the page at `i` are at `4 i + 1` and after.
    let mut scale = 1;
    while file.level < SECTOR_LEVEL {
        place += scale * (1 + (file.x & 1) as u64 + 2 * (file.z & 1) as u64);
        scale *= 4;
        file = file.parent().expect("not the last level");
    }
    let PageId { level, x, z } = file;
    (folder.join(format!("{level}_{x}_{z}.land")), place)
}

fn encode(page: &Page, bytes: &mut Vec<u8>) {
    bytes.extend(page.range.iter().flat_map(|v| v.to_le_bytes()));
    bytes.extend(page.heights.iter().flat_map(|v| v.to_le_bytes()));
    bytes.extend_from_slice(bytemuck::cast_slice(&page.normals));
    for weights in &page.weights {
        bytes.extend_from_slice(weights.as_flattened());
    }
}

/// `bytes` has the length of a page.
fn decode(bytes: &[u8]) -> Page {
    let heights = HEIGHT_SIDE * HEIGHT_SIDE * 2;
    let (range, rest) = bytes.split_at(4);
    let (high, rest) = rest.split_at(heights);
    let (normals, rest) = rest.split_at(heights);
    let (first, second) = rest.split_at(rest.len() / 2);
    let numbers = |bytes: &[u8]| -> Vec<u16> {
        let pairs = bytes.as_chunks::<2>().0;
        pairs.iter().map(|&pair| u16::from_le_bytes(pair)).collect()
    };
    Page {
        range: numbers(range).try_into().expect("two numbers"),
        heights: numbers(high),
        normals: bytemuck::cast_slice(normals).to_vec(),
        weights: [first, second].map(|weights| weights.as_chunks::<4>().0.to_vec()),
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
        let mut places: Vec<u64> = ids.map(|id| place(Path::new(""), id).1).collect();
        places.sort_unstable();
        assert_eq!(places, (0..21).collect::<Vec<u64>>());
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
