//! Keeps the pages around the camera on the GPU.

use std::collections::{HashMap, HashSet};

use ae_gem_terrain::{LEVELS, Land, Page, PageId, Relief};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{View, wgpu};

use crate::load::Loader;
use crate::select::{Eye, Loaded, wanted};

/// Pages on the GPU, at 100 KB each.
const SLOTS: u32 = 1024;

/// Pages sent to the GPU in one frame, so that a frame never takes much longer than others.
const PER_FRAME: usize = 8;

/// The state of the land around the camera.
#[derive(Resource)]
pub struct Terrain {
    land: Land,
    loader: Loader,
    pub(crate) pool: Pool,
    /// Level ground, for where there is no land.
    empty: Loaded,
    pages: HashMap<PageId, Entry>,
    free: Vec<u32>,
    failed: HashSet<PageId>,
    wanted: Vec<PageId>,
    frame: u64,
    missing: usize,
    received: u64,
}

struct Entry {
    page: Loaded,
    /// The last frame in which it was needed.
    used: u64,
}

impl Terrain {
    pub(crate) fn new(gpu: &Gpu, land: &Land) -> Self {
        let slots = SLOTS.min(gpu.device.limits().max_texture_array_layers);
        let pool = Pool::new(gpu, slots);
        let scale = land.scale();
        pool.write(gpu, 0, &Page::flat(scale.number(scale.empty)));
        Self {
            empty: Loaded {
                slot: 0,
                range: [scale.empty; 2],
            },
            land: land.clone(),
            loader: Loader::new(land),
            pool,
            pages: HashMap::new(),
            free: (1..slots).rev().collect(),
            failed: HashSet::new(),
            wanted: Vec::new(),
            frame: 0,
            missing: usize::MAX,
            received: 0,
        }
    }

    /// Whether everything that the camera needs is loaded. A game can wait for this behind a
    /// loading screen, after a jump to another place.
    pub fn is_settled(&self) -> bool {
        self.missing == 0
    }

    /// How many pages are loaded now.
    pub fn loaded_pages(&self) -> usize {
        self.pages.len()
    }

    /// How many pages have been loaded since the start.
    pub fn received_pages(&self) -> u64 {
        self.received
    }

    pub(crate) fn page(&self, id: PageId) -> Option<Loaded> {
        if id.level + 1 == LEVELS && !self.land.contains(id) {
            return Some(self.empty);
        }
        self.pages.get(&id).map(|entry| entry.page)
    }

    /// A place for a page: a free one, or that of the page not needed for the longest time.
    fn slot(&mut self, relief: &mut Relief) -> Option<u32> {
        if let Some(slot) = self.free.pop() {
            return Some(slot);
        }
        let old = self.pages.iter().filter(|(_, e)| e.used < self.frame);
        let (&id, _) = old.min_by_key(|(id, e)| (e.used, id.level))?;
        relief.remove(id);
        self.pages.remove(&id).map(|entry| entry.page.slot)
    }
}

/// From where the land is seen in this view.
pub fn eye(view: &View, relief: &Relief, empty: f32) -> Eye {
    let position = view.position();
    let ground = relief.height(position).unwrap_or(empty);
    Eye {
        position,
        above: (position.local.y - ground).max(0.0),
    }
}

pub fn stream(world: &mut World) {
    // The size of the picture has no part in what is loaded.
    let Some(view) = View::of_frame(world, [1, 1]) else {
        return;
    };
    let gpu = world.resource::<Gpu>().clone();
    world.resource_scope(|world, mut terrain: Mut<Terrain>| {
        let mut relief = world.resource_mut::<Relief>();
        update(&mut terrain, &mut relief, &gpu, &view);
    });
}

fn update(terrain: &mut Terrain, relief: &mut Relief, gpu: &Gpu, view: &View) {
    let scale = terrain.land.scale();
    terrain.frame += 1;
    let mut list = std::mem::take(&mut terrain.wanted);
    wanted(eye(view, relief, scale.empty), &terrain.land, &mut list);
    // Should there be more than fit, the least important ones are left out.
    let extra = list.len().saturating_sub(terrain.pool.slots as usize - 1);
    list.drain(..extra);
    for id in &list {
        if let Some(entry) = terrain.pages.get_mut(id) {
            entry.used = terrain.frame;
        }
    }

    for _ in 0..PER_FRAME {
        let Some((id, page)) = terrain.loader.receive() else {
            break;
        };
        let page = match page {
            Ok(page) => page,
            Err(error) => {
                // The coarser page stays in its place.
                log::error!(?id, %error, "cannot read land");
                terrain.failed.insert(id);
                continue;
            }
        };
        let Some(slot) = terrain.slot(relief) else {
            continue;
        };
        terrain.pool.write(gpu, slot, &page);
        relief.insert(id, &page);
        terrain.received += 1;
        let range = page.range.map(|number| scale.metres(number));
        let entry = Entry {
            page: Loaded { slot, range },
            used: terrain.frame,
        };
        terrain.pages.insert(id, entry);
    }

    let missing = |id: &PageId| !terrain.pages.contains_key(id) && !terrain.failed.contains(id);
    terrain.missing = terrain.loader.order(list.iter().copied().filter(missing));
    terrain.wanted = list;
}

/// The textures that hold the pages. Each has a layer for every slot.
pub struct Pool {
    slots: u32,
    heights: wgpu::Texture,
    normals: wgpu::Texture,
    weights: [wgpu::Texture; 2],
}

impl Pool {
    fn new(gpu: &Gpu, slots: u32) -> Self {
        let texture = |label, quads: usize, format| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: quads as u32 + 1,
                    height: quads as u32 + 1,
                    depth_or_array_layers: slots,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        use ae_gem_terrain::{PAGE_QUADS, WEIGHT_QUADS};
        use wgpu::TextureFormat::{R16Uint, Rg8Snorm, Rgba8Unorm};
        Self {
            slots,
            heights: texture("terrain heights", PAGE_QUADS, R16Uint),
            normals: texture("terrain normals", PAGE_QUADS, Rg8Snorm),
            weights: ["terrain weights 1", "terrain weights 2"]
                .map(|label| texture(label, WEIGHT_QUADS, Rgba8Unorm)),
        }
    }

    /// Heights, normals and both weights.
    pub fn views(&self) -> [wgpu::TextureView; 4] {
        let [first, second] = &self.weights;
        [&self.heights, &self.normals, first, second].map(|texture| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
        })
    }

    fn write(&self, gpu: &Gpu, slot: u32, page: &Page) {
        let write = |texture: &wgpu::Texture, bytes: &[u8]| {
            let size = wgpu::Extent3d {
                depth_or_array_layers: 1,
                ..texture.size()
            };
            let mut place = texture.as_image_copy();
            place.origin.z = slot;
            let layout = wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes.len() as u32 / size.height),
                rows_per_image: None,
            };
            gpu.queue.write_texture(place, bytes, layout, size);
        };
        write(&self.heights, bytemuck::cast_slice(&page.heights));
        write(&self.normals, bytemuck::cast_slice(&page.normals));
        for (texture, weights) in self.weights.iter().zip(&page.weights) {
            write(texture, bytemuck::cast_slice(weights));
        }
    }
}
