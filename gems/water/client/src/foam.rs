//! Where the sea is white.
//!
//! Waves push the water together at their crests, and where that is most, they break. How much
//! it is at a place follows a bell curve, because it is a sum of many waves. So a limit can be
//! found that exactly the part of the sea is over that is white with a real wind. The same
//! holds for the average over the last seconds, which shows what is left behind a crest.
//!
//! Both depend on nothing but the moment, so all players see the same foam, and there is no
//! memory that could flicker.

use ae_gem_water::Wave;
use astra_engine_client::prelude::*;
use astra_engine_client::render::wgpu;

/// How many seconds foam lasts.
const LASTS: f32 = 4.0;
/// Which part of the foam is on crests that are breaking now.
const FRESH: f32 = 0.3;
/// The parts of the bell curves that come from the picture of foam and not from waves. As in
/// `water.wgsl`.
const RAGGED: f32 = 0.15;
/// The same for soft edges: of fresh foam, and of what is left behind. As in `water.wgsl`.
const SOFT: [f32; 2] = [0.1, 0.5];
/// Pixels along a side of the picture.
const SIZE: u32 = 512;

/// What the shader needs to know for all waves together.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Foam {
    /// One divided by the spread of the push now, and of its average over the last seconds.
    pub scale: [f32; 2],
    /// Over how many spreads there is foam.
    pub limit: [f32; 2],
}

/// How much a wave pushes the water together at its crest.
fn push(wave: &Wave, aside: f32) -> f32 {
    Vec2::from(wave.number()).length() * wave.height * aside
}

/// How far a wave turns while foam lasts, in radians.
pub fn turns_meanwhile(wave: &Wave) -> f32 {
    wave.beats as f32 / 3276.8 * std::f32::consts::TAU * LASTS
}

/// The part of the sea that is white, as measured by Monahan and O'Muircheartaigh in 1980.
fn white(wind: f32) -> f32 {
    (3.84e-6 * wind.max(0.0).powf(3.41)).min(0.35)
}

/// Over how many spreads a part of a bell curve is, for parts up to a half. From Abramowitz
/// and Stegun, 26.2.23.
fn limit(part: f32) -> f32 {
    let t = (-2.0 * part.max(1e-9).ln()).sqrt();
    let above = 2.515_517 + t * (0.802_853 + t * 0.010_328);
    t - above / (1.0 + t * (1.432_788 + t * (0.189_269 + t * 0.001_308)))
}

impl Foam {
    /// The foam that a wind of this speed makes on these waves, times `amount`.
    pub fn new(waves: &[Wave], aside: f32, wind: f32, amount: f32) -> Self {
        let mut squares = [0.0_f32; 2];
        for wave in waves {
            let square = push(wave, aside).powi(2) / 2.0;
            squares[0] += square;
            squares[1] += square / (1.0 + turns_meanwhile(wave).powi(2));
        }
        let wind = if wind.is_finite() { wind } else { 0.0 };
        let white = (white(wind) * amount).clamp(0.0, 0.45);
        let limit = |part: f32, soft: f32| limit(part * white) * (1.0 + RAGGED + soft).sqrt();
        Self {
            scale: squares.map(|square| 1.0 / square.max(1e-12).sqrt()),
            limit: [limit(FRESH, SOFT[0]), limit(1.0, SOFT[1])],
        }
    }
}

/// A square that repeats, with threads around bubbles of many sizes. Every brightness covers as
/// much of it as any other, so the part under a limit is the limit.
fn threads() -> Vec<u8> {
    let scatter = |x: u32, z: u32, seed: u32| {
        let mut n = x
            .wrapping_mul(0x9E37_79B1)
            .wrapping_add(z.wrapping_mul(0x85EB_CA77))
            .wrapping_add(seed.wrapping_mul(0xC2B2_AE3D));
        n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
        n = (n ^ (n >> 12)).wrapping_mul(0x297A_2D39);
        n ^ (n >> 15)
    };
    let part = |n: u32| (n >> 8) as f32 / 16_777_216.0;
    // The way to the closest edge between two bubbles, if `cells` of them fit along a side.
    let edge = |at: Vec2, cells: u32, seed: u32| {
        let at = at * cells as f32;
        let cell = at.floor();
        let mut closest = [f32::MAX; 2];
        for i in -1..=1 {
            for j in -1..=1 {
                let there = cell + Vec2::new(i as f32, j as f32);
                let wrapped = there.rem_euclid(Vec2::splat(cells as f32));
                let n = scatter(wrapped.x as u32, wrapped.y as u32, seed);
                let middle = there + Vec2::new(part(n), part(scatter(n, seed, 7)));
                let away = middle.distance(at);
                if away < closest[0] {
                    closest = [away, closest[0]];
                } else {
                    closest[1] = closest[1].min(away);
                }
            }
        }
        closest[1] - closest[0]
    };
    let mut values: Vec<(f32, usize)> = (0..(SIZE * SIZE) as usize)
        .map(|i| {
            let place = Vec2::new((i as u32 % SIZE) as f32, (i as u32 / SIZE) as f32);
            let at = place / SIZE as f32;
            // Larger bubbles bend the smaller ones.
            let bend = Vec2::new(edge(at, 5, 1), edge(at, 5, 2)) * 0.05;
            let bent = (at + bend).rem_euclid(Vec2::ONE);
            let value = edge(bent, 6, 3) * 0.55
                + edge(bent, 15, 4) * 0.6
                + edge(bent, 37, 5) * 0.5
                + edge(bent, 83, 8) * 0.35
                + edge(at, 151, 9) * 0.2
                + edge(at, 3, 6) * 0.2;
            (value, i)
        })
        .collect();
    values.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut threads = vec![0; values.len()];
    for (rank, (_, i)) in values.iter().enumerate() {
        threads[*i] = (rank * 256 / values.len()) as u8;
    }
    threads
}

