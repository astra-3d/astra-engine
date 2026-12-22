//! Pictures of the sky.

use std::fmt;
use std::sync::Arc;

use astra_engine_client::prelude::*;
use astra_engine_client::render::{Image, wgpu};

/// The largest side of a face that every supported device accepts and that still has a sane
/// size in memory: 134 MB with all smaller versions.
const MAX_SIDE: u32 = 2048;

/// A picture around the world. Insert it as a resource to show it, replace it to show another
/// one, and remove it to have only the computed sky.
///
/// ```no_run
/// use ae_gem_atmosphere_client::{SkyImage, Skybox};
/// use astra_engine_client::prelude::*;
///
/// fn stars(mut commands: Commands) {
///     let file = std::fs::read("stars.hdr").expect("the game has this file");
///     let image = SkyImage::from_hdr(&file).expect("it is a picture");
///     commands.insert_resource(Skybox::behind(image));
/// }
/// ```
#[derive(Resource, Clone, Debug)]
pub struct Skybox {
    /// The picture. A copy of it shares its memory.
    pub image: SkyImage,
    /// How the picture is turned.
    pub rotation: Quat,
    /// All light of the picture is multiplied by this.
    pub brightness: f32,
    /// Whether it replaces the sky.
    pub place: SkyboxPlace,
}

/// Where a [`Skybox`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkyboxPlace {
    /// Outside of the air, like stars, planets and nebulas. By day the sky outshines it, and
    /// at the horizon it fades.
    Behind,
    /// In place of the computed sky, without a computed disc of the sun. Its light also
    /// becomes the light of the sky on the ground, and far things fade into its colours.
    /// [`Sun::direction`] should be where the picture has its sun.
    Instead,
}

impl Skybox {
    /// Shows a picture outside of the air.
    pub fn behind(image: SkyImage) -> Self {
        Self {
            image,
            rotation: Quat::IDENTITY,
            brightness: 1.0,
            place: SkyboxPlace::Behind,
        }
    }

    /// Shows a picture in place of the computed sky.
    pub fn instead(image: SkyImage) -> Self {
        Self {
            place: SkyboxPlace::Instead,
            ..Self::behind(image)
        }
    }

    /// The light that level ground gets from it.
    pub(crate) fn ambient(&self) -> Vec3 {
        // A turned picture has another half above the horizon.
        let up = self.rotation.inverse() * Vec3::Y;
        self.image.light_on(up) * self.brightness
    }
}

/// Why a picture of the sky was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkyImageError {
    /// The number of pixels does not fit the size.
    WrongLength,
    /// A panorama is twice as wide as high. The six faces of a cube are squares of the same
    /// size, of at most 2,048 pixels.
    WrongSize,
    /// It is not a Radiance file (`.hdr`), or it is damaged.
    NotHdr,
}

impl fmt::Display for SkyImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::WrongLength => "the number of pixels does not fit the size of the picture",
            Self::WrongSize => {
                "a panorama has to be twice as wide as high, and faces squares of one size, \
                 of at most 2048 pixels"
            }
            Self::NotHdr => "this is not a Radiance picture, or it is damaged",
        })
    }
}

impl std::error::Error for SkyImageError {}

/// The faces of a cube, as the GPU takes them, with all smaller versions.
#[derive(Clone)]
pub struct SkyImage(Arc<Faces>);

struct Faces {
    side: u32,
    /// Face by face, and in each the largest version first.
    texels: Vec<u32>,
    /// What a white surface sends back: from all sides, and more or less of it along x, y
    /// and z.
    light: [Vec3; 4],
}

impl fmt::Debug for SkyImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SkyImage({} x {0} x 6)", self.0.side)
    }
}

