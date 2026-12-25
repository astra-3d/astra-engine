//! The files of a garden: `kinds.aplants` with the kinds as text, and one packed file for each
//! sector in which somebody has painted.

use std::collections::BTreeMap;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::PlantKind;
use crate::garden::{BARE, BEDS, Bed, Beds, Plant};

const MAGIC: [u8; 4] = *b"AEPL";
const VERSION: u32 = 1;
const PLANT: usize = 14;
/// Nobody has more than this in a square kilometre, and a damaged file may say so.
const MOST: u64 = 512 << 20;

#[derive(Serialize, Deserialize)]
struct Kinds {
    version: u32,
    kinds: Vec<PlantKind>,
}

/// Writes a file as a whole or not at all.
fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    let new = path.with_extension("new");
    std::fs::write(&new, bytes)?;
    std::fs::rename(new, path)
}

fn wrong(path: &Path, what: impl std::fmt::Display) -> Error {
    Error::new(
        ErrorKind::InvalidData,
        format!("{}: {what}", path.display()),
    )
}

pub(crate) fn write_kinds(folder: &Path, kinds: &[PlantKind]) -> Result<()> {
    let all = Kinds {
        version: VERSION,
        kinds: kinds.to_vec(),
    };
    let mut text = serde_json::to_string_pretty(&all)?;
    text.push('\n');
    replace(&folder.join("kinds.aplants"), text.as_bytes())
}

pub(crate) fn read_kinds(folder: &Path) -> Result<Vec<PlantKind>> {
    let path = folder.join("kinds.aplants");
    let text = std::fs::read_to_string(&path)?;
    let all: Kinds = serde_json::from_str(&text).map_err(|error| wrong(&path, error))?;
    if all.version != VERSION {
        return Err(wrong(&path, "is of another version of the engine"));
    }
    Ok(all.kinds)
}

fn path(folder: &Path, sector: Sector) -> PathBuf {
    folder.join(format!("{}_{}.plants", sector.x, sector.z))
}

pub(crate) fn write_sector(folder: &Path, sector: Sector, beds: &Beds) -> Result<()> {
    let path = path(folder, sector);
    if beds.is_empty() {
        return match std::fs::remove_file(path) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    let mut head = MAGIC.to_vec();
    head.extend(VERSION.to_le_bytes());
    let mut packed = flate2::write::ZlibEncoder::new(head, flate2::Compression::fast());
    let sorted: BTreeMap<_, _> = beds.iter().collect();
    let mut bytes = Vec::new();
    for ((x, z), bed) in sorted {
        bytes.clear();
        let index = z.rem_euclid(BEDS) * BEDS + x.rem_euclid(BEDS);
        bytes.extend((index as u16).to_le_bytes());
        bytes.extend((bed.plants.len() as u32).to_le_bytes());
        bytes.push(u8::from(!bed.bare.is_empty()));
        for plant in &bed.plants {
            bytes.extend(plant.place[0].to_le_bytes());
            bytes.extend(plant.place[1].to_le_bytes());
            bytes.extend(plant.y.to_le_bytes());
            let [x, z] = plant.up;
            bytes.extend([plant.kind, plant.model, plant.size, plant.turn]);
            bytes.extend([x as u8, z as u8]);
        }
        bytes.extend(bed.bare.iter().flat_map(|bits| bits.to_le_bytes()));
        packed.write_all(&bytes)?;
    }
    replace(&path, &packed.finish()?)
}

pub(crate) fn read_sector(folder: &Path, sector: Sector) -> Result<Beds> {
    let path = path(folder, sector);
    let file = match std::fs::read(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Beds::new()),
        Err(error) => return Err(error),
    };
    let packed = file
        .strip_prefix(&MAGIC)
        .and_then(|rest| rest.strip_prefix(&VERSION.to_le_bytes()));
    let packed = packed.ok_or_else(|| wrong(&path, "is no file of plants"))?;
    let mut bytes = Vec::new();
    let unpacked = flate2::read::ZlibDecoder::new(packed);
    unpacked.take(MOST).read_to_end(&mut bytes)?;
    parse(&bytes, sector).ok_or_else(|| wrong(&path, "is damaged"))
}

fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    let (own, rest) = bytes.split_first_chunk::<N>()?;
    *bytes = rest;
    Some(*own)
}

fn parse(mut bytes: &[u8], sector: Sector) -> Option<Beds> {
    let mut beds = Beds::new();
    while !bytes.is_empty() {
        let index = i64::from(u16::from_le_bytes(take(&mut bytes)?));
        let count = u32::from_le_bytes(take(&mut bytes)?) as usize;
        let [has_bare] = take(&mut bytes)?;
        if index >= BEDS * BEDS || count > bytes.len() / PLANT {
            return None;
        }
        let mut plants = Vec::with_capacity(count);
        for _ in 0..count {
            let own: [u8; PLANT] = take(&mut bytes)?;
            let y = f32::from_le_bytes([own[4], own[5], own[6], own[7]]);
            plants.push(Plant {
                place: [
                    u16::from_le_bytes([own[0], own[1]]),
                    u16::from_le_bytes([own[2], own[3]]),
                ],
                y: y.is_finite().then_some(y)?,
                kind: own[8],
                model: own[9],
                size: own[10],
                turn: own[11],
                up: [own[12] as i8, own[13] as i8],
            });
        }
        let mut bare = Vec::new();
        if has_bare != 0 {
            for _ in 0..BARE * BARE {
                bare.push(u32::from_le_bytes(take(&mut bytes)?));
            }
        }
        let place = (
            i64::from(sector.x) * BEDS + index % BEDS,
            i64::from(sector.z) * BEDS + index / BEDS,
        );
        beds.insert(place, Arc::new(Bed { plants, bare }));
    }
    Some(beds)
}
