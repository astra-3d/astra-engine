//! Pictures on surfaces.

use std::fmt;

use crate::Gpu;

/// Places in the table of textures that all materials share.
pub(crate) const MAX_TEXTURES: u32 = 1024;

/// The largest width or height that every supported device accepts.
const MAX_SIDE: u32 = 8192;

/// A picture for a surface: red, green, blue and opacity in sRGB, row by row from the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// Width and height in pixels.
    pub size: [u32; 2],
    /// The pixels.
    pub pixels: Vec<[u8; 4]>,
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
    pub(super) const WHITE: Self = Self {
        size: [1, 1],
        pixels: Vec::new(),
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
        let light: [f32; 256] = std::array::from_fn(|i| to_linear(i as f32 / 255.0));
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
                let [r, g, b] = [sum[0], sum[1], sum[2]].map(|v| byte(to_srgb(v) * 255.0));
                pixels.push([r, g, b, byte(sum[3])]);
            }
        }
        Self { size, pixels }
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

/// Creates a texture with all smaller versions. Returns it and the number of bytes sent.
pub(super) fn upload(gpu: &Gpu, mut image: Image) -> (wgpu::TextureView, u64) {
    if image == Image::WHITE {
        image.pixels.push([255; 4]);
    }
    let [width, height] = image.size;
    let levels = width.max(height).ilog2() + 1;
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("material"),
        size: extent(image.size),
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let mut sent = 0;
    for level in 0..levels {
        if level > 0 {
            image = image.half();
        }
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
        let image = Image {
            size: [2, 1],
            pixels: vec![[0, 0, 0, 0], [255, 255, 255, 255]],
        };
        let half = image.half();
        assert_eq!(half.size, [1, 1]);
        // Half the light is 188 in sRGB, not 128. Opacity is a plain number.
        assert_eq!(half.pixels, [[188, 188, 188, 128]]);
    }

    #[test]
    fn images_of_the_wrong_size_are_refused() {
        let image = |size, count| Image {
            size,
            pixels: vec![[0; 4]; count],
        };
        assert_eq!(image([2, 2], 4).check(), Ok(()));
        assert_eq!(image([2, 2], 3).check(), Err(ImageError::WrongLength));
        assert_eq!(image([0, 2], 0).check(), Err(ImageError::WrongSize));
        assert_eq!(image([9000, 1], 9000).check(), Err(ImageError::WrongSize));
    }
}