/// Sends the picture of [`threads`] to the GPU, with smaller levels. The second colour is the
/// square of the first, so that a pixel knows how different the threads in it are. The others are
/// how foam gets higher along both sides, in brightness per texel: the threads stand up.
pub fn picture(gpu: &Gpu) -> wgpu::TextureView {
    let extent = |side| wgpu::Extent3d {
        width: side,
        height: side,
        depth_or_array_layers: 1,
    };
    let levels = SIZE.ilog2() + 1;
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("foam"),
        size: extent(SIZE),
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let threads = threads();
    let value = |x: u32, z: u32| {
        let at = (z % SIZE) * SIZE + x % SIZE;
        (f32::from(threads[at as usize]) + 0.5) / 256.0
    };
    let first = (0..SIZE * SIZE).map(|i| {
        let (x, z) = (i % SIZE + SIZE, i / SIZE + SIZE);
        let here = value(x, z);
        // Dark is where threads are, so they are high there.
        let along = value(x - 1, z) - value(x + 1, z);
        let across = value(x, z - 1) - value(x, z + 1);
        [here, here * here, along * 0.5, across * 0.5]
    });
    let mut texels: Vec<[f32; 4]> = first.collect();
    for level in 0..levels {
        let side = SIZE >> level;
        let halves = texels.iter().flatten().copied();
        let bytes: Vec<u8> = halves
            .flat_map(|part| half::f16::from_f32(part).to_le_bytes())
            .collect();
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                mip_level: level,
                ..texture.as_image_copy()
            },
            &bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(side * 8),
                rows_per_image: None,
            },
            extent(side),
        );
        let (side, half) = (side as usize, side as usize / 2);
        texels = (0..half * half)
            .map(|i| {
                let corner = (i / half) * 2 * side + (i % half) * 2;
                let four = [0, 1, side, side + 1].map(|j| texels[corner + j]);
                std::array::from_fn(|part| four.iter().map(|texel| texel[part]).sum::<f32>() / 4.0)
            })
            .collect();
    }
    texture.create_view(&Default::default())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ae_gem_water::{Moment, Sea, Waves};

    use super::*;

    #[test]
    fn a_bell_curve_has_these_limits() {
        for (part, wanted) in [
            (0.5, 0.0),
            (0.158_655, 1.0),
            (0.022_75, 2.0),
            (0.001_35, 3.0),
        ] {
            assert!((limit(part) - wanted).abs() < 0.001, "{part}");
        }
    }

    /// The part of the sea over the limits is what was measured on real seas.
    #[test]
    fn as_much_is_white_as_with_a_real_wind() {
        for speed in [10.0_f32, 15.0, 22.0] {
            let waves = Waves::of(&Sea {
                wind: [speed, 0.0],
                ..Sea::default()
            });
            let foam = Foam::new(waves.list(), waves.aside(), speed, 1.0);
            let mut over = [0; 2];
            let count = 60_000;
            for i in 0..count {
                let local = Vec3::new((i % 250) as f32 * 4.1, 0.0, (i / 250) as f32 * 4.3);
                let moment = Moment::after(Duration::from_secs(i / 10_000 * 50));
                let place = Position::new(Sector::ORIGIN, local);
                let mut sums = [0.0_f32; 2];
                for wave in waves.list() {
                    let turn = wave.turn(place, moment) as f32 / 4_294_967_296.0;
                    let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
                    let [push, late] = [push(wave, waves.aside()), turns_meanwhile(wave)];
                    sums[0] += push * cos;
                    sums[1] += push * (cos - late * sin) / (1.0 + late * late);
                }
                for i in 0..2 {
                    // Without the part that the picture of foam adds.
                    let limit = foam.limit[i] / (1.0 + RAGGED + SOFT[i]).sqrt();
                    over[i] += i32::from(sums[i] * foam.scale[i] > limit);
                }
            }
            for (over, wanted) in over.into_iter().zip([white(speed) * FRESH, white(speed)]) {
                let part = over as f32 / count as f32;
                assert!(
                    (0.5..1.7).contains(&(part / wanted)),
                    "{speed}: {part} {wanted}"
                );
            }
        }
    }

    #[test]
    fn every_brightness_of_the_threads_is_as_common() {
        let threads = threads();
        let mut counts = [0_u32; 256];
        for value in threads {
            counts[usize::from(value)] += 1;
        }
        assert_eq!(counts, [SIZE * SIZE / 256; 256]);
    }
}
