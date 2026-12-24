//! Large grey pictures, in one file or in tiles, read piece by piece.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Error, ErrorKind, Read, Result, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use tiff::decoder::{Decoder, DecodingResult, Limits};
use tiff::tags::Tag;

/// So many bytes of pieces are kept for the next question.
const KEPT_BYTES: usize = 192 << 20;
/// So many rows of a raw file are read together.
const ROWS: usize = 256;
/// No piece may have more pixels than this, so that a damaged file cannot fill the memory.
const MOST: usize = 1 << 28;

pub(crate) fn bad(path: &Path, what: impl std::fmt::Display) -> Error {
    Error::new(
        ErrorKind::InvalidData,
        format!("{}: {what}", path.display()),
    )
}

/// What the numbers in a file are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Numbers {
    /// From 0 to this one, for the lowest and the highest place.
    Shares(u16),
    /// Heights in metres.
    Metres,
}

#[derive(Debug)]
enum Values {
    Bytes(Vec<u8>),
    Words(Vec<u16>),
    Floats(Vec<f32>),
}

impl Values {
    fn get(&self, i: usize) -> f32 {
        match self {
            Self::Bytes(all) => all.get(i).copied().unwrap_or(0).into(),
            Self::Words(all) => all.get(i).copied().unwrap_or(0).into(),
            Self::Floats(all) => all.get(i).copied().unwrap_or(f32::NAN),
        }
    }
    fn len(&self) -> usize {
        match self {
            Self::Bytes(all) => all.len(),
            Self::Words(all) => all.len(),
            Self::Floats(all) => all.len(),
        }
    }
    fn bytes(&self) -> usize {
        match self {
            Self::Bytes(all) => all.len(),
            Self::Words(all) => all.len() * 2,
            Self::Floats(all) => all.len() * 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Png,
    Raw,
    Tiff,
}

/// What the head of a file says.
#[derive(Clone, Debug, PartialEq)]
struct Head {
    kind: Kind,
    size: [usize; 2],
    /// How large a piece is that is read at once.
    piece: [usize; 2],
    numbers: Numbers,
    /// From one pixel to the next along x and z in metres, if the file knows.
    spacing: Option<[f64; 2]>,
    /// The number for places that nobody has measured.
    unknown: Option<f32>,
}

/// A piece is read once, by who needs it first. Others wait for it.
type Slot = Arc<OnceLock<std::result::Result<Values, String>>>;

#[derive(Debug, Default)]
struct Kept {
    slots: HashMap<(usize, usize), (Slot, u64)>,
    clock: u64,
    bytes: usize,
}

/// One picture, from one file or from tiles that lie beside each other.
#[derive(Debug)]
pub(crate) struct Raster {
    /// Row by row.
    files: Vec<PathBuf>,
    head: Head,
    /// Tiles along x and z.
    count: [usize; 2],
    /// Pixels from one tile to the next.
    step: [usize; 2],
    kept: Mutex<Kept>,
    /// Pictures that have to be read as a whole are read one after the other.
    whole: Mutex<()>,
}

/// The names of tiles: what comes before, between and after the numbers of `x3_y7`.
fn tile_name(name: &str) -> Option<([&str; 3], [u32; 2])> {
    let number = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
    let starts = name.match_indices(['x', 'X']).map(|(i, _)| i + 1);
    for x in starts {
        let long = number(&name[x..]);
        let rest = &name[x + long..];
        let gap = rest.trim_start_matches(['_', '-', ' ']);
        if long == 0 || !gap.starts_with(['y', 'Y']) {
            continue;
        }
        let y = name.len() - gap.len() + 1;
        let deep = number(&name[y..]);
        let numbers = name[x..x + long]
            .parse()
            .ok()
            .zip(name[y..y + deep].parse().ok());
        if let Some((column, row)) = numbers {
            let parts = [&name[..x], &name[x + long..y], &name[y + deep..]];
            return Some((parts, [column, row]));
        }
    }
    None
}

/// All tiles of the picture that a file belongs to, row by row, and how many there are along x.
fn tiles(path: &Path) -> Result<(Vec<PathBuf>, [usize; 2])> {
    let one = || Ok((vec![path.to_owned()], [1, 1]));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let Some((parts, _)) = tile_name(&name) else {
        return one();
    };
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty());
    let mut all = HashMap::new();
    for entry in std::fs::read_dir(folder.unwrap_or(Path::new(".")))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some((own, place)) = tile_name(&name)
            && own == parts
        {
            all.insert(place, entry.path());
        }
    }
    let ends = |i: usize| {
        let all = all.keys().map(|place| place[i]);
        all.clone().min().zip(all.max())
    };
    let (Some((left, right)), Some((top, bottom))) = (ends(0), ends(1)) else {
        return one();
    };
    let count = [right - left + 1, bottom - top + 1].map(|n| n as usize);
    // Names can be far apart, so this is asked before the places are gone through.
    if count[0].checked_mul(count[1]) != Some(all.len()) {
        return Err(bad(path, "some of the tiles beside it are missing"));
    }
    let places = (top..=bottom).flat_map(|z| (left..=right).map(move |x| [x, z]));
    let files = places.filter_map(|place| all.remove(&place)).collect();
    Ok((files, count))
}

