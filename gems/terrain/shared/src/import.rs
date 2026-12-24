//! Land from common files, and back into them.

use std::fs::File;
use std::io::{BufWriter, Error, Result, Write};
use std::path::Path;

use astra_engine::prelude::*;
use astra_engine::world::SECTOR_SIZE;

use crate::cook::level_for;
use crate::export::curve;
use crate::page::{HEIGHT_SIDE, SECTOR_LEVEL, WEIGHT_SIDE};
use crate::raster::{Numbers, Part, Raster, bad};
use crate::{Area, Ground, LAYERS, Land, PAGE_QUADS, PageId, SPACING, Scale, Source, WEIGHT_QUADS};

/// Land from a grey picture: PNG with 8 or 16 bits, RAW and R16 with 16 bits, or TIFF, also those
/// with elevations of the real world.
///
/// A file with a name such as `alps_x3_y7.png` is one of several tiles. The others are found by
/// their names. Files are read piece by piece, so they can be larger than the memory.
#[derive(Debug)]
pub struct Import {
    heights: Raster,
    masks: [Option<Raster>; LAYERS.len()],
    /// From one height to the next along x and z, in metres.
    pub spacing: [f64; 2],
    /// The lowest and the highest place, in metres.
    pub range: [f32; 2],
}

impl Import {
    /// Looks at a file and the tiles beside it.
    ///
    /// Where a file says how large it is and how high places are, that is taken over. Others get
    /// 2 m from one height to the next, and 512 m from the lowest to the highest place.
    ///
    /// # Errors
    ///
    /// If it cannot be read, or tiles are missing.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let heights = Raster::open(path.as_ref())?;
        let range = match heights.numbers() {
            Numbers::Metres => heights.range()?,
            Numbers::Shares(_) => [0.0, 512.0],
        };
        Ok(Self {
            spacing: heights.spacing().unwrap_or([f64::from(SPACING); 2]),
            range,
            masks: [const { None }; LAYERS.len()],
            heights,
        })
    }

    /// Adds a picture that says how much there is of one of the [`LAYERS`], by its number. It
    /// covers the same land, but can have another size. What they leave free is grass. Without any,
    /// steep ground is rock.
    ///
    /// # Errors
    ///
    /// If it cannot be read.
    pub fn mask(&mut self, layer: usize, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        let mask = Raster::open(path)?;
        if mask.numbers() == Numbers::Metres {
            return Err(bad(path, "has heights, and does not say how much there is"));
        }
        if let Some(own) = self.masks.get_mut(layer) {
            *own = Some(mask);
        }
        Ok(())
    }

    /// Heights along x and z.
    pub fn size(&self) -> [usize; 2] {
        self.heights.size()
    }

    /// How many files the heights are in.
    pub fn tiles(&self) -> usize {
        self.heights.tiles()
    }

    /// Whether the files say how high places are, so that [`range`](Self::range) is known.
    pub fn knows_heights(&self) -> bool {
        self.heights.numbers() == Numbers::Metres
    }

    /// The length of the sides, in metres.
    pub fn metres(&self) -> [f64; 2] {
        [0, 1].map(|i| (self.size()[i] - 1) as f64 * self.spacing[i])
    }

    /// The sectors around the origin that it covers. The last ones may reach over its edge, where
    /// the land goes on at the height of the edge. None if that would be too much land.
    pub fn area(&self) -> Option<Area> {
        let side = f64::from(SECTOR_SIZE);
        let size = self.metres().map(|v| ((v - 0.001) / side).ceil().max(1.0));
        let is_possible = size[0] * size[1] <= crate::files::MOST_SECTORS as f64;
        is_possible.then(|| {
            let size = size.map(|n| n as u32);
            let first = size.map(|n| -((n / 2) as i32));
            Area {
                first: Sector::new(first[0], first[1]),
                size,
            }
        })
    }

    /// The finest scale for its heights.
    pub fn scale(&self) -> Scale {
        Scale::for_range(self.range[0], self.range[1])
    }

    fn height_of(&self, number: f32) -> f32 {
        match self.heights.numbers() {
            Numbers::Metres => number,
            Numbers::Shares(most) => {
                let [low, high] = self.range;
                low + number / f32::from(most) * (high - low)
            }
        }
    }

    /// How many heights of the source are between two that are written, along x and z.
    fn blur(&self) -> [i64; 2] {
        let step = f64::from(SPACING) * f64::from(1_u32 << level_for(Source::spacing(self)));
        self.spacing.map(|own| ((step / own).round() as i64).max(1))
    }
}

/// A part of an [`Import`].
#[derive(Debug)]
pub struct ImportGround<'a> {
    import: &'a Import,
    heights: Part,
    masks: [Option<Part>; LAYERS.len()],
    blur: [i64; 2],
}

