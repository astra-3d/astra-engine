//! Pictures on surfaces.

use std::fmt;
use std::path::Path;

use crate::Gpu;

/// Places in the table of textures that all materials share.
pub(crate) const MAX_TEXTURES: u32 = 1024;

/// The largest width or height that every supported device accepts.
const MAX_SIDE: u32 = 8192;

/// What the numbers in an image mean.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageKind {
    /// Red, green and blue in sRGB, and opacity.
    Color,
    /// Plain numbers, such as roughness.
    Data,
}

/// A picture for a surface, row by row from the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// Width and height in pixels.
    pub size: [u32; 2],
    /// The pixels.
    pub pixels: Vec<[u8; 4]>,
    /// What they mean.
    pub kind: ImageKind,
}

/// Why an image was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageError {
    /// The number of pixels does not fit its size.
    WrongLength,
    /// It has no pixels, or a side of more than 8192.
    WrongSize,
    /// The scene has 1024 textures, which is all there is room for.
    TooMany,
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::WrongLength => "the number of pixels does not fit the size of the image",
            Self::WrongSize => "the image is empty or has a side of more than 8192 pixels",
            Self::TooMany => "the scene has no room for more textures",
        })
    }
}

impl std::error::Error for ImageError {}

impl Image {
    /// Reads a PNG or JPEG file.
    ///
    /// # Errors
    ///
    /// Tells why the file cannot be read, for people.
    pub fn read(path: impl AsRef<Path>, kind: ImageKind) -> Result<Self, String> {
        let read = || {
            let reader = image::ImageReader::open(path.as_ref())?.with_guessed_format()?;
            // Its own limits keep a small file from asking for all memory.
            reader.decode()
        };
        let image = read().map_err(|error| error.to_string())?.into_rgba8();
        let image = Self {
            size: image.dimensions().into(),
            pixels: image.pixels().map(|p| p.0).collect(),
            kind,
        };
        image.check().map_err(|error| error.to_string())?;
        Ok(image)
    }

    pub(super) const WHITE: Self = Self {
        size: [1, 1],
        pixels: Vec::new(),
        kind: ImageKind::Color,
    };

    pub(super) fn check(&self) -> Result<(), ImageError> {
        let [width, height] = self.size;
        if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
            return Err(ImageError::WrongSize);
        }
        if self.pixels.len() != width as usize * height as usize {
            return Err(ImageError::WrongLength);
        }
        Ok(())
    }

    /// The picture at half the size. Colours are averaged as amounts of light.
    fn half(&self) -> Self {
        let [width, height] = self.size;
        let size = [(width / 2).max(1), (height / 2).max(1)];
        let light: [f32; 256] = std::array::from_fn(|i| {
            let value = i as f32 / 255.0;
            match self.kind {
                ImageKind::Color => to_linear(value),
                ImageKind::Data => value,
            }
        });
        let number = |light| {
            byte(
                255.0
                    * match self.kind {
                        ImageKind::Color => to_srgb(light),
                        ImageKind::Data => light,
                    },
            )
        };
        let mut pixels = Vec::with_capacity(size[0] as usize * size[1] as usize);
        for y in 0..size[1] {
            for x in 0..size[0] {
                let mut sum = [0.0; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let x = (x * 2 + dx).min(width - 1);
                    let y = (y * 2 + dy).min(height - 1);
                    let pixel = self.pixels[(y * width + x) as usize];
                    for (sum, value) in sum[..3].iter_mut().zip(pixel) {
                        *sum += light[usize::from(value)] / 4.0;
                    }
                    sum[3] += f32::from(pixel[3]) / 4.0;
                }
                let [r, g, b] = [sum[0], sum[1], sum[2]].map(number);
                pixels.push([r, g, b, byte(sum[3])]);
            }
        }
        Self {
            size,
            pixels,
            kind: self.kind,
        }
    }
}

fn byte(value: f32) -> u8 {
    value.round() as u8
}

fn to_linear(v: f32) -> f32 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// The part of the pixels that is not a hole, if the picture has holes and other pixels.
fn covered(image: &Image) -> Option<f32> {
    let solid = image.pixels.iter().filter(|p| p[3] >= 128).count();
    let has_both = image.kind == ImageKind::Color && solid > 0 && solid < image.pixels.len();
    has_both.then(|| solid as f32 / image.pixels.len() as f32)
}

