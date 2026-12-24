//! How pages are written: small, without losing anything.
//!
//! Every number is written as the difference to what those beside it make likely, which is close
//! to 0 on most ground. Then a common method makes that shorter.

use std::io::{Error, ErrorKind, Read, Result, Write};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;

use crate::page::{HEIGHT_SIDE, WEIGHT_SIDE, slope_normal};
use crate::{PAGE_QUADS, Page, SPACING, Scale};

const HEIGHTS: usize = HEIGHT_SIDE * HEIGHT_SIDE;
const WEIGHTS: usize = WEIGHT_SIDE * WEIGHT_SIDE;
/// So many bytes a page has before it is made shorter.
pub(crate) const FULL: usize = HEIGHTS * 4 + WEIGHTS * 8;

/// What the slopes of heights say, from those beside a place. None at the edges, as the heights
/// behind them are in another page.
fn likely_normal(heights: &[u16], i: usize, times: f32) -> Option<[i8; 2]> {
    let (x, z) = (i % HEIGHT_SIDE, i / HEIGHT_SIDE);
    let is_inside = |v: usize| v > 0 && v < PAGE_QUADS;
    if !is_inside(x) || !is_inside(z) {
        return None;
    }
    let slope =
        |low: usize, high: usize| (f32::from(heights[low]) - f32::from(heights[high])) * times;
    Some(slope_normal(
        slope(i - 1, i + 1),
        slope(i - HEIGHT_SIDE, i + HEIGHT_SIDE),
    ))
}

fn times(scale: Scale, level: u8) -> f32 {
    scale.step / (2.0 * SPACING * (1_u32 << level) as f32)
}

/// What a height is likely to be: the plane through three that are known.
fn likely_height(heights: &[u16], i: usize) -> u16 {
    let (x, z) = (i % HEIGHT_SIDE, i / HEIGHT_SIDE);
    match (x, z) {
        (0, 0) => 0,
        (_, 0) => heights[i - 1],
        (0, _) => heights[i - HEIGHT_SIDE],
        _ => {
            let (left, up) = (heights[i - 1], heights[i - HEIGHT_SIDE]);
            left.wrapping_add(up)
                .wrapping_sub(heights[i - HEIGHT_SIDE - 1])
        }
    }
}

/// Small numbers for those near 0, on both sides.
fn fold(value: u16) -> u16 {
    (value << 1) ^ (0_u16.wrapping_sub(value >> 15))
}
fn unfold(value: u16) -> u16 {
    (value >> 1) ^ 0_u16.wrapping_sub(value & 1)
}

pub(crate) fn pack(page: &Page, scale: Scale, level: u8) -> Result<Vec<u8>> {
    let mut bytes = vec![0; FULL];
    let (heights, rest) = bytes.split_at_mut(HEIGHTS * 2);
    let (normals, weights) = rest.split_at_mut(HEIGHTS * 2);
    for i in 0..HEIGHTS {
        let new = fold(page.heights[i].wrapping_sub(likely_height(&page.heights, i)));
        [heights[i], heights[HEIGHTS + i]] = new.to_le_bytes();
    }
    let times = times(scale, level);
    let mut before = [0; 2];
    for i in 0..HEIGHTS {
        let likely = likely_normal(&page.heights, i, times).unwrap_or(before);
        before = page.normals[i];
        normals[i] = before[0].wrapping_sub(likely[0]) as u8;
        normals[HEIGHTS + i] = before[1].wrapping_sub(likely[1]) as u8;
    }
    for (layer, to) in weights.as_chunks_mut::<WEIGHTS>().0.iter_mut().enumerate() {
        let from = &page.weights[layer / 4];
        let mut before = 0_u8;
        for (to, from) in to.iter_mut().zip(from) {
            *to = from[layer % 4].wrapping_sub(before);
            before = from[layer % 4];
        }
    }
    let mut packer = ZlibEncoder::new(Vec::with_capacity(FULL / 4), Compression::new(4));
    packer.write_all(&bytes)?;
    packer.finish()
}