impl Source for Import {
    type Ground<'a> = ImportGround<'a>;

    fn spacing(&self) -> f32 {
        self.spacing[0].min(self.spacing[1]) as f32
    }

    fn ground(&self, corner: [f64; 2], side: f64) -> Result<ImportGround<'_>> {
        let around = f64::from(Source::spacing(self).max(SPACING)) * 2.0 + 4.0;
        let blur = self.blur();
        let part = |raster: &Raster, spacing: [f64; 2], more: [i64; 2]| {
            let first =
                [0, 1].map(|i| ((corner[i] - around) / spacing[i]).floor() as i64 - more[i]);
            let last =
                [0, 1].map(|i| ((corner[i] + side + around) / spacing[i]).ceil() as i64 + more[i]);
            raster.part(first, last)
        };
        let mut heights = part(&self.heights, self.spacing, blur.map(|n| n + 2))?;
        heights.fill(match self.heights.numbers() {
            Numbers::Metres => self.range[0],
            Numbers::Shares(_) => 0.0,
        });
        let mut masks = [const { None }; LAYERS.len()];
        for (to, mask) in masks.iter_mut().zip(&self.masks) {
            if let Some(mask) = mask {
                let spacing = [0, 1].map(|i| self.metres()[i] / (mask.size()[i] - 1) as f64);
                *to = Some(part(mask, spacing, [1; 2])?);
            }
        }
        Ok(ImportGround {
            import: self,
            heights,
            masks,
            blur,
        })
    }
}

impl Ground for ImportGround<'_> {
    fn height(&self, x: f64, z: f64) -> f32 {
        let own = &self.heights;
        let at = [x / self.import.spacing[0], z / self.import.spacing[1]];
        if self.blur.iter().any(|n| *n > 1) {
            // Many heights become one, and all of them count.
            let first = [0, 1].map(|i| {
                let half = (self.blur[i] - 1) as f64 / 2.0;
                (at[i] - half).round() as i64
            });
            let mut sum = 0.0;
            for z in 0..self.blur[1] {
                for x in 0..self.blur[0] {
                    sum += f64::from(own.at(first[0] + x, first[1] + z));
                }
            }
            let mean = sum / (self.blur[0] * self.blur[1]) as f64;
            return self.import.height_of(mean as f32);
        }
        let first = at.map(|v| v.floor() as i64);
        let [across, down] = [0, 1].map(|i| (at[i] - first[i] as f64) as f32);
        let rows = [-1, 0, 1, 2].map(|j| {
            let row = [-1, 0, 1, 2].map(|i| own.at(first[0] + i, first[1] + j));
            curve(row, across)
        });
        self.import.height_of(curve(rows, down))
    }

    fn layers(&self, x: f64, z: f64) -> [f32; LAYERS.len()] {
        let mut layers = [0.0; LAYERS.len()];
        if self.masks.iter().all(Option::is_none) {
            let step = self.import.spacing.map(|v| v.max(f64::from(SPACING)));
            let slope = |a: f32, b: f32, step: f64| f64::from(a - b) / (2.0 * step);
            let across = slope(
                self.height(x - step[0], z),
                self.height(x + step[0], z),
                step[0],
            );
            let down = slope(
                self.height(x, z - step[1]),
                self.height(x, z + step[1]),
                step[1],
            );
            let rock = ((across.hypot(down) - 0.6) / 0.35).clamp(0.0, 1.0) as f32;
            (layers[0], layers[1]) = (1.0 - rock, rock);
            return layers;
        }
        let metres = self.import.metres();
        for (i, layer) in layers.iter_mut().enumerate() {
            let (Some(part), Some(mask)) = (&self.masks[i], &self.import.masks[i]) else {
                continue;
            };
            let Numbers::Shares(most) = mask.numbers() else {
                continue;
            };
            let place = |v: f64, i: usize| v / metres[i] * (mask.size()[i] - 1) as f64;
            let (x, z) = (place(x, 0), place(z, 1));
            let (left, top) = (x.floor(), z.floor());
            let (across, down) = ((x - left) as f32, (z - top) as f32);
            let at = |i: i64, j: i64| part.at(left as i64 + i, top as i64 + j);
            let row = |j| at(0, j) * (1.0 - across) + at(1, j) * across;
            *layer = (row(0) * (1.0 - down) + row(1) * down) / f32::from(most);
        }
        if self.masks[0].is_none() {
            // What nobody speaks about is grass.
            layers[0] = (1.0 - layers[1..4].iter().sum::<f32>()).max(0.0);
        }
        layers
    }
}

