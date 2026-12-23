//! Beds on disk.
//!
//! One file. Numbers are little-endian: the mark, the level as `f32`, the point that stands
//! for all sectors that are left out, and how many pages there are. Then for each page, in
//! order, its sector as two `i32`, how many bytes it has and their checksum, and then the
//! checksum of everything between the mark and here. The pages follow without gaps.
//!
//! A page is a 0 and one point, or a 1 and five planes: height, depth for waves, time, and
//! both bytes of the way. The depth for waves is the difference to that over gentle ground. Of
//! each number only the difference to a guess from its neighbours
//! is written, with 7 bits in a byte, and after a 0 how many more follow it.
//! Bit 1 of the tag adds a 16-bit mask and one plane of u16 heights per set bit.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use astra_engine::prelude::*;

use super::{BED_SIDE, Bed, BedPoint, MOST_CALM, MOST_HEIGHT, Page};

const MAGIC: [u8; 8] = *b"AEBED\x02\0\0";
/// The mark, the level, the point outside and the number of pages.
const HEAD: usize = 8 + 4 + 8 + 4;
const ENTRY: usize = 16;
const POINTS: usize = BED_SIDE * BED_SIDE;
/// Three bytes per coarse number plus all possible contact tiles.
const MOST_BYTES: u32 = (1 + POINTS * 5 * 3 + 2 + 16 * POINTS * 2) as u32;
/// How many pages with their own points [`Bed::open`] takes, which is 1 GB. A small damaged
/// file must not fill the memory.
const MOST_FULL: usize = 8_192;
/// Levels beyond this are damage.
const HIGHEST_LEVEL: f32 = 100_000.0;

fn bad(what: &str) -> Error {
    Error::new(ErrorKind::InvalidData, format!("the bed {what}"))
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    start: u64,
    size: u32,
    sum: u32,
}

/// A bed on disk, for worlds whose bed does not fit into memory. [`Bed::open`] is enough for
/// all others.
#[derive(Clone, Debug)]
pub struct BedFile {
    path: PathBuf,
    level: f32,
    outside: BedPoint,
    pages: HashMap<Sector, Entry>,
}

impl BedFile {
    /// Reads what a file has, but no pages.
    ///
    /// # Errors
    ///
    /// If it cannot be read, or if it is damaged or of another version.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let mut file = File::open(path)?;
        let size = file.metadata()?.len();
        Self::read_from(&mut file, size, path.into())
    }

    fn read_from(file: &mut impl Read, size: u64, path: PathBuf) -> Result<Self> {
        let mut head = [0; HEAD];
        file.read_exact(&mut head)?;
        let rest = (head.strip_prefix(&MAGIC)).ok_or_else(|| bad("is of another version"))?;
        let mut rest = Bytes(rest);
        let level = f32::from_bits(rest.u32()?);
        let outside = rest.point()?;
        let count = rest.u32()? as usize;
        // A wrong number must not make this ask for a lot of memory.
        let index = count as u64 * ENTRY as u64 + 4;
        if index > size.saturating_sub(HEAD as u64) {
            return Err(bad("is cut off"));
        }
        let mut bytes = vec![0; index as usize];
        file.read_exact(&mut bytes)?;
        let (entries, sum) = bytes.split_at(index as usize - 4);
        if Bytes(sum).u32()? != checksum(&[&head[MAGIC.len()..], entries]) {
            return Err(bad("has a damaged index"));
        }
        if !(level.abs() <= HIGHEST_LEVEL && is_valid(outside)) {
            return Err(bad("has numbers that cannot be"));
        }
        let mut entries = Bytes(entries);
        let mut pages = HashMap::with_capacity(count);
        let mut start = HEAD as u64 + index;
        let mut last = None;
        for _ in 0..count {
            let sector = Sector::new(entries.u32()? as i32, entries.u32()? as i32);
            let entry = Entry {
                start,
                size: entries.u32()?,
                sum: entries.u32()?,
            };
            if entry.size > MOST_BYTES || last.is_some_and(|last| last >= sector) {
                return Err(bad("has a damaged index"));
            }
            last = Some(sector);
            start += u64::from(entry.size);
            pages.insert(sector, entry);
        }
        if start != size {
            return Err(bad("does not have the size that it should"));
        }
        Ok(Self {
            path,
            level,
            outside,
            pages,
        })
    }

    /// A bed that has no pages yet. Put in those that [`read`](Self::read) gives.
    pub fn empty(&self) -> Bed {
        Bed {
            outside: self.outside,
            ..Bed::deep(self.level)
        }
    }

    /// All sectors with a page, in no order.
    pub fn sectors(&self) -> impl Iterator<Item = Sector> {
        self.pages.keys().copied()
    }

    /// Reads the page of a sector. None if it has none and is like all outside. This waits for
    /// the disk, so it has no place in a tick or a frame.
    ///
    /// # Errors
    ///
    /// If the file cannot be read or is damaged.
    pub fn read(&self, sector: Sector) -> Result<Option<Page>> {
        let Some(entry) = self.pages.get(&sector) else {
            return Ok(None);
        };
        let mut file = File::open(&self.path)?;
        file.seek(SeekFrom::Start(entry.start))?;
        entry.read(&mut file).map(Some)
    }
}