/// Makes as many pixels solid as there were in the finest version. Otherwise leaves would get
/// thinner and vanish with the distance, as their opacity is averaged.
fn cover(image: &mut Image, part: f32) {
    let mut counts = [0_usize; 256];
    for pixel in &image.pixels {
        counts[usize::from(pixel[3])] += 1;
    }
    let wanted = (part * image.pixels.len() as f32).round().max(1.0) as usize;
    let mut solid = 0;
    let least = (1..256).rev().find(|value| {
        solid += counts[*value];
        solid >= wanted
    });
    let scale = 128.0 / least.unwrap_or(1) as f32;
    for pixel in &mut image.pixels {
        pixel[3] = byte((f32::from(pixel[3]) * scale).min(255.0));
    }
}

/// A picture, and once it is made ready all smaller versions of it.
#[derive(Clone, Debug)]
pub(super) struct Sizes(Vec<Image>);

impl From<Image> for Sizes {
    fn from(image: Image) -> Self {
        Self(vec![image])
    }
}

impl Sizes {
    pub fn full(&self) -> &Image {
        &self.0[0]
    }

    /// Makes the smaller versions, down to a single pixel. This takes a while for large pictures,
    /// and nothing if they are there.
    pub fn make(&mut self) {
        let full = &mut self.0[0];
        if *full == Image::WHITE {
            full.pixels.push([255; 4]);
        }
        let [width, height] = full.size;
        let levels = width.max(height).ilog2() as usize + 1;
        if self.0.len() == levels {
            return;
        }
        let full = &self.0[0];
        let part = covered(full);
        let mut last = full.half();
        while self.0.len() < levels {
            let next = last.half();
            let mut shown = std::mem::replace(&mut last, next);
            if let Some(part) = part {
                cover(&mut shown, part);
            }
            self.0.push(shown);
        }
    }
}

/// Creates a texture with all smaller versions. Returns it and the number of bytes sent.
pub(super) fn upload(gpu: &Gpu, mut sizes: Sizes) -> (wgpu::TextureView, u64) {
    sizes.make();
    let image = sizes.full();
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("material"),
        size: extent(image.size),
        mip_level_count: sizes.0.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: match image.kind {
            ImageKind::Color => wgpu::TextureFormat::Rgba8UnormSrgb,
            ImageKind::Data => wgpu::TextureFormat::Rgba8Unorm,
        },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let mut sent = 0;
    for (level, image) in (0..).zip(&sizes.0) {
        let bytes = image.pixels.as_flattened();
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                mip_level: level,
                ..texture.as_image_copy()
            },
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(image.size[0] * 4),
                rows_per_image: None,
            },
            extent(image.size),
        );
        sent += bytes.len() as u64;
    }
    (texture.create_view(&Default::default()), sent)
}

fn extent([width, height]: [u32; 2]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

/// Repeats textures, blends between their versions and keeps slanted ones sharp.
pub(super) fn sampler(gpu: &Gpu) -> wgpu::Sampler {
    gpu.device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("material"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 8,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halving_averages_light_and_not_numbers() {
        let mut image = Image {
            size: [2, 1],
            pixels: vec![[0, 0, 0, 0], [255, 255, 255, 255]],
            kind: ImageKind::Color,
        };
        let half = image.half();
        assert_eq!(half.size, [1, 1]);
        // Half the light is 188 in sRGB, not 128. Opacity is a plain number.
        assert_eq!(half.pixels, [[188, 188, 188, 128]]);
        image.kind = ImageKind::Data;
        assert_eq!(image.half().pixels, [[128; 4]]);
    }

    #[test]
    fn holes_do_not_grow_with_the_distance() {
        // A leaf on every fourth pixel.
        let pixels = (0..64 * 64).map(|i| {
            let is_leaf = i % 2 == 0 && i / 64 % 2 == 0;
            [255, 255, 255, if is_leaf { 255 } else { 0 }]
        });
        let mut image = Image {
            size: [64, 64],
            pixels: pixels.collect(),
            kind: ImageKind::Color,
        };
        let part = covered(&image).unwrap();
        assert_eq!(part, 0.25);
        image = image.half();
        assert_eq!(covered(&image), None);
        cover(&mut image, part);
        assert!(image.pixels.iter().any(|p| p[3] >= 128));
        image.kind = ImageKind::Data;
        assert_eq!(covered(&image), None);
    }

    #[test]
    fn images_of_the_wrong_size_are_refused() {
        let image = |size, count| Image {
            size,
            pixels: vec![[0; 4]; count],
            kind: ImageKind::Data,
        };
        assert_eq!(image([2, 2], 4).check(), Ok(()));
        assert_eq!(image([2, 2], 3).check(), Err(ImageError::WrongLength));
        assert_eq!(image([0, 2], 0).check(), Err(ImageError::WrongSize));
        assert_eq!(image([9000, 1], 9000).check(), Err(ImageError::WrongSize));
    }
}