fn open_png(path: &Path) -> Result<png::Reader<BufReader<File>>> {
    let mut decoder = png::Decoder::new(BufReader::new(File::open(path)?));
    decoder.set_transformations(png::Transformations::EXPAND);
    decoder.read_info().map_err(|e| bad(path, e))
}

fn open_tiff(path: &Path) -> Result<Decoder<BufReader<File>>> {
    let mut limits = Limits::default();
    limits.decoding_buffer_size = MOST * 4;
    limits.intermediate_buffer_size = MOST * 4;
    let decoder = Decoder::new(BufReader::new(File::open(path)?));
    Ok(decoder.map_err(|e| bad(path, e))?.with_limits(limits))
}

fn head(path: &Path) -> Result<Head> {
    let ending = path.extension().unwrap_or_default().to_string_lossy();
    let head = match ending.to_lowercase().as_str() {
        "png" => {
            let reader = open_png(path)?;
            let info = reader.info();
            let size = [info.width, info.height].map(|n| n as usize);
            let is_fine = info.bit_depth == png::BitDepth::Sixteen;
            Head {
                kind: Kind::Png,
                size,
                piece: size,
                numbers: Numbers::Shares(if is_fine { u16::MAX } else { 255 }),
                spacing: None,
                unknown: None,
            }
        }
        "raw" | "r16" => {
            let words = std::fs::metadata(path)?.len() / 2;
            let side = words.isqrt();
            if side < 2 || side * side != words || side > 1 << 20 {
                return Err(bad(path, "not a square of 16-bit numbers"));
            }
            let side = side as usize;
            Head {
                kind: Kind::Raw,
                size: [side; 2],
                piece: [side, ROWS],
                numbers: Numbers::Shares(u16::MAX),
                spacing: None,
                unknown: None,
            }
        }
        "tif" | "tiff" => tiff_head(path)?,
        _ => return Err(bad(path, "only PNG, RAW, R16 and TIFF can be read")),
    };
    let is_sound = head.size.iter().all(|n| *n >= 2)
        && head.piece.iter().all(|n| *n > 0)
        && head.piece[0]
            .checked_mul(head.piece[1])
            .is_some_and(|n| n <= MOST);
    is_sound
        .then_some(head)
        .ok_or_else(|| bad(path, "too small or too large to be read"))
}

