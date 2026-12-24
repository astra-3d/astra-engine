//! Reading what Astra Terrain exports.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Error, ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use astra_engine::prelude::*;
use astra_engine::world::SECTOR_SIZE;
use serde::Deserialize;

use crate::{Area, Ground, LAYERS, Scale, Source};

/// How many bytes of tiles are kept for the next sector. The tiles that one sector needs are
/// there in any case.
const KEPT_BYTES: usize = 512 << 20;

/// Land that Astra Terrain exported with its node Export World, set to Godot. That setting
/// has the axes of the engine.
///
/// Its tiles do not have to be as large as sectors. The land is read at the places where the
/// engine needs it.
#[derive(Debug)]
pub struct Export {
    folder: PathBuf,
    manifest: Manifest,
    /// Tiles along a side.
    count: usize,
    /// Samples from one tile to the next.
    step: usize,
    /// Samples along a side of the world.
    samples: usize,
    tiles: Mutex<Kept>,
}

#[derive(Debug, Deserialize)]
struct Manifest {
    engine: String,
    world_metres: f64,
    samples_per_tile: usize,
    tiles_share_edges: bool,
    black_metres: f32,
    white_metres: f32,
    /// Rows from north to south.
    tiles: Vec<Files>,
}

#[derive(Debug, Deserialize)]
struct Files {
    heights: String,
    /// The masks, by their names, and what this does not know.
    #[serde(flatten)]
    others: HashMap<String, serde_json::Value>,
}

/// A tile that is loaded once, by the thread that needs it first. Others wait for it.
type Slot = Arc<OnceLock<std::result::Result<Tile, String>>>;

#[derive(Debug, Default)]
struct Kept {
    slots: HashMap<usize, (Slot, u64)>,
    clock: u64,
}

#[derive(Debug)]
struct Tile {
    heights: Vec<u16>,
    masks: [Option<Vec<u8>>; LAYERS.len()],
}

fn bad(text: String) -> Error {
    Error::new(ErrorKind::InvalidData, text)
}

impl Export {
    /// Reads the manifest, which is the file that ends with `.json`.
    ///
    /// # Errors
    ///
    /// If it cannot be read, was made for another engine than Godot, or does not make sense.
    pub fn open(manifest: impl AsRef<Path>) -> Result<Self> {
        let path = manifest.as_ref();
        let text = std::fs::read_to_string(path)?;
        let manifest: Manifest = serde_json::from_str(&text)?;
        if manifest.engine != "Godot" {
            return Err(bad(format!(
                "this was exported for {}; set the engine of Export World to Godot",
                manifest.engine
            )));
        }
        let size = manifest.samples_per_tile;
        let count = manifest.tiles.len().isqrt();
        let is_sound = count > 0
            && count * count == manifest.tiles.len()
            && (2..=1 << 14).contains(&size)
            && manifest.world_metres.is_finite()
            && manifest.world_metres > 0.0
            && manifest.black_metres < manifest.white_metres;
        if !is_sound {
            return Err(bad(format!("{} does not make sense", path.display())));
        }
        let step = size - usize::from(manifest.tiles_share_edges);
        Ok(Self {
            folder: path.parent().unwrap_or(Path::new("")).into(),
            manifest,
            count,
            step,
            samples: (count - 1) * step + size,
            tiles: Mutex::default(),
        })
    }

    /// The sectors it covers, if its north-west corner is that of `first`. Its last sectors
    /// may reach over its edge, where the land goes on at the height of the edge.
    pub fn area(&self, first: Sector) -> Area {
        // A millimetre of rounding is not worth a sector.
        let count = (self.manifest.world_metres - 0.001) / f64::from(SECTOR_SIZE);
        Area {
            first,
            size: [count.ceil().max(1.0) as u32; 2],
        }
    }

    /// The finest scale for its heights.
    pub fn scale(&self) -> Scale {
        Scale::for_range(self.manifest.black_metres, self.manifest.white_metres)
    }

    /// The place of a sample in the grid of all samples, for a place in metres.
    fn sample_at(&self, metres: f64) -> f64 {
        let last = (self.samples - 1) as f64;
        (metres / self.manifest.world_metres * last).clamp(0.0, last)
    }

    /// The tile a sample is in, and which one of its samples.
    fn split(&self, sample: usize) -> (usize, usize) {
        let tile = (sample / self.step).min(self.count - 1);
        (tile, sample - tile * self.step)
    }

    fn tile(&self, index: usize) -> Result<Slot> {
        let slot = {
            let mut kept = self.tiles.lock().expect("no panic while held");
            kept.clock += 1;
            let clock = kept.clock;
            let (slot, used) = kept.slots.entry(index).or_default();
            *used = clock;
            let slot = slot.clone();
            let bytes = self.manifest.samples_per_tile.pow(2) * (2 + LAYERS.len());
            while kept.slots.len() > (KEPT_BYTES / bytes).max(1) {
                let oldest = kept.slots.iter().min_by_key(|(_, (_, used))| *used);
                let oldest = *oldest.expect("not empty").0;
                kept.slots.remove(&oldest);
            }
            slot
        };
        // Not while the list is locked, so that threads load different tiles together.
        match slot.get_or_init(|| self.load(index).map_err(|e| e.to_string())) {
            Ok(_) => Ok(slot),
            Err(text) => Err(bad(text.clone())),
        }
    }

