//! The bed of the sea around the camera, for shaders.

use std::collections::HashMap;

use ae_gem_water::{BED_LOWEST, BED_SIDE, BED_STEPS, Bed, BedPoint, Page};
use astra_engine_client::prelude::*;
use astra_engine_client::render::wgpu;
use astra_engine_client::world::SECTOR_SIZE;

/// Sectors along a side of what the GPU knows. As in `points.wgsl`.
const SIDE: i32 = 9;
const COUNT: usize = (SIDE * SIDE) as usize;
/// Tiles along a side of a sector for [`Bottom::is_shallow`], and how wide one is in metres.
const TILES: usize = 16;
const TILE: f32 = SECTOR_SIZE / TILES as f32;
/// What flows around the camera is at most this far away, in metres. See `wash.rs`. Farther than this
/// new tiles of ground come in when the camera moves, and there the water follows the formula.
const CLOSE: f32 = 220.0;

/// The highest and the lowest ground somewhere, as in a [`BedPoint`].
type Extent = [u16; 2];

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
    // Relative to the lowest corner of the camera sector, in 256 m tiles.
    contact_first: [i32; 2],
    contact_mask: u32,
}

/// Pages of the [`Bed`] in a texture.
pub struct Bottom {
    pub table: wgpu::Buffer,
    pub view: wgpu::TextureView,
    texture: wgpu::Texture,
    layers: Vec<Option<(Sector, Page)>>,
    /// The highest and the lowest ground in each layer: in all of it, and in each of its tiles.
    extent: Vec<(Extent, [Extent; TILES * TILES])>,
    /// What the GPU knows in this frame, and the camera in its sector.
    known: Table,
    eye: Vec3,
    contacts: [Option<(Sector, usize, Page)>; 9],
}