impl Entry {
    fn read(&self, file: &mut impl Read) -> Result<Page> {
        let mut bytes = vec![0; self.size as usize];
        file.read_exact(&mut bytes)?;
        if checksum(&[&bytes]) != self.sum {
            return Err(bad("has a damaged page"));
        }
        decode(&bytes)
    }
}

impl Bed {
    /// Reads a whole bed.
    ///
    /// # Errors
    ///
    /// If the file cannot be read, is damaged, or needs more than 1 GB. Then use [`BedFile`].
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::from_bytes(&std::fs::read(path)?)
    }

    /// Reads a whole bed from the bytes of a file.
    ///
    /// # Errors
    ///
    /// As [`open`](Self::open).
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let mut rest = bytes;
        let file = BedFile::read_from(&mut rest, bytes.len() as u64, PathBuf::new())?;
        let mut bed = file.empty();
        let mut full = 0;
        for (sector, entry) in &file.pages {
            // The size of the file was checked, so all of this is inside.
            let page = entry.read(&mut &bytes[entry.start as usize..])?;
            full += 4 * usize::from(!page.is_flat())
                + page
                    .1
                    .as_ref()
                    .map_or(0, |tiles| tiles.iter().flatten().count());
            if full > 4 * MOST_FULL {
                return Err(bad("is too large to be loaded whole"));
            }
            bed.insert(*sector, page);
        }
        Ok(bed)
    }

    /// The bytes of a file with this bed. The same bed always gives the same bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut pages: Vec<(Sector, &Page)> = self.pages().collect();
        pages.sort_unstable_by_key(|(sector, _)| *sector);
        let mut head = MAGIC.to_vec();
        head.extend(self.level.to_le_bytes());
        head.extend(self.outside.iter().flat_map(|n| n.to_le_bytes()));
        head.extend((pages.len() as u32).to_le_bytes());
        let mut data = Vec::new();
        for (sector, page) in pages {
            let start = data.len();
            encode(page, &mut data);
            let page = &data[start..];
            head.extend(sector.x.to_le_bytes());
            head.extend(sector.z.to_le_bytes());
            head.extend((page.len() as u32).to_le_bytes());
            head.extend(checksum(&[page]).to_le_bytes());
        }
        let sum = checksum(&[&head[MAGIC.len()..]]);
        head.extend(sum.to_le_bytes());
        head.extend(data);
        head
    }

    /// Writes the bed to a file. What was there is replaced.
    ///
    /// # Errors
    ///
    /// If writing fails.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        std::fs::write(path, self.to_bytes())
    }
}