/// What is written by [`Land::export`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    /// The heights, with 16 bits. Black is [`Scale::floor`], and white is 65535 steps higher.
    Heights,
    /// How much there is of one of the [`LAYERS`], with 8 bits.
    Layer(usize),
}

impl Land {
    /// The pixels of a picture of a level, along x and z. None if there is no land.
    pub fn export_size(&self, picture: Picture, level: u8) -> Option<[usize; 2]> {
        let (first, last) = self.corners(level)?;
        let quads = match picture {
            Picture::Heights => PAGE_QUADS,
            Picture::Layer(_) => WEIGHT_QUADS,
        };
        Some([last.x - first.x, last.z - first.z].map(|n| (n as usize + 1) * quads + 1))
    }

    fn corners(&self, level: u8) -> Option<(PageId, PageId)> {
        let level = level.min(SECTOR_LEVEL);
        let mut all = self.level(level);
        let one = all.next()?;
        Some(all.fold((one, one), |(mut low, mut high), page| {
            (low.x, low.z) = (low.x.min(page.x), low.z.min(page.z));
            (high.x, high.z) = (high.x.max(page.x), high.z.max(page.z));
            (low, high)
        }))
    }

    /// Writes a picture that other programs can read: a PNG, or raw numbers if the path ends with
    /// `.raw` or `.r16`. At level 0 heights are 2 m apart, and each level up to 2 doubles that.
    /// Places without land are at its height of nothing.
    ///
    /// # Errors
    ///
    /// If something cannot be read or written. Then the file is not whole.
    pub fn export(&self, picture: Picture, level: u8, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        let none = || Error::other("there is no land");
        let size = self.export_size(picture, level).ok_or_else(none)?;
        let ending = path.extension().unwrap_or_default().to_string_lossy();
        let file = BufWriter::new(File::create(path)?);
        if matches!(ending.to_lowercase().as_str(), "raw" | "r16") {
            let mut file = file;
            self.write_rows(picture, level, &mut file, |number| number.to_le_bytes())?;
            return file.flush();
        }
        let sides = size.map(u32::try_from);
        let [Ok(wide), Ok(high)] = sides else {
            return Err(Error::other("too large for a picture"));
        };
        let mut encoder = png::Encoder::new(file, wide, high);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(match picture {
            Picture::Heights => png::BitDepth::Sixteen,
            Picture::Layer(_) => png::BitDepth::Eight,
        });
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header()?;
        let mut stream = writer.stream_writer()?;
        self.write_rows(picture, level, &mut stream, |number| number.to_be_bytes())?;
        stream.finish()?;
        Ok(())
    }

    /// One row of pages is in the memory at a time.
    fn write_rows(
        &self,
        picture: Picture,
        level: u8,
        to: &mut impl Write,
        bytes: impl Fn(u16) -> [u8; 2],
    ) -> Result<()> {
        let level = level.min(SECTOR_LEVEL);
        let Some((first, last)) = self.corners(level) else {
            return Ok(());
        };
        let empty = self.scale().number(self.scale().empty);
        let quads = match picture {
            Picture::Heights => PAGE_QUADS,
            Picture::Layer(_) => WEIGHT_QUADS,
        };
        let wide = (last.x - first.x + 1) as usize * quads + 1;
        for z in first.z..=last.z {
            let mut rows = vec![
                match picture {
                    Picture::Heights => empty,
                    Picture::Layer(_) => 0,
                };
                wide * (quads + 1)
            ];
            for x in first.x..=last.x {
                let Some(page) = self.find(PageId { level, x, z })? else {
                    continue;
                };
                let from = (x - first.x) as usize * quads;
                for row in 0..=quads {
                    let to = &mut rows[row * wide + from..][..=quads];
                    match picture {
                        Picture::Heights => {
                            to.copy_from_slice(&page.heights[row * HEIGHT_SIDE..][..HEIGHT_SIDE]);
                        }
                        Picture::Layer(layer) => {
                            let layer = layer.min(LAYERS.len() - 1);
                            let own = &page.weights[layer / 4][row * WEIGHT_SIDE..][..WEIGHT_SIDE];
                            for (to, own) in to.iter_mut().zip(own) {
                                *to = own[layer % 4].into();
                            }
                        }
                    }
                }
            }
            // The last row of a page is the first one of the next.
            let count = if z == last.z { quads + 1 } else { quads };
            let rows = &rows[..count * wide];
            let bytes: Vec<u8> = match picture {
                Picture::Heights => rows.iter().flat_map(|n| bytes(*n)).collect(),
                Picture::Layer(_) => rows.iter().map(|n| *n as u8).collect(),
            };
            to.write_all(&bytes)?;
        }
        Ok(())
    }
}