    fn load(&self, index: usize) -> Result<Tile> {
        let files = &self.manifest.tiles[index];
        let side = self.manifest.samples_per_tile;
        let heights = grey(&self.folder, &files.heights, side, png::BitDepth::Sixteen)?;
        let heights = heights.as_chunks::<2>().0;
        let mut masks = [const { None }; LAYERS.len()];
        for (mask, layer) in masks.iter_mut().zip(LAYERS) {
            if let Some(serde_json::Value::String(name)) = files.others.get(layer) {
                *mask = Some(grey(&self.folder, name, side, png::BitDepth::Eight)?);
            }
        }
        Ok(Tile {
            heights: heights
                .iter()
                .map(|&pair| u16::from_be_bytes(pair))
                .collect(),
            masks,
        })
    }
}

/// The bytes of a grey PNG with this many pixels.
fn grey(folder: &Path, name: &str, side: usize, depth: png::BitDepth) -> Result<Vec<u8>> {
    let is_plain = Path::new(name).file_name() == Some(name.as_ref());
    if !is_plain {
        return Err(bad(format!("{name:?} is not the name of a file")));
    }
    let path = folder.join(name);
    let wrong = |what: String| bad(format!("{}: {what}", path.display()));
    let file =
        File::open(&path).map_err(|e| Error::new(e.kind(), format!("{}: {e}", path.display())))?;
    let mut reader = png::Decoder::new(BufReader::new(file))
        .read_info()
        .map_err(|e| wrong(e.to_string()))?;
    let info = reader.info();
    if (info.width as usize, info.height as usize) != (side, side)
        || info.color_type != png::ColorType::Grayscale
        || info.bit_depth != depth
    {
        return Err(wrong(format!(
            "not a grey picture with {side} x {side} pixels"
        )));
    }
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| wrong("too large".into()))?;
    let mut bytes = vec![0; size];
    reader
        .next_frame(&mut bytes)
        .map_err(|e| wrong(e.to_string()))?;
    Ok(bytes)
}

/// The tiles under a sector.
#[derive(Debug)]
pub struct ExportGround<'a> {
    export: &'a Export,
    /// The first tile along x and z, and how many there are along x.
    first: [usize; 2],
    width: usize,
    tiles: Vec<Slot>,
}

impl ExportGround<'_> {
    fn tile(&self, x: usize, z: usize) -> (&Tile, usize) {
        let ((i, x), (j, z)) = (self.export.split(x), self.export.split(z));
        let slot = &self.tiles[(j - self.first[1]) * self.width + i - self.first[0]];
        let tile = slot.get().and_then(|tile| tile.as_ref().ok());
        let place = z * self.export.manifest.samples_per_tile + x;
        (tile.expect("loaded before"), place)
    }
}

/// The sample before a place, and how far it is to the next, from 0 to 1.
fn between(place: f64, samples: usize) -> (usize, f32) {
    let first = (place as usize).min(samples - 2);
    (first, (place - first as f64) as f32)
}

/// A smooth curve through the middle two of four samples.
pub(crate) fn curve([a, b, c, d]: [f32; 4], t: f32) -> f32 {
    let cubic = 3.0 * (b - c) + d - a;
    let square = 2.0 * a - 5.0 * b + 4.0 * c - d;
    b + 0.5 * t * (c - a + t * (square + t * cubic))
}

impl Ground for ExportGround<'_> {
    fn height(&self, x: f64, z: f64) -> f32 {
        let export = self.export;
        let last = export.samples - 1;
        let (x, across) = between(export.sample_at(x), export.samples);
        let (z, down) = between(export.sample_at(z), export.samples);
        // Straight lines between samples would show as facets, where those are far apart.
        let near = |i: usize, k: usize| (i + k).saturating_sub(1).min(last);
        let rows = [0, 1, 2, 3].map(|j| {
            let row = [0, 1, 2, 3].map(|i| {
                let (tile, place) = self.tile(near(x, i), near(z, j));
                f32::from(tile.heights[place])
            });
            curve(row, across)
        });
        let value = curve(rows, down).clamp(0.0, 65_535.0) / 65_535.0;
        let Manifest {
            black_metres: black,
            white_metres: white,
            ..
        } = export.manifest;
        black + value * (white - black)
    }

    fn layers(&self, x: f64, z: f64) -> [f32; LAYERS.len()] {
        let export = self.export;
        let (x, across) = between(export.sample_at(x), export.samples);
        let (z, down) = between(export.sample_at(z), export.samples);
        let mut layers = [0.0; LAYERS.len()];
        for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let part = |near: usize, t: f32| if near == 0 { 1.0 - t } else { t };
            let part = part(i, across) * part(j, down) / 255.0;
            let (tile, place) = self.tile(x + i, z + j);
            for (layer, mask) in layers.iter_mut().zip(&tile.masks) {
                *layer += mask
                    .as_ref()
                    .map_or(0.0, |mask| f32::from(mask[place]) * part);
            }
        }
        layers
    }
}

impl Source for Export {
    type Ground<'a> = ExportGround<'a>;

    fn ground(&self, corner: [f64; 2], side: f64) -> Result<ExportGround<'_>> {
        let export = self;
        let last = export.samples - 1;
        // The heights just outside a page, and the samples around those.
        let span = |corner: f64| {
            let low = export.sample_at(corner - 4.0) as usize;
            let high = export.sample_at(corner + side + 4.0) as usize;
            let tile = |sample| export.split(sample).0;
            (tile(low.saturating_sub(1)), tile((high + 2).min(last)))
        };
        let [(left, right), (top, bottom)] = corner.map(span);
        let ids = (top..=bottom).flat_map(|j| (left..=right).map(move |i| j * export.count + i));
        Ok(ExportGround {
            export,
            first: [left, top],
            width: right - left + 1,
            tiles: ids.map(|i| export.tile(i)).collect::<Result<_>>()?,
        })
    }
}