/// FNV-1a. It finds damage, and not changes that somebody made on purpose.
fn checksum(parts: &[&[u8]]) -> u32 {
    let bytes = parts.iter().copied().flatten();
    bytes.fold(0x811C_9DC5, |sum, byte| {
        (sum ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    })
}

fn is_valid([height, calm, _, way]: BedPoint) -> bool {
    let is_way = !way.to_le_bytes().contains(&0x80);
    height <= MOST_HEIGHT && calm <= MOST_CALM && is_way
}

/// The depth for waves where the ground is gentle.
fn gentle(height: u16) -> u16 {
    MOST_CALM.saturating_sub(height)
}

/// The numbers of a point as they are written.
fn planes([height, calm, time, way]: BedPoint) -> [u16; 5] {
    let calm = calm.wrapping_sub(gentle(height));
    // Signed bytes, so that a small change stays small.
    let [x, z] = way.to_le_bytes().map(|byte| i16::from(byte as i8) as u16);
    [height, calm, time, x, z]
}

/// What a number probably is: as if the slope went on.
fn guess(i: usize, at: impl Fn(usize) -> u16) -> u16 {
    match (i % BED_SIDE, i / BED_SIDE) {
        (0, 0) => 0,
        (_, 0) => at(i - 1),
        (0, _) => at(i - BED_SIDE),
        _ => at(i - 1)
            .wrapping_add(at(i - BED_SIDE))
            .wrapping_sub(at(i - BED_SIDE - 1)),
    }
}

fn encode(page: &Page, bytes: &mut Vec<u8>) {
    let start = bytes.len();
    encode_base(page, bytes);
    if let Some(tiles) = &page.1 {
        bytes[start] |= 2;
        let mask = tiles
            .iter()
            .enumerate()
            .fold(0u16, |m, (i, t)| m | (u16::from(t.is_some()) << i));
        bytes.extend(mask.to_le_bytes());
        for tile in tiles.iter().flatten() {
            bytes.extend(tile.iter().flat_map(|n| n.to_le_bytes()));
        }
    }
}

fn encode_base(page: &Page, bytes: &mut Vec<u8>) {
    let points = page.points();
    if let [point] = points {
        bytes.push(0);
        bytes.extend(point.iter().flat_map(|n| n.to_le_bytes()));
        return;
    }
    bytes.push(1);
    for plane in 0..5 {
        let mut zeros = 0;
        for i in 0..POINTS {
            let guess = guess(i, |i| planes(points[i])[plane]);
            let off = planes(points[i])[plane].wrapping_sub(guess) as i16;
            if off == 0 {
                zeros += 1;
                continue;
            }
            write_zeros(&mut zeros, bytes);
            write((off << 1 ^ off >> 15) as u16, bytes);
        }
        write_zeros(&mut zeros, bytes);
    }
}

fn write_zeros(zeros: &mut u16, bytes: &mut Vec<u8>) {
    if *zeros > 0 {
        bytes.push(0);
        write(*zeros - 1, bytes);
        *zeros = 0;
    }
}

fn write(mut number: u16, bytes: &mut Vec<u8>) {
    while number > 0x7F {
        bytes.push(number as u8 | 0x80);
        number >>= 7;
    }
    bytes.push(number as u8);
}

fn decode(bytes: &[u8]) -> Result<Page> {
    let mut bytes = Bytes(bytes);
    let tag = bytes.u8()?;
    let mut page = match tag & !2 {
        0 => Page::flat(bytes.point()?),
        1 => {
            let mut points = vec![[0_u16; 4]; POINTS];
            for plane in 0..5 {
                let mut numbers = vec![0_u16; POINTS];
                let mut zeros = 0;
                for i in 0..POINTS {
                    let mut off = 0;
                    if zeros > 0 {
                        zeros -= 1;
                    } else {
                        let number = bytes.number()?;
                        off = number >> 1 ^ (number & 1).wrapping_neg();
                        if number == 0 {
                            zeros = usize::from(bytes.number()?);
                            if zeros >= POINTS - i {
                                return Err(bad("has a damaged page"));
                            }
                        }
                    }
                    numbers[i] = guess(i, |i| numbers[i]).wrapping_add(off);
                }
                for (point, number) in points.iter_mut().zip(numbers) {
                    match plane {
                        0 | 2 => point[plane] = number,
                        1 => point[1] = number.wrapping_add(gentle(point[0])),
                        _ if i8::try_from(number as i16).is_err() => {
                            return Err(bad("has numbers that cannot be"));
                        }
                        _ => point[3] |= (number & 0xFF) << (8 * (plane - 3)),
                    }
                }
            }
            Page::new(points)
        }
        _ => return Err(bad("has a page of an unknown kind")),
    };
    if tag & 2 != 0 {
        let mask = u16::from_le_bytes(bytes.take()?);
        if mask == 0 || bytes.0.len() != mask.count_ones() as usize * POINTS * 2 {
            return Err(bad("has a damaged shore"));
        }
        let mut tiles = super::Tiles::default();
        for (i, tile) in tiles.iter_mut().enumerate() {
            if mask & (1 << i) == 0 {
                continue;
            }
            let mut values = Vec::with_capacity(POINTS);
            for _ in 0..POINTS {
                let h = u16::from_le_bytes(bytes.take()?);
                if h > MOST_HEIGHT {
                    return Err(bad("has an invalid shore height"));
                }
                values.push(h);
            }
            *tile = Some(values.into());
        }
        page.1 = Some(tiles.into());
    }
    if !bytes.0.is_empty() {
        return Err(bad("has a page that is too long"));
    }
    if !page.points().iter().all(|point| is_valid(*point)) {
        return Err(bad("has numbers that cannot be"));
    }
    Ok(page)
}

/// Bytes that are read from the front.
struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (first, rest) = self
            .0
            .split_first_chunk()
            .ok_or_else(|| bad("is cut off"))?;
        self.0 = rest;
        Ok(*first)
    }

    fn u8(&mut self) -> Result<u8> {
        self.take::<1>().map(|[byte]| byte)
    }

    fn u32(&mut self) -> Result<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn point(&mut self) -> Result<BedPoint> {
        let [a, b, c, d, e, f, g, h] = self.take()?;
        Ok([[a, b], [c, d], [e, f], [g, h]].map(u16::from_le_bytes))
    }

    /// A number with 7 bits in a byte.
    fn number(&mut self) -> Result<u16> {
        let mut number = 0_u32;
        for shift in [0, 7, 14] {
            let byte = self.u8()?;
            number |= u32::from(byte & 0x7F) << shift;
            if byte < 0x80 {
                return u16::try_from(number).map_err(|_| bad("has a damaged page"));
            }
        }
        Err(bad("has a damaged page"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page whose bytes somebody made up.
    #[test]
    fn made_up_pages_are_refused() {
        // Every plane is one 0 and how many more follow.
        let plane = {
            let mut bytes = vec![0];
            write((POINTS - 1) as u16, &mut bytes);
            bytes
        };
        let page = |planes: usize| [&[1][..], &plane.repeat(planes)].concat();
        assert_eq!(decode(&page(5)).unwrap(), Page::flat([0, MOST_CALM, 0, 0]));
        assert!(decode(&page(4)).is_err());
        assert!(decode(&page(6)).is_err());
        let mut long = vec![1, 0];
        write(POINTS as u16, &mut long);
        assert!(decode(&long).is_err());
        for bytes in [
            &[][..],
            &[2],
            &[0, 1, 2],
            &[1, 0xFF, 0xFF, 0xFF, 0xFF],
            &[1, 0xFF, 0xFF, 0x7F],
        ] {
            assert!(decode(bytes).is_err(), "{bytes:?}");
        }
        // Any bytes at all give an answer, and no panic.
        let mut number = 1_u32;
        for size in 0..2_000 {
            let bytes: Vec<u8> = (0..size)
                .map(|_| {
                    number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (number >> 24) as u8 & 0x8F
                })
                .collect();
            let _ = decode(&[&[1], &bytes[..]].concat());
        }
    }

    #[test]
    fn a_shore_needs_all_the_heights_it_announces() {
        let mut bytes = Vec::new();
        encode(&Page::flat([0, MOST_CALM, 0, 0]), &mut bytes);
        bytes[0] |= 2;
        bytes.extend(1_u16.to_le_bytes());
        assert!(decode(&bytes).is_err());
        bytes.resize(bytes.len() + 2 * POINTS, 0);
        assert!(decode(&bytes).is_ok());
        let last = bytes.len() - 1;
        bytes[last] = 0xff;
        assert!(decode(&bytes).is_err());
    }

    #[test]
    fn a_wrong_count_does_not_ask_for_memory() {
        let mut bytes = Bed::deep(0.0).to_bytes();
        bytes[HEAD - 4..HEAD].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Bed::from_bytes(&bytes).is_err());
    }
}