impl Bottom {
    pub fn new(gpu: &Gpu) -> Self {
        let side = BED_SIDE as u32;
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bed of the sea"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: COUNT as u32 + 9,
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
            extent: vec![([0; 2], [[0; 2]; TILES * TILES]); COUNT],
            known: bytemuck::Zeroable::zeroed(),
            eye: Vec3::ZERO,
            contacts: Default::default(),
        }
    }

    /// Sends the pages around a sector that the GPU does not have yet. Returns whether the ground
    /// close to the camera is another one.
    pub fn prepare(&mut self, gpu: &Gpu, bed: &Bed, position: Position, level: f32) -> bool {
        let mut is_other = false;
        let around = position.sector;
        let eye = [position.local.x, position.local.z];
        // Whether a square is close, counted in its own size from the lowest corner of the sector.
        let is_close = |place: [i32; 2], size: f32| {
            (0..2).all(|axis| {
                let low = place[axis] as f32 * size - SECTOR_SIZE / 2.0 - eye[axis];
                low < CLOSE && low + size > -CLOSE
            })
        };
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
            contact_first: [position.local.x, position.local.z]
                .map(|v| ((v + 512.0) / 256.0).floor() as i32 - 1),
            contact_mask: 0,
        };
        for (i, place) in (0_i32..).zip(&mut table.layers) {
            let [x, z] = [i % SIDE - half, i / SIDE - half];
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
                self.extent[free] = extent(page);
                is_other |= is_close([i % SIDE - half, i / SIDE - half], SECTOR_SIZE);
                self.layers[free] = Some((sector, page.clone()));
                Some(free)
            });
            *place = layer.map_or(0, |layer| layer as u32 + 1);
        }
        // Reuse the same layer as the camera moves between tiles within a sector.
        // Each texel holds all four corners so one unfiltered read suffices.
        for i in 0..9 {
            let [x, z] = [
                table.contact_first[0] + i % 3,
                table.contact_first[1] + i / 3,
            ];
            let sector = Sector::new(
                around.x.wrapping_add(x.div_euclid(4)),
                around.z.wrapping_add(z.div_euclid(4)),
            );
            let tile = (x.rem_euclid(4) + 4 * z.rem_euclid(4)) as usize;
            let slot = (x.rem_euclid(3) + 3 * z.rem_euclid(3)) as usize;
            let Some((page, h)) = bed.page(sector).and_then(|p| Some((p, p.contact(tile)?))) else {
                self.contacts[slot] = None;
                continue;
            };
            table.contact_mask |= 1 << i;
            if self.contacts[slot]
                .as_ref()
                .is_some_and(|(s, t, p)| *s == sector && *t == tile && p.is_same(page))
            {
                continue;
            }
            let mut quads = vec![[0; 4]; BED_SIDE * BED_SIDE];
            for z in 0..BED_SIDE - 1 {
                for x in 0..BED_SIDE - 1 {
                    let n = z * BED_SIDE + x;
                    quads[n] = [h[n], h[n + 1], h[n + BED_SIDE], h[n + BED_SIDE + 1]];
                }
            }
            self.send_points(gpu, &quads, COUNT + slot);
            is_other |= is_close([x, z], SECTOR_SIZE / 4.0);
            self.contacts[slot] = Some((sector, tile, page.clone()));
        }
        gpu.queue
            .write_buffer(&self.table, 0, bytemuck::bytes_of(&table));
        self.known = table;
        self.eye = position.local;
        is_other
    }

    /// Whether the water may be less deep than `deepest` metres anywhere in a square. `corner` is
    /// its lowest one, relative to the camera of the last [`prepare`](Self::prepare).
    pub fn is_shallow(&self, corner: [f32; 2], size: f32, deepest: f32) -> bool {
        let limit = self.number(-deepest);
        self.any(corner, size, |[highest, _]| f32::from(highest) > limit)
    }

    /// Whether all ground in a square is more than `height` metres over the water at rest.
    pub fn is_land(&self, corner: [f32; 2], size: f32, height: f32) -> bool {
        let limit = self.number(height);
        !self.any(corner, size, |[_, lowest]| f32::from(lowest) <= limit)
    }

    /// The number of a [`BedPoint`] for ground this far over the water at rest.
    fn number(&self, height: f32) -> f32 {
        (BED_LOWEST + self.known.raise + height) * BED_STEPS
    }

    /// Whether something is so for a tile that has a part of a square. If it is not for a whole
    /// sector, it is for none of its tiles.
    fn any(&self, corner: [f32; 2], size: f32, is_so: impl Fn(Extent) -> bool) -> bool {
        // Places between points know of those around them.
        let room = 1.5 * SECTOR_SIZE / (BED_SIDE - 1) as f32;
        let half = SIDE / 2;
        let [x, z] = [(corner[0], self.eye.x), (corner[1], self.eye.z)].map(|(low, eye)| {
            let low = low + eye + SECTOR_SIZE / 2.0 - room;
            [low, low + size + 2.0 * room].map(|at| (at / TILE).floor() as i32)
        });
        let side = TILES as i32;
        let (first, last) = (-half * side, (half + 1) * side - 1);
        let outside = is_so([self.known.outside[0] as u16; 2]);
        let is_known = x[0] >= first && z[0] >= first && x[1] <= last && z[1] <= last;
        if !is_known && outside {
            return true;
        }
        let [x, z] = [x, z].map(|[low, high]| [low.max(first), high.min(last)]);
        let sectors = |[low, high]: [i32; 2]| low.div_euclid(side)..=high.div_euclid(side);
        // The tiles of a range that are in a sector.
        let part = |[low, high]: [i32; 2], sector: i32| {
            (low - sector * side).max(0)..=(high - sector * side).min(side - 1)
        };
        let sector_has = |i: i32, j: i32| {
            let layer = self.known.layers[((j + half) * SIDE + i + half) as usize];
            let Some(layer) = (layer as usize).checked_sub(1) else {
                return outside;
            };
            let (all, tiles) = &self.extent[layer];
            let tile_is = |x: i32, z: i32| is_so(tiles[(z * side + x) as usize]);
            is_so(*all) && part(z, j).any(|z| part(x, i).any(|x| tile_is(x, z)))
        };
        sectors(z).any(|j| sectors(x).any(|i| sector_has(i, j)))
    }

    fn send(&self, gpu: &Gpu, page: &Page, layer: usize) {
        let all: Vec<BedPoint>;
        let points = if page.is_flat() {
            all = vec![page.points()[0]; BED_SIDE * BED_SIDE];
            &all[..]
        } else {
            page.points()
        };
        self.send_points(gpu, points, layer);
    }

    fn send_points(&self, gpu: &Gpu, points: &[BedPoint], layer: usize) {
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

/// The highest and the lowest ground of a page, in all of it and in each tile.
fn extent(page: &Page) -> (Extent, [Extent; TILES * TILES]) {
    let points = page.points();
    if page.is_flat() {
        let all = [points[0][0]; 2];
        return (all, [all; TILES * TILES]);
    }
    let both = |a: Extent, b: Extent| [a[0].max(b[0]), a[1].min(b[1])];
    let none = [u16::MIN, u16::MAX];
    let quads = (BED_SIDE - 1) / TILES;
    let tiles = std::array::from_fn(|tile| {
        let [x, z] = [tile % TILES * quads, tile / TILES * quads];
        let rows = (z..=z + quads).map(|z| &points[z * BED_SIDE + x..][..=quads]);
        rows.flatten().map(|point| [point[0]; 2]).fold(none, both)
    });
    (tiles.iter().copied().fold(none, both), tiles)
}