impl SkyImage {
    /// A panorama, as cameras and most tools make them: row by row from the top, twice as
    /// wide as high, with linear light. Its middle looks north, against z.
    ///
    /// # Errors
    ///
    /// If the size or the number of pixels is wrong.
    pub fn from_panorama(size: [u32; 2], pixels: &[[f32; 3]]) -> Result<Self, SkyImageError> {
        let [width, height] = size;
        if height == 0 || width / 2 != height || width % 2 != 0 {
            return Err(SkyImageError::WrongSize);
        }
        if pixels.len() as u64 != u64::from(width) * u64::from(height) {
            return Err(SkyImageError::WrongLength);
        }
        // About as many pixels around the horizon as the panorama has.
        let side = (width / 4).next_power_of_two().clamp(1, MAX_SIDE);
        let at = |x: i64, y: i64| {
            let x = x.rem_euclid(i64::from(width)) as usize;
            let y = y.clamp(0, i64::from(height) - 1) as usize;
            Vec3::from(pixels[y * width as usize + x])
        };
        Ok(Self::new(side, |way| {
            let way = way.normalize();
            let around = way.x.atan2(-way.z) / std::f32::consts::TAU + 0.5;
            let down = way.y.clamp(-1.0, 1.0).acos() / std::f32::consts::PI;
            let (x, y) = (around * width as f32 - 0.5, down * height as f32 - 0.5);
            let (left, top) = (x.floor(), y.floor());
            let (right_part, low_part) = (x - left, y - top);
            let (left, top) = (left as i64, top as i64);
            let row = |y| at(left, y).lerp(at(left + 1, y), right_part);
            row(top).lerp(row(top + 1), low_part)
        }))
    }

    /// The content of a Radiance file (`.hdr`) with a panorama.
    ///
    /// # Errors
    ///
    /// If it is no such file, it is damaged, or the picture is not twice as wide as high.
    pub fn from_hdr(file: &[u8]) -> Result<Self, SkyImageError> {
        let (size, pixels) = read_hdr(file).ok_or(SkyImageError::NotHdr)?;
        Self::from_panorama(size, &pixels)
    }

