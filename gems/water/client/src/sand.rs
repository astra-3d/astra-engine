//! A picture of smooth chances, for the sand on the bed of the sea.

use astra_engine_client::prelude::*;
use astra_engine_client::render::wgpu;
use half::f16;

/// Numbers along a side of the picture, which repeats, and texels for each of them.
const MANY: usize = 64;
const TEXELS: usize = 4;
const SIDE: usize = MANY * TEXELS;

/// Always the same number from -1 to 1 for a corner.
fn chance(x: usize, z: usize) -> f32 {
    let mut n = ((z % MANY) * MANY + x % MANY) as u32;
    n = n.wrapping_add(0x9E37_79B9).wrapping_mul(0x85EB_CA6B);
    n = (n ^ (n >> 15)).wrapping_mul(0xC2B2_AE35);
    n = (n ^ (n >> 13)).wrapping_mul(0x27D4_EB2F);
    ((n ^ (n >> 16)) >> 8) as f32 / 8_388_608.0 - 1.0
}

/// The number at a place that is counted in corners, and how it changes along x and z.
fn smooth(x: f32, z: f32) -> [f32; 3] {
    let (left, top) = (x.floor(), z.floor());
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let grow = |t: f32| 30.0 * t * t * (t * (t - 2.0) + 1.0);
    let (u, v) = (ease(x - left), ease(z - top));
    let (du, dv) = (grow(x - left), grow(z - top));
    let (left, top) = (left as usize, top as usize);
    let [a, b] = [chance(left, top), chance(left + 1, top)];
    let [c, d] = [chance(left, top + 1), chance(left + 1, top + 1)];
    let bend = a - b - c + d;
    [
        a + (b - a) * u + (c - a) * v + bend * u * v,
        du * (b - a + bend * v),
        dv * (c - a + bend * u),
    ]
}

/// Fills the picture that `smooth_chance` in `sand.wgsl` reads.
pub fn picture(gpu: &Gpu) -> wgpu::TextureView {
    let place = |texel: usize| (texel as f32 + 0.5) / TEXELS as f32;
    let texels: Vec<[u16; 4]> = (0..SIDE * SIDE)
        .map(|i| {
            let [value, x, z] = smooth(place(i % SIDE), place(i / SIDE));
            [value, x, z, 0.0].map(|part| f16::from_f32(part).to_bits())
        })
        .collect();
    let size = wgpu::Extent3d {
        width: SIDE as u32,
        height: SIDE as u32,
        depth_or_array_layers: 1,
    };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("chances for sand"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    gpu.queue.write_texture(
        texture.as_image_copy(),
        bytemuck::cast_slice(&texels),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(SIDE as u32 * 8),
            rows_per_image: None,
        },
        size,
    );
    texture.create_view(&Default::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_fit_the_numbers_and_the_picture_repeats() {
        const STEP: f32 = 0.01;
        for i in 0..200 {
            let (x, z) = (i as f32 * 0.317, i as f32 * 0.113 + 0.02);
            let [value, along_x, along_z] = smooth(x, z);
            assert!(value.abs() <= 1.0);
            let x_change = (smooth(x + STEP, z)[0] - value) / STEP;
            let z_change = (smooth(x, z + STEP)[0] - value) / STEP;
            assert!((x_change - along_x).abs() < 0.15, "{x_change} {along_x}");
            assert!((z_change - along_z).abs() < 0.15, "{z_change} {along_z}");
        }
        let end = smooth(MANY as f32, 3.5)[0];
        assert!((end - smooth(0.0, 3.5)[0]).abs() < 1e-5);
    }
}
