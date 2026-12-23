//! The bed of the sea around the camera, for shaders.

use std::collections::HashMap;

use ae_gem_water::{BED_SIDE, Bed, BedPoint, Page};
use astra_engine_client::prelude::*;
use astra_engine_client::render::wgpu;

/// Sectors along a side of what the GPU knows. As in `points.wgsl`.
const SIDE: i32 = 9;
const COUNT: usize = (SIDE * SIDE) as usize;

/// As `Bottom` in `points.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Table {
    /// The first sector, relative to that of the camera.
    first: [i32; 2],
    /// How much higher the water is than the level that the bed was made for.
    raise: f32,
    padding: f32,
    outside: [u32; 4],
    /// For each sector its layer and one more, or 0 for `outside`.
    layers: [u32; COUNT],
    more: [u32; 3],
}

/// Pages of the [`Bed`] in a texture.
pub struct Bottom {
    pub table: wgpu::Buffer,
    pub view: wgpu::TextureView,
    texture: wgpu::Texture,
    layers: Vec<Option<(Sector, Page)>>,
}

impl Bottom {
    pub fn new(gpu: &Gpu) -> Self {
        let side = BED_SIDE as u32;
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bed of the sea"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: COUNT as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Self {
            table: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("bed of the sea"),
                size: size_of::<Table>() as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            view: texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            }),
            texture,
            layers: vec![None; COUNT],
        }
    }

    /// Sends the pages around a sector that the GPU does not have yet.
    pub fn prepare(&mut self, gpu: &Gpu, bed: &Bed, around: Sector, level: f32) {
        let half = SIDE / 2;
        let is_near = |sector: Sector| {
            let far = |a: i32, b: i32| (i64::from(a) - i64::from(b)).abs() <= i64::from(half);
            far(sector.x, around.x) && far(sector.z, around.z)
        };
        // Pages that are gone or have changed make room.
        for layer in &mut self.layers {
            if layer.as_ref().is_some_and(|(sector, page)| {
                !is_near(*sector) || !bed.page(*sector).is_some_and(|now| now.is_same(page))
            }) {
                *layer = None;
            }
        }
        let known: HashMap<Sector, usize> = (0..)
            .zip(&self.layers)
            .filter_map(|(i, layer)| Some((layer.as_ref()?.0, i)))
            .collect();
        let mut table = Table {
            first: [-half; 2],
            raise: level - bed.level(),
            padding: 0.0,
            outside: bed.outside().map(u32::from),
            layers: [0; COUNT],
            more: [0; 3],
        };
        for i in 0..COUNT {
            let [x, z] = [i as i32 % SIDE - half, i as i32 / SIDE - half];
            let (Some(x), Some(z)) = (around.x.checked_add(x), around.z.checked_add(z)) else {
                continue;
            };
            let sector = Sector::new(x, z);
            let Some(page) = bed.page(sector) else {
                continue;
            };
            let layer = known.get(&sector).copied().or_else(|| {
                let free = self.layers.iter().position(Option::is_none)?;
                self.send(gpu, page, free);
                self.layers[free] = Some((sector, page.clone()));
                Some(free)
            });
            table.layers[i] = layer.map_or(0, |layer| layer as u32 + 1);
        }
        gpu.queue
            .write_buffer(&self.table, 0, bytemuck::bytes_of(&table));
    }

    fn send(&self, gpu: &Gpu, page: &Page, layer: usize) {
        let all: Vec<BedPoint>;
        let points = if page.is_flat() {
            all = vec![page.points()[0]; BED_SIDE * BED_SIDE];
            &all[..]
        } else {
            page.points()
        };
        let side = BED_SIDE as u32;
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: layer as u32,
                },
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(points),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(side * 8),
                rows_per_image: Some(side),
            },
            wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
        );
    }
}