fn tiff_head(path: &Path) -> Result<Head> {
    let wrong = |e: tiff::TiffError| bad(path, e);
    let mut file = open_tiff(path)?;
    let (width, height) = file.dimensions().map_err(wrong)?;
    let numbers = match file.colortype().map_err(wrong)? {
        tiff::ColorType::Gray(8) => Numbers::Shares(255),
        tiff::ColorType::Gray(16 | 32 | 64) => Numbers::Metres,
        other => {
            return Err(bad(
                path,
                format!("not one height for each pixel, but {other:?}"),
            ));
        }
    };
    let (across, down) = file.chunk_dimensions();
    let scale = file.get_tag_f64_vec(Tag::ModelPixelScaleTag).ok();
    let ties = file.get_tag_f64_vec(Tag::ModelTiepointTag).ok();
    let keys = file.get_tag_u16_vec(Tag::GeoKeyDirectoryTag).ok();
    // The key 1024 says what the numbers are: 2 is for degrees.
    let keys = keys.unwrap_or_default();
    let model = keys.as_chunks::<4>().0.iter().find(|key| key[0] == 1024);
    let is_degrees = model.is_some_and(|key| key[3] == 2);
    let spacing = scale.filter(|s| s.len() >= 2).map(|s| {
        if !is_degrees {
            return [s[0], s[1]];
        }
        // The middle of the picture says how long a degree is to the east.
        let north = ties.and_then(|t| t.get(4).copied()).unwrap_or(0.0);
        let middle = north - s[1] * f64::from(height) / 2.0;
        let degree = 111_320.0;
        [
            s[0] * degree * middle.to_radians().cos().abs(),
            s[1] * degree,
        ]
    });
    let spacing = spacing.filter(|s| s.iter().all(|v| v.is_finite() && *v > 1e-3));
    let unknown = file.get_tag_ascii_string(Tag::GdalNodata).ok();
    Ok(Head {
        kind: Kind::Tiff,
        size: [width, height].map(|n| n as usize),
        piece: [across, down].map(|n| n as usize),
        numbers,
        spacing,
        unknown: unknown.and_then(|text| text.trim_matches(['\0', ' ']).parse().ok()),
    })
}

fn load(path: &Path, head: &Head, index: usize) -> Result<Values> {
    match head.kind {
        Kind::Png => {
            let mut reader = open_png(path)?;
            let size = reader.output_buffer_size();
            let size = size.ok_or_else(|| bad(path, "too large"))?;
            let mut bytes = vec![0; size];
            let info = reader.next_frame(&mut bytes).map_err(|e| bad(path, e))?;
            // The first one of several colours.
            let colors = info.color_type.samples();
            Ok(if info.bit_depth == png::BitDepth::Sixteen {
                let pairs = bytes.as_chunks::<2>().0.iter().step_by(colors);
                Values::Words(pairs.map(|pair| u16::from_be_bytes(*pair)).collect())
            } else if colors == 1 {
                Values::Bytes(bytes)
            } else {
                Values::Bytes(bytes.into_iter().step_by(colors).collect())
            })
        }
        Kind::Raw => {
            let mut file = File::open(path)?;
            let row = head.size[0] * 2;
            let rows = ROWS.min(head.size[1] - index * ROWS);
            file.seek(SeekFrom::Start((index * ROWS * row) as u64))?;
            let mut bytes = vec![0; rows * row];
            file.read_exact(&mut bytes)?;
            let pairs = bytes.as_chunks::<2>().0.iter();
            Ok(Values::Words(
                pairs.map(|pair| u16::from_le_bytes(*pair)).collect(),
            ))
        }
        Kind::Tiff => {
            let mut file = open_tiff(path)?;
            let read = file.read_chunk(index as u32).map_err(|e| bad(path, e))?;
            Ok(match read {
                DecodingResult::U8(all) => Values::Bytes(all),
                DecodingResult::U16(all) => Values::Words(all),
                DecodingResult::I8(all) => Values::Floats(all.into_iter().map(f32::from).collect()),
                DecodingResult::I16(all) => {
                    Values::Floats(all.into_iter().map(f32::from).collect())
                }
                DecodingResult::F32(all) => Values::Floats(all),
                DecodingResult::F64(all) => {
                    Values::Floats(all.into_iter().map(|v| v as f32).collect())
                }
                DecodingResult::I32(all) => {
                    Values::Floats(all.into_iter().map(|v| v as f32).collect())
                }
                DecodingResult::U32(all) => {
                    Values::Floats(all.into_iter().map(|v| v as f32).collect())
                }
                _ => return Err(bad(path, "has numbers of a kind that is not known")),
            })
        }
    }
}