pub(crate) fn unpack(packed: &[u8], scale: Scale, level: u8) -> Result<Page> {
    let mut bytes = Vec::with_capacity(FULL + 1);
    // One more would be too many, so a damaged file cannot fill the memory.
    let limit = FULL as u64 + 1;
    ZlibDecoder::new(packed)
        .take(limit)
        .read_to_end(&mut bytes)?;
    if bytes.len() != FULL {
        return Err(Error::new(ErrorKind::InvalidData, "a page is damaged"));
    }
    let (high, rest) = bytes.split_at(HEIGHTS * 2);
    let (normals, weights) = rest.split_at(HEIGHTS * 2);
    let mut page = Page::flat(0);
    for i in 0..HEIGHTS {
        let new = unfold(u16::from_le_bytes([high[i], high[HEIGHTS + i]]));
        page.heights[i] = likely_height(&page.heights, i).wrapping_add(new);
    }
    let times = times(scale, level);
    let mut before = [0; 2];
    for i in 0..HEIGHTS {
        let likely = likely_normal(&page.heights, i, times).unwrap_or(before);
        before = [
            likely[0].wrapping_add(normals[i] as i8),
            likely[1].wrapping_add(normals[HEIGHTS + i] as i8),
        ];
        page.normals[i] = before;
    }
    for (layer, from) in weights.as_chunks::<WEIGHTS>().0.iter().enumerate() {
        let to = &mut page.weights[layer / 4];
        let mut before = 0_u8;
        for (to, from) in to.iter_mut().zip(from) {
            before = before.wrapping_add(*from);
            to[layer % 4] = before;
        }
    }
    page.find_range();
    Ok(page)
}

/// How many pages share a file.
pub(crate) const TOGETHER: usize = 21;
/// Where the pages of a file are: the first byte and how many, for each.
const TABLE: usize = TOGETHER * 8;
/// What a file begins with. One that a crash has filled with zeros is not land without anything.
const MAGIC: [u8; 4] = *b"AELP";
const START: usize = MAGIC.len() + TABLE;

/// The pages of a file, still packed. Some may not be there.
#[derive(Debug, Default)]
pub(crate) struct Block(pub [Vec<u8>; TOGETHER]);

fn damaged() -> Error {
    Error::new(ErrorKind::InvalidData, "a file of land is damaged")
}

/// The place of a page from the table of a file that is so long. None if it is not in there.
fn entry(table: &[u8], place: usize, long: u64) -> Result<Option<(u64, usize)>> {
    let number = |at: usize| {
        let bytes = table.get(at..at + 4).ok_or_else(damaged)?;
        Ok::<_, Error>(u32::from_le_bytes(bytes.try_into().expect("four bytes")))
    };
    let (from, size) = (number(place * 8)?, number(place * 8 + 4)?);
    if size == 0 {
        return Ok(None);
    }
    let is_inside = from as usize >= START && u64::from(from) + u64::from(size) <= long;
    is_inside
        .then_some(Some((from.into(), size as usize)))
        .ok_or_else(damaged)
}

impl Block {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let mut block = Self::default();
        let table = bytes.strip_prefix(&MAGIC).ok_or_else(damaged)?;
        for (place, to) in block.0.iter_mut().enumerate() {
            if let Some((from, size)) = entry(table, place, bytes.len() as u64)? {
                *to = bytes[from as usize..from as usize + size].to_vec();
            }
        }
        Ok(block)
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        bytes.resize(START, 0);
        for (place, page) in self.0.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
            let from = bytes.len() as u32;
            let entry = MAGIC.len() + place * 8;
            bytes[entry..entry + 4].copy_from_slice(&from.to_le_bytes());
            let size = page.len() as u32;
            bytes[entry + 4..entry + 8].copy_from_slice(&size.to_le_bytes());
            bytes.extend_from_slice(page);
        }
        bytes
    }

    /// Reads one page from a file without the others. None if it is not in there.
    pub fn read_one(file: &mut std::fs::File, place: usize) -> Result<Option<Vec<u8>>> {
        use std::io::{Seek, SeekFrom};
        let mut start = [0; START];
        file.read_exact(&mut start)?;
        let table = start.strip_prefix(&MAGIC).ok_or_else(damaged)?;
        let Some((from, size)) = entry(table, place, file.metadata()?.len())? else {
            return Ok(None);
        };
        file.seek(SeekFrom::Start(from))?;
        let mut page = vec![0; size];
        file.read_exact(&mut page)?;
        Ok(Some(page))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_come_back_as_they_were() {
        let scale = Scale::for_range(-100.0, 900.0);
        let mut page = Page::flat(3);
        // Nothing about it is likely, and numbers go over their ends.
        let mut n = 1_u32;
        let mut next = || {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            n >> 16
        };
        page.heights.iter_mut().for_each(|h| *h = next() as u16);
        page.normals
            .iter_mut()
            .for_each(|n| *n = [next() as i8, next() as i8]);
        page.weights
            .iter_mut()
            .flatten()
            .for_each(|w| *w = [next() as u8; 4]);
        page.find_range();
        for page in [page, Page::flat(700)] {
            let packed = pack(&page, scale, 2).unwrap();
            assert!(unpack(&packed, scale, 2).unwrap() == page);
            assert!(unpack(&packed[..packed.len() / 2], scale, 2).is_err());
        }
    }
}