    /// Six pictures: right, left, up, down, front and back. Tools call this a cube map and
    /// the faces +x, -x, +y, -y, +z and -z. The front looks north, against z.
    ///
    /// # Errors
    ///
    /// If they are not squares of the same size, or have the wrong number of pixels.
    pub fn from_faces(faces: &[Image; 6]) -> Result<Self, SkyImageError> {
        let side = faces[0].size[0];
        if !(1..=MAX_SIDE).contains(&side) || faces.iter().any(|f| f.size != [side; 2]) {
            return Err(SkyImageError::WrongSize);
        }
        if faces
            .iter()
            .any(|f| f.pixels.len() != (side * side) as usize)
        {
            return Err(SkyImageError::WrongLength);
        }
        let light: [f32; 256] = std::array::from_fn(|i| {
            let v = i as f32 / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        let side_of = side as usize;
        // For such pictures z goes away from the eye and in the world towards it. So front
        // and back change places, and all pictures are mirrored.
        let levels = std::array::from_fn(|i| {
            let face = &faces[[0, 1, 2, 3, 5, 4][i]].pixels;
            let is_side = !(2..4).contains(&i);
            let places = (0..side_of).flat_map(|y| (0..side_of).map(move |x| (x, y)));
            places
                .map(|(x, y)| match is_side {
                    true => &face[y * side_of + side_of - 1 - x],
                    false => &face[(side_of - 1 - y) * side_of + x],
                })
                .map(|&[r, g, b, _]| Vec3::from([r, g, b].map(|c| light[usize::from(c)])))
                .collect()
        });
        Ok(Self::pack(side, levels))
    }

    /// Asks `light` for the light from each direction.
    fn new(side: u32, light: impl Fn(Vec3) -> Vec3) -> Self {
        let faces = std::array::from_fn(|face| {
            let texels = (0..side).flat_map(|y| (0..side).map(move |x| (x, y)));
            texels
                .map(|(x, y)| {
                    let at = |i: u32| (i as f32 + 0.5) / side as f32 * 2.0 - 1.0;
                    light(way_of(face, at(x), at(y)))
                })
                .collect()
        });
        Self::pack(side, faces)
    }

    fn pack(side: u32, faces: [Vec<Vec3>; 6]) -> Self {
        let mut texels = Vec::with_capacity((side * side * 8) as usize);
        let mut light = [Vec3::ZERO; 4];
        let mut all = 0.0;
        for (face, mut level) in faces.into_iter().enumerate() {
            let mut side = side as usize;
            let mut is_counted = false;
            loop {
                if side <= 16 && !is_counted {
                    is_counted = true;
                    for (i, texel) in level.iter().enumerate() {
                        let at = |i: usize| (i as f32 + 0.5) / side as f32 * 2.0 - 1.0;
                        let way = way_of(face, at(i % side), at(i / side));
                        // Texels in corners are further away and seen at an angle.
                        let part = way.length_squared().powf(-1.5) / (side * side) as f32;
                        let way = way.normalize() * 2.0;
                        for (sum, along) in light.iter_mut().zip([1.0, way.x, way.y, way.z]) {
                            *sum += *texel * (part * along);
                        }
                        all += part;
                    }
                }
                texels.extend(level.iter().map(|light| shared_exponent(*light)));
                if side == 1 {
                    break;
                }
                let half = side / 2;
                level = (0..half * half)
                    .map(|i| {
                        let (x, y) = (i % half * 2, i / half * 2);
                        let at = |dx, dy| level[((y + dy) * side) + x + dx];
                        (at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / 4.0
                    })
                    .collect();
                side = half;
            }
        }
        Self(Arc::new(Faces {
            side,
            texels,
            light: light.map(|sum| sum / all),
        }))
    }

    /// The light that a white surface sends back, if this is all there is.
    fn light_on(&self, normal: Vec3) -> Vec3 {
        let [even, x, y, z] = self.0.light;
        (even + x * normal.x + y * normal.y + z * normal.z).max(Vec3::ZERO)
    }

    /// Whether both share one picture.
    pub(crate) fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub(crate) fn upload(&self, gpu: &Gpu) -> wgpu::TextureView {
        let side = self.0.side;
        let levels = side.ilog2() + 1;
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("skybox"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 6,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgb9e5Ufloat,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let mut rest = &self.0.texels[..];
        for face in 0..6 {
            for level in 0..levels {
                let side = side >> level;
                let (now, later) = rest.split_at((side * side) as usize);
                rest = later;
                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: level,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: 0,
                            z: face,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytemuck::cast_slice(now),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(side * 4),
                        rows_per_image: None,
                    },
                    wgpu::Extent3d {
                        width: side,
                        height: side,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
        texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::Cube),
            ..Default::default()
        })
    }

    /// One dark pixel on each side.
    pub(crate) fn dark() -> Self {
        Self::new(1, |_| Vec3::ZERO)
    }
}

/// The direction of a place on a face of a cube map on the GPU, from -1 to 1 along its
/// columns and rows.
fn way_of(face: usize, x: f32, y: f32) -> Vec3 {
    match face {
        0 => Vec3::new(1.0, -y, -x),
        1 => Vec3::new(-1.0, -y, x),
        2 => Vec3::new(x, 1.0, y),
        3 => Vec3::new(x, -1.0, -y),
        4 => Vec3::new(x, -y, 1.0),
        _ => Vec3::new(-x, -y, -1.0),
    }
}

/// Three numbers of 9 bits that share an exponent of 5 bits (`Rgb9e5Ufloat`).
fn shared_exponent(light: Vec3) -> u32 {
    // Numbers that are not finite become 0. This is the largest value of the format.
    let light = light.to_array().map(|c| {
        if c.is_finite() {
            c.clamp(0.0, 65_408.0)
        } else {
            0.0
        }
    });
    let most = light.into_iter().fold(0.0, f32::max);
    if most < 1e-9 {
        return 0;
    }
    let mut exponent = (most.log2().floor() as i32).max(-16) + 16;
    let step = |exponent: i32| 2.0_f32.powi(exponent - 24);
    if (most / step(exponent)).round() >= 512.0 {
        exponent += 1;
    }
    let [r, g, b] = light.map(|c| (c / step(exponent)).round() as u32);
    (exponent as u32) << 27 | b << 18 | g << 9 | r
}

type Pixels = ([u32; 2], Vec<[f32; 3]>);

/// Reads a Radiance file. The file may come from anywhere, so nothing in it is trusted.
fn read_hdr(file: &[u8]) -> Option<Pixels> {
    if !file.starts_with(b"#?") {
        return None;
    }
    // Text up to an empty line, then the size, then the pixels.
    let end = file.windows(2).position(|pair| pair == b"\n\n")?;
    let rest = &file[end + 2..];
    let line = rest.iter().position(|&byte| byte == b'\n')?;
    let size = std::str::from_utf8(&rest[..line]).ok()?;
    let words: Vec<&str> = size.split_whitespace().collect();
    let ["-Y", height, "+X", width] = words[..] else {
        return None;
    };
    let [width, height]: [u32; 2] = [width.parse().ok()?, height.parse().ok()?];
    if width == 0 || height == 0 || width > 32_768 || height > 16_384 {
        return None;
    }
    let mut bytes = rest[line + 1..].iter().copied();
    // Memory grows with what the file has, and not with what it says that it has.
    let mut pixels = Vec::new();
    let columns = width as usize;
    let mut row = vec![[0_u8; 4]; columns];
    for _ in 0..height {
        let first = [bytes.next()?, bytes.next()?, bytes.next()?, bytes.next()?];
        let is_packed = first[0] == 2 && first[1] == 2 && first[2] < 128;
        if is_packed {
            if usize::from(first[2]) << 8 | usize::from(first[3]) != columns {
                return None;
            }
            for channel in 0..4 {
                let mut x = 0;
                while x < columns {
                    let count = usize::from(bytes.next()?);
                    let (count, same) = match count {
                        0 => return None,
                        129.. => (count - 128, Some(bytes.next()?)),
                        _ => (count, None),
                    };
                    for pixel in row.get_mut(x..x + count)? {
                        pixel[channel] = match same {
                            Some(value) => value,
                            None => bytes.next()?,
                        };
                    }
                    x += count;
                }
            }
        } else {
            row[0] = first;
            for pixel in &mut row[1..] {
                *pixel = [bytes.next()?, bytes.next()?, bytes.next()?, bytes.next()?];
            }
        }
        pixels.extend(row.iter().map(|&[r, g, b, e]| {
            let step = if e == 0 {
                0.0
            } else {
                2.0_f32.powi(i32::from(e) - 136)
            };
            [r, g, b].map(|c| f32::from(c) * step)
        }));
    }
    Some(([width, height], pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unpack(texel: u32) -> Vec3 {
        let step = 2.0_f32.powi((texel >> 27) as i32 - 24);
        Vec3::from([0, 9, 18].map(|shift| (texel >> shift & 511) as f32 * step))
    }

    #[test]
    fn colours_survive_being_packed() {
        for light in [
            Vec3::ZERO,
            Vec3::ONE,
            Vec3::new(0.999, 0.01, 0.5),
            Vec3::new(1_023.9, 3.0, 700.0),
            Vec3::new(0.001, 0.0005, 0.0),
            Vec3::splat(65_408.0),
        ] {
            let error = (unpack(shared_exponent(light)) - light).abs().max_element();
            assert!(error <= light.max_element() / 500.0, "{light}: {error}");
        }
        assert_eq!(shared_exponent(Vec3::splat(f32::NAN)), 0);
        assert!(unpack(shared_exponent(Vec3::splat(1e30))).x > 65_000.0);
    }

    /// Red up, green north, blue east, and dark elsewhere.
    fn colored(way: Vec3) -> Vec3 {
        Vec3::new(way.y, -way.z, way.x).max(Vec3::ZERO)
    }

    #[test]
    fn a_panorama_keeps_its_directions() {
        let size = [256_u32, 128];
        let pixels: Vec<[f32; 3]> = (0..size[1])
            .flat_map(|y| (0..size[0]).map(move |x| (x, y)))
            .map(|(x, y)| {
                let around = ((x as f32 + 0.5) / 256.0 - 0.5) * std::f32::consts::TAU;
                let down = (y as f32 + 0.5) / 128.0 * std::f32::consts::PI;
                let way = Vec3::new(
                    around.sin() * down.sin(),
                    down.cos(),
                    -around.cos() * down.sin(),
                );
                colored(way).to_array()
            })
            .collect();
        let image = SkyImage::from_panorama(size, &pixels).unwrap();
        assert_eq!(image.0.side, 64);
        let face = image.0.texels.len() / 6;
        for i in 0..6 {
            let found = unpack(image.0.texels[i * face + 32 * 64 + 32]);
            let wanted = colored(way_of(i, 0.0, 0.0));
            assert!((found - wanted).abs().max_element() < 0.03, "{i}: {found}");
        }
        assert_eq!(
            SkyImage::from_panorama([256, 100], &pixels).unwrap_err(),
            SkyImageError::WrongSize
        );
        assert_eq!(
            SkyImage::from_panorama([128, 64], &pixels).unwrap_err(),
            SkyImageError::WrongLength
        );
    }

    #[test]
    fn light_from_above_falls_on_the_ground() {
        let even = SkyImage::new(8, |_| Vec3::ONE);
        assert!((even.light_on(Vec3::Y) - 1.0).abs().max_element() < 0.01);
        let above = SkyImage::new(32, |way| Vec3::splat(f32::from(way.y > 0.0)));
        for (up, wanted) in [(Vec3::Y, 1.0), (Vec3::X, 0.5), (Vec3::NEG_Y, 0.0)] {
            let light = above.light_on(up).x;
            assert!((light - wanted).abs() < 0.02, "{up}: {light}");
        }
        let turned = Skybox {
            rotation: Quat::from_rotation_x(std::f32::consts::PI),
            ..Skybox::instead(above)
        };
        assert!(turned.ambient().x < 0.02);
    }

    #[test]
    fn radiance_files_are_read_and_damaged_ones_refused() {
        let mut file = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 4 +X 8\n".to_vec();
        for y in 0..4_u8 {
            file.extend([2, 2, 0, 8]);
            // Red: a run. Green and blue: single values. The exponent for 1/256 steps: a run.
            file.extend([128 + 8, 64]);
            file.extend([8, 0, 1, 2, 3, 4, 5, 6, 7]);
            file.extend([3, y, y, y, 128 + 5, 9]);
            file.extend([128 + 8, 128]);
        }
        let (size, pixels) = read_hdr(&file).unwrap();
        assert_eq!((size, pixels.len()), ([8, 4], 32));
        assert_eq!(pixels[8 * 2 + 5], [0.25, 5.0 / 256.0, 9.0 / 256.0]);
        assert!(SkyImage::from_hdr(&file).is_ok());

        // Cut short anywhere, it is an error and not a panic.
        for length in 0..file.len() {
            assert!(read_hdr(&file[..length]).is_none(), "{length}");
        }
        let huge = b"#?RADIANCE\n\n-Y 16384 +X 32768\nabc";
        assert_eq!(SkyImage::from_hdr(huge).unwrap_err(), SkyImageError::NotHdr);
        // Any other byte gives a picture or an error.
        for place in 0..file.len() {
            for value in [0, 1, 2, 127, 128, 255] {
                let mut file = file.clone();
                file[place] = value;
                let _ = SkyImage::from_hdr(&file);
            }
        }
    }

    #[test]
    fn faces_have_to_be_squares_of_one_size() {
        let face = |side: u32| Image {
            size: [side, side],
            pixels: vec![[255, 255, 255, 255]; (side * side) as usize],
            kind: astra_engine_client::render::ImageKind::Color,
        };
        let same = std::array::from_fn(|_| face(4));
        let image = SkyImage::from_faces(&same).unwrap();
        assert!((image.light_on(Vec3::Y) - 1.0).abs().max_element() < 0.01);
        let mut other = same.clone();
        other[3] = face(8);
        assert!(SkyImage::from_faces(&other).is_err());
        // Sides that are no power of two work as well.
        assert!(SkyImage::from_faces(&std::array::from_fn(|_| face(5))).is_ok());
    }
}