impl Raster {
    pub fn open(path: &Path) -> Result<Self> {
        let (files, count) = tiles(path)?;
        let first = head(&files[0])?;
        for file in &files[1..] {
            let own = head(file)?;
            if (own.size, own.numbers, own.kind) != (first.size, first.numbers, first.kind) {
                return Err(bad(file, "not like the other tiles"));
            }
        }
        let mut raster = Self {
            files,
            count,
            step: first.size,
            head: first,
            kept: Mutex::default(),
            whole: Mutex::default(),
        };
        if raster.shares_edges()? {
            raster.step = raster.head.size.map(|n| n - 1);
        }
        Ok(raster)
    }

    /// Whether tiles have the pixels at their common edge both, as many programs write them.
    fn shares_edges(&self) -> Result<bool> {
        let [wide, high] = self.head.size;
        let is_same = |a: usize, b: usize, place: &dyn Fn(usize) -> [[usize; 2]; 2], n: usize| {
            for i in 0..n {
                let [p, q] = place(i);
                let (one, two) = (self.pixel(a, p)?, self.pixel(b, q)?);
                if one.to_bits() != two.to_bits() {
                    return Ok::<_, Error>(false);
                }
            }
            Ok(true)
        };
        if self.count[0] > 1 {
            return is_same(0, 1, &|z| [[wide - 1, z], [0, z]], high);
        }
        if self.count[1] > 1 {
            return is_same(0, self.count[0], &|x| [[x, high - 1], [x, 0]], wide);
        }
        Ok(false)
    }

    pub fn size(&self) -> [usize; 2] {
        [0, 1].map(|i| (self.count[i] - 1) * self.step[i] + self.head.size[i])
    }
    pub fn tiles(&self) -> usize {
        self.files.len()
    }
    pub fn numbers(&self) -> Numbers {
        self.head.numbers
    }
    pub fn spacing(&self) -> Option<[f64; 2]> {
        self.head.spacing
    }

    fn slot(&self, file: usize, index: usize) -> Result<Slot> {
        let kept = || self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let slot = {
            let mut kept = kept();
            kept.clock += 1;
            let clock = kept.clock;
            let (slot, used) = kept.slots.entry((file, index)).or_default();
            *used = clock;
            Arc::clone(slot)
        };
        let mut is_new = 0;
        let read = slot.get_or_init(|| {
            let _alone = (self.head.kind == Kind::Png)
                .then(|| self.whole.lock().unwrap_or_else(PoisonError::into_inner));
            let read = load(&self.files[file], &self.head, index).map_err(|e| e.to_string());
            is_new = read.as_ref().map_or(0, Values::bytes);
            read
        });
        if let Err(text) = read {
            return Err(Error::new(ErrorKind::InvalidData, text.clone()));
        }
        if is_new > 0 {
            let mut kept = kept();
            kept.bytes += is_new;
            while kept.bytes > KEPT_BYTES && kept.slots.len() > 1 {
                let done = kept
                    .slots
                    .iter()
                    .filter(|(_, (slot, _))| slot.get().is_some());
                let Some((&oldest, _)) = done.min_by_key(|(_, (_, used))| *used) else {
                    break;
                };
                if let Some((old, _)) = kept.slots.remove(&oldest) {
                    let bytes = old.get().and_then(|read| read.as_ref().ok());
                    kept.bytes -= bytes.map_or(0, Values::bytes).min(kept.bytes);
                }
            }
        }
        Ok(slot)
    }

    /// The piece with a pixel of a file, and the place in it.
    fn find(&self, [x, z]: [usize; 2]) -> (usize, usize) {
        let [wide, high] = self.head.piece;
        let across = self.head.size[0].div_ceil(wide);
        let piece = z / high * across + x / wide;
        // Tiles of a TIFF at the right are cut off there.
        let row = wide.min(self.head.size[0] - x / wide * wide);
        (piece, z % high * row + x % wide)
    }

    fn known(&self, value: f32) -> f32 {
        let is_known = value.is_finite() && self.head.unknown != Some(value);
        if is_known { value } else { f32::NAN }
    }

    fn pixel(&self, file: usize, place: [usize; 2]) -> Result<f32> {
        let (piece, i) = self.find(place);
        let slot = self.slot(file, piece)?;
        let values = slot.get().and_then(|read| read.as_ref().ok());
        Ok(values.map_or(f32::NAN, |values| self.known(values.get(i))))
    }

    /// The lowest and the highest number. This reads everything.
    pub fn range(&self) -> Result<[f32; 2]> {
        let mut range = [f32::INFINITY, f32::NEG_INFINITY];
        let pieces = [0, 1].map(|i| self.head.size[i].div_ceil(self.head.piece[i]));
        for file in 0..self.files.len() {
            for piece in 0..pieces[0] * pieces[1] {
                let slot = self.slot(file, piece)?;
                let Some(Ok(values)) = slot.get() else {
                    continue;
                };
                for i in 0..values.len() {
                    let value = self.known(values.get(i));
                    // Neither changes anything for what is not known.
                    range = [range[0].min(value), range[1].max(value)];
                }
            }
        }
        if range[0] > range[1] {
            return Err(bad(&self.files[0], "nothing is known in there"));
        }
        Ok(range)
    }

    /// The pixels from `first` to `last`, with both. Beyond the edges, those at the edge go on.
    pub fn part(&self, first: [i64; 2], last: [i64; 2]) -> Result<Part> {
        let size = [0, 1].map(|i| (last[i] - first[i] + 1).max(1) as usize);
        let whole = self.size();
        let mut values = Vec::with_capacity(size[0] * size[1]);
        // Most pixels are in the same piece as the one before.
        let mut near: Option<((usize, usize), Slot)> = None;
        let place = |i: usize, n: usize| {
            let at = (first[i] + n as i64).clamp(0, whole[i] as i64 - 1) as usize;
            let tile = (at / self.step[i]).min(self.count[i] - 1);
            (tile, at - tile * self.step[i])
        };
        for z in 0..size[1] {
            let (row, z) = place(1, z);
            for x in 0..size[0] {
                let (column, x) = place(0, x);
                let file = row * self.count[0] + column;
                let (piece, i) = self.find([x, z]);
                if near.as_ref().is_none_or(|(key, _)| *key != (file, piece)) {
                    near = Some(((file, piece), self.slot(file, piece)?));
                }
                let slot = near.as_ref().and_then(|(_, slot)| slot.get());
                let value = slot.and_then(|read| read.as_ref().ok());
                values.push(value.map_or(f32::NAN, |values| self.known(values.get(i))));
            }
        }
        Ok(Part {
            first,
            size,
            values,
        })
    }
}

/// Pixels of a rectangle.
#[derive(Debug)]
pub(crate) struct Part {
    first: [i64; 2],
    size: [usize; 2],
    values: Vec<f32>,
}

impl Part {
    /// The value of a pixel, or of the nearest one that is there.
    pub fn at(&self, x: i64, z: i64) -> f32 {
        let place = |v: i64, i: usize| (v - self.first[i]).clamp(0, self.size[i] as i64 - 1);
        self.values[place(z, 1) as usize * self.size[0] + place(x, 0) as usize]
    }

    /// Puts something in place of what is not known.
    pub fn fill(&mut self, value: f32) {
        for own in &mut self.values {
            if own.is_nan() {
                *own = value;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_tiles_are_understood() {
        let place = |name| tile_name(name).map(|(_, place)| place);
        assert_eq!(place("alps_x3_y12.png"), Some([3, 12]));
        assert_eq!(place("max_X00Y01.r16"), Some([0, 1]));
        assert_eq!(place("exact.png"), None);
        assert_eq!(place("x3.png"), None);
        assert_eq!(place("x99999999999_y1.png"), None);
    }
}
