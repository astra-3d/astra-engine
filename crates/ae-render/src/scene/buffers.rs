//! The GPU's copy of a [`Scene`].

use std::ops::Range;

use ae_ecs::prelude::*;
use ae_world::Sector;
use bytemuck::Pod;
use wgpu::util::DrawIndexedIndirectArgs;

use super::far::{Far, SLOTS, TURNS};
use super::regolith::{How, Regolith, RegolithStats, Shows};
use super::texture::{self, MAX_TEXTURES};
use super::{InstanceRecord, Part, SCENE_WGSL, Scene, Vertex};
use crate::shadow::{LEVELS, SIZE, SunShadow};
use crate::view::{View, ViewUniform};
use crate::{Gpu, SHADE_WGSL, SunShade, Surroundings, Wgsl, wgsl};

/// A buffer that is replaced by a larger one when needed.
pub(super) struct Growing {
    pub buffer: wgpu::Buffer,
    /// How many bytes [`extend`](Self::extend) has sent.
    there: u64,
}

/// How much is sent at a time. The driver keeps a copy of it until it has arrived.
const PIECE: usize = 16 << 20;

impl Growing {
    pub fn new(gpu: &Gpu, label: &'static str, usage: wgpu::BufferUsages) -> Self {
        Self {
            buffer: Self::create(gpu, label, usage, 256),
            there: 0,
        }
    }

    fn create(gpu: &Gpu, label: &str, usage: wgpu::BufferUsages, size: u64) -> wgpu::Buffer {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            mapped_at_creation: false,
        })
    }

    /// Makes room for `size` bytes. Returns whether the buffer is new, and so empty.
    pub fn reserve(&mut self, gpu: &Gpu, label: &str, size: u64) -> bool {
        if size <= self.buffer.size() {
            return false;
        }
        let size = size.next_power_of_two();
        self.buffer = Self::create(gpu, label, self.buffer.usage(), size);
        true
    }

    /// Replaces the content. Returns whether the buffer is new.
    pub fn fill<T: Pod>(&mut self, gpu: &Gpu, label: &str, data: &[T], sent: &mut u64) -> bool {
        let bytes: &[u8] = bytemuck::cast_slice(data);
        let new = self.reserve(gpu, label, bytes.len() as u64);
        gpu.queue.write_buffer(&self.buffer, 0, bytes);
        *sent += bytes.len() as u64;
        new
    }

    /// Sends what is new in a list that only gets longer. It may be larger than what there is
    /// memory for twice. The buffer has to have `COPY_SRC`. Returns whether it is new.
    pub fn extend<T: Pod>(&mut self, gpu: &Gpu, label: &str, data: &[T], sent: &mut u64) -> bool {
        let bytes: &[u8] = bytemuck::cast_slice(data);
        let size = bytes.len() as u64;
        let is_new = size > self.buffer.size();
        if is_new {
            // Some more for the next ones, but not as much as double.
            let most = gpu.device.limits().max_buffer_size.max(size);
            let room = (size + size / 4).next_multiple_of(1 << 16).min(most);
            let buffer = Self::create(gpu, label, self.buffer.usage(), room);
            if self.there > 0 {
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                let before = Some(self.there);
                encoder.copy_buffer_to_buffer(&self.buffer, 0, &buffer, 0, before);
                gpu.queue.submit([encoder.finish()]);
            }
            self.buffer = buffer;
        }
        let new = &bytes[self.there as usize..];
        for piece in new.chunks(PIECE) {
            gpu.queue.write_buffer(&self.buffer, self.there, piece);
            self.there += piece.len() as u64;
            if new.len() > PIECE {
                gpu.queue.submit([]);
                _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
            }
        }
        *sent += new.len() as u64;
        is_new
    }

    /// Sends a part of the content, or all of it to a new buffer. Returns whether it is new.
    pub fn fill_part<T: Pod>(
        &mut self,
        gpu: &Gpu,
        label: &str,
        data: &[T],
        part: Range<usize>,
        sent: &mut u64,
    ) -> bool {
        if self.reserve(gpu, label, size_of_val(data) as u64) {
            self.fill(gpu, label, data, sent);
            return true;
        }
        let first = (part.start * size_of::<T>()) as u64;
        let bytes: &[u8] = bytemuck::cast_slice(&data[part]);
        gpu.queue.write_buffer(&self.buffer, first, bytes);
        *sent += bytes.len() as u64;
        false
    }

    /// The same for several parts, which go there together: each on its own would cost as much as
    /// many kilobytes.
    pub fn fill_parts(
        &mut self,
        gpu: &Gpu,
        label: &str,
        data: &[u32],
        parts: &[Range<usize>],
        sent: &mut u64,
    ) -> bool {
        if let [part] = parts {
            return self.fill_part(gpu, label, data, part.clone(), sent);
        }
        if self.reserve(gpu, label, size_of_val(data) as u64) {
            self.fill(gpu, label, data, sent);
            return true;
        }
        let size = 4 * parts.iter().map(Range::len).sum::<usize>() as u64;
        let staging = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage: wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: true,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let mut at = 0;
        let mut view = staging
            .slice(..)
            .get_mapped_range_mut()
            .expect("it was made mapped");
        for part in parts {
            let bytes: &[u8] = bytemuck::cast_slice(&data[part.clone()]);
            let end = at + bytes.len() as u64;
            view.slice(at as usize..end as usize).copy_from_slice(bytes);
            let to = 4 * part.start as u64;
            encoder.copy_buffer_to_buffer(&staging, at, &self.buffer, to, end - at);
            at = end;
        }
        drop(view);
        staging.unmap();
        gpu.queue.submit([encoder.finish()]);
        *sent += size;
        false
    }
}

/// Words per entry in the list of changes: the slot and the record.
const CHANGE_WORDS: usize = 1 + size_of::<InstanceRecord>() / 4;

pub(super) fn entry(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}

/// The GPU's copy of a [`Scene`], and the lists that culling writes.
#[derive(Resource)]
pub struct SceneBuffers {
    /// The view for each slot of `far.rs`. Both turns have the same one.
    views: [wgpu::Buffer; SLOTS],
    vertices: Growing,
    skins: Growing,
    poses: Growing,
    shapes: Growing,
    faces: Growing,
    indices: Growing,
    materials: Growing,
    words: Growing,
    meshes: Growing,
    /// The material and the draw of each bucket.
    buckets: Growing,
    instances: Growing,
    /// The way from the camera's sector to each sector that has instances.
    sector_ways: Growing,
    sectors: Vec<Sector>,
    /// The draws with no instances, to start each culling from.
    empty_draws: Growing,
    draws: Growing,
    visible: Growing,
    /// What casts shadows. The levels use the same memory one after the other.
    cast_draws: Growing,
    cast_visible: Growing,
    changes: Growing,
    draw_count: u32,
    /// The buckets in the order of their draws: those of one kind of material together.
    order: Vec<u32>,
    /// The draws of each kind that has some.
    kinds: Vec<(usize, Range<u32>)>,
    /// Whether Regolith meshes have materials of each kind.
    regolith_kinds: Vec<bool>,
    /// Whether anything of each kind is there, apart from Regolith meshes.
    used_kinds: Vec<bool>,
    /// How far any kind moves corners.
    reach: f32,
    instance_count: u32,
    /// Kept to reuse its memory.
    change_words: Vec<u32>,
    sent: u64,
    /// All textures; the first is white and fills the empty places of the table.
    textures: Vec<wgpu::TextureView>,
    sampler: wgpu::Sampler,
    cull: wgpu::ComputePipeline,
    scatter: wgpu::ComputePipeline,
    cull_group: Option<wgpu::BindGroup>,
    /// For the levels of the shadows: to cull, to draw, and to draw what is loose.
    casts: Vec<[wgpu::BindGroup; 3]>,
    /// How often anything has changed that casts a shadow.
    change_count: u32,
    has_poses: bool,
    draw_layout: wgpu::BindGroupLayout,
    draw_group: Option<wgpu::BindGroup>,
    /// The same with the rungs of what is loose in place of the skins.
    loose_group: Option<wgpu::BindGroup>,
    /// Has the map of the shade, which stays the same texture.
    shade: SunShade,
    shadow: SunShadow,
    /// Bound while the shadows themselves are drawn.
    no_shadow: SunShadow,
    /// The sky, and which one is bound.
    around: Surroundings,
    around_version: u32,
    /// Apart from the rest, because a group cannot have both a table and a uniform buffer.
    texture_layout: wgpu::BindGroupLayout,
    material_layout: wgpu::BindGroupLayout,
    texture_group: Option<wgpu::BindGroup>,
    regolith: Regolith,
}

fn material_layout(gpu: &Gpu) -> wgpu::BindGroupLayout {
    let entries = [0, 1].map(|binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    });
    gpu.device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("materials"),
            entries: &entries,
        })
}

impl SceneBuffers {
    /// Empty buffers and the pipelines that fill them.
    pub fn new(gpu: &Gpu, shade: &SunShade, shadow: &SunShadow, around: &Surroundings) -> Self {
        use wgpu::BufferUsages as Usage;
        let storage = Usage::STORAGE | Usage::COPY_DST;
        let copies = Usage::COPY_DST | Usage::COPY_SRC;
        let compute = |label: &str, parts: &[Wgsl]| {
            let module = gpu.shader(label, parts);
            gpu.device
                .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(label),
                    layout: None,
                    module: &module,
                    entry_point: Some(label),
                    compilation_options: Default::default(),
                    cache: None,
                })
        };
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let read = wgpu::BufferBindingType::Storage { read_only: true };
        // A stage cannot have more than a few of them, and pixels need none of these.
        let of_corners = |binding| wgpu::BindGroupLayoutEntry {
            visibility: wgpu::ShaderStages::VERTEX,
            ..entry(binding, read)
        };
        let [shade_map, shade_sampler] = SunShade::layout(4, wgpu::ShaderStages::FRAGMENT);
        // A picture and its sampler, like the shade.
        let [sky, sky_sampler] = SunShade::layout(11, wgpu::ShaderStages::FRAGMENT);
        let [shadow_map, shadow_sampler, shadows] =
            SunShadow::layout(13, wgpu::ShaderStages::FRAGMENT);
        let view = || {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("view"),
                size: size_of::<ViewUniform>() as u64,
                usage: Usage::UNIFORM | Usage::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let first = view();
        Self {
            views: std::array::from_fn(|i| if i < TURNS { first.clone() } else { view() }),
            vertices: Growing::new(gpu, "vertices", Usage::VERTEX | copies),
            skins: Growing::new(gpu, "skins", storage),
            poses: Growing::new(gpu, "poses", storage | Usage::COPY_SRC),
            shapes: Growing::new(gpu, "shapes", storage),
            faces: Growing::new(gpu, "faces", storage),
            indices: Growing::new(gpu, "indices", Usage::INDEX | copies),
            materials: Growing::new(gpu, "materials", storage),
            meshes: Growing::new(gpu, "meshes", storage),
            buckets: Growing::new(gpu, "buckets", storage),
            words: Growing::new(gpu, "material words", storage),
            instances: Growing::new(gpu, "instances", storage),
            sector_ways: Growing::new(gpu, "sectors", storage),
            sectors: Vec::new(),
            empty_draws: Growing::new(gpu, "empty draws", Usage::COPY_SRC | Usage::COPY_DST),
            draws: Growing::new(gpu, "draws", storage | Usage::INDIRECT | Usage::COPY_SRC),
            visible: Growing::new(gpu, "visible", storage | Usage::VERTEX | Usage::COPY_SRC),
            cast_draws: Growing::new(gpu, "cast draws", storage | Usage::INDIRECT),
            cast_visible: Growing::new(gpu, "cast visible", storage | Usage::VERTEX),
            changes: Growing::new(gpu, "changes", storage),
            draw_count: 0,
            order: Vec::new(),
            kinds: Vec::new(),
            regolith_kinds: Vec::new(),
            used_kinds: Vec::new(),
            reach: 0.0,
            instance_count: 0,
            change_words: Vec::new(),
            sent: 0,
            textures: Vec::new(),
            sampler: texture::sampler(gpu),
            cull: compute("cull", &[SCENE_WGSL, SHADE_WGSL, wgsl!("cull.wgsl")]),
            scatter: compute("scatter", &[wgsl!("scatter.wgsl")]),
            cull_group: None,
            casts: Vec::new(),
            change_count: 0,
            has_poses: false,
            draw_layout: gpu
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("scene"),
                    entries: &[
                        entry(0, wgpu::BufferBindingType::Uniform),
                        entry(1, read),
                        entry(2, read),
                        entry(3, read),
                        shade_map,
                        shade_sampler,
                        of_corners(6),
                        of_corners(7),
                        of_corners(8),
                        of_corners(9),
                        entry(10, read),
                        sky,
                        sky_sampler,
                        shadow_map,
                        shadow_sampler,
                        shadows,
                    ],
                }),
            draw_group: None,
            loose_group: None,
            shade: shade.clone(),
            shadow: shadow.clone(),
            no_shadow: SunShadow::nothing(gpu),
            around: around.clone(),
            around_version: 0,
            texture_layout: gpu
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("textures"),
                    entries: &[
                        wgpu::BindGroupLayoutEntry {
                            binding: 0,
                            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                            count: None,
                        },
                        wgpu::BindGroupLayoutEntry {
                            binding: 1,
                            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                                view_dimension: wgpu::TextureViewDimension::D2,
                                multisampled: false,
                            },
                            count: std::num::NonZeroU32::new(MAX_TEXTURES),
                        },
                    ],
                }),
            texture_group: None,
            material_layout: material_layout(gpu),
            regolith: Regolith::new(gpu),
        }
    }

    /// Sends what has changed in the scene since the last call. Sends nothing if nothing
    /// has. It waits for the finest detail that is needed if it `waits`. `size` is that of the
    /// next picture.
    pub fn update(&mut self, gpu: &Gpu, scene: &mut Scene, (waits, size): (bool, [u32; 2])) {
        let mut new = false;
        let mut new_textures = false;
        let has_changed = scene.changes.geometry
            || scene.changes.meshes
            || scene.changes.order
            || scene.changes.counts
            || !scene.changes.instances.is_empty()
            || !scene.new_images.is_empty()
            || self.has_poses
            || self.regolith.is_changing();
        self.change_count = self.change_count.wrapping_add(has_changed.into());
        let sent = &mut self.sent;
        if scene.changes.geometry {
            self.vertices.extend(gpu, "vertices", &scene.vertices, sent);
            self.regolith.fill(gpu, &mut scene.regolith, sent);
            scene.regolith.place(&mut scene.meshes);
            if !scene.skins.is_empty() {
                new |= self.skins.fill(gpu, "skins", &scene.skins, sent);
            }
            if !scene.shapes.is_empty() {
                new |= self.shapes.fill(gpu, "shapes", &scene.shapes, sent);
            }
            self.indices.extend(gpu, "indices", &scene.indices, sent);
            new |= self.meshes.fill(gpu, "meshes", &scene.meshes, sent);
        } else if scene.changes.order || scene.changes.meshes {
            // Meshes in another dress have no new corners.
            scene.regolith.place(&mut scene.meshes);
            new |= self.meshes.fill(gpu, "meshes", &scene.meshes, sent);
        }
        if scene.changes.order {
            new |= self.sort(gpu, scene);
        }
        let sent = &mut self.sent;
        let Part(changed) = std::mem::take(&mut scene.changes.materials);
        if !changed.is_empty() {
            let all = &scene.records;
            new |= self
                .materials
                .fill_part(gpu, "materials", all, changed, sent);
        }
        let changed = scene.changes.words.take();
        if !changed.is_empty() {
            let all = &scene.words;
            new |= self
                .words
                .fill_parts(gpu, "material words", all, &changed, sent);
        }
        if !scene.new_images.is_empty() {
            for sizes in scene.new_images.drain(..) {
                let (view, bytes) = texture::upload(gpu, sizes);
                self.textures.push(view);
                *sent += bytes;
            }
            new_textures = true;
        }
        if scene.changes.counts || scene.changes.order {
            let mut room = 0;
            self.used_kinds.clear();
            self.used_kinds.resize(scene.kinds.len(), false);
            let mut draws = Vec::with_capacity(scene.buckets.len() * 5);
            for &bucket in &self.order {
                let bucket = &scene.buckets[bucket as usize];
                let args = DrawIndexedIndirectArgs {
                    index_count: bucket.indices.len() as u32,
                    instance_count: 0,
                    first_index: bucket.indices.start,
                    base_vertex: 0,
                    first_instance: room,
                };
                draws.extend_from_slice(args.as_bytes());
                let count = scene.counts[bucket.mesh as usize];
                self.used_kinds[scene.kind_of(bucket.material)] |= count > 0;
                room += count;
            }
            self.empty_draws.fill(gpu, "empty draws", &draws, sent);
            new |= self.draws.reserve(gpu, "draws", draws.len() as u64);
            new |= self.visible.reserve(gpu, "visible", u64::from(room) * 8);
            let size = draws.len() as u64;
            new |= self.cast_draws.reserve(gpu, "cast draws", size);
            let size = u64::from(room) * 8;
            new |= self.cast_visible.reserve(gpu, "cast visible", size);
            self.draw_count = scene.buckets.len() as u32;
            // Only of what is really there, as one kind alone needs no sorting.
            self.regolith_kinds.clear();
            self.regolith_kinds.resize(scene.kinds.len(), false);
            for (mesh, materials) in scene.regolith.used() {
                if scene.counts[mesh as usize] > 0 {
                    for material in materials {
                        self.regolith_kinds[scene.kind_of(*material)] = true;
                    }
                }
            }
        }
        if self.sectors != scene.sectors.list {
            self.sectors.clone_from(&scene.sectors.list);
            let size = size_of_val(self.sectors.as_slice()) as u64;
            new |= self.sector_ways.reserve(gpu, "sectors", size);
        }
        let reaches = scene.kinds.iter().map(|k| k.kind.reach);
        self.reach = reaches.fold(0.0, f32::max);
        new |= self.update_instances(gpu, scene);
        scene.changes.geometry = false;
        scene.changes.meshes = false;
        scene.changes.order = false;
        scene.changes.counts = false;
        let version = self.around.version();
        new |= version != self.around_version;
        self.around_version = version;
        if new || self.cull_group.is_none() {
            self.bind(gpu);
        }
        let of_scene = [
            &self.instances.buffer,
            &self.meshes.buffer,
            &self.sector_ways.buffer,
        ];
        let is_mixed = self.regolith_kinds.iter().filter(|used| **used).count() > 1;
        let kinds = (scene.kinds.len() as u32, is_mixed);
        let how = How {
            budget: scene.regolith.budget,
            waits,
            hides: scene.regolith.hides,
            size,
        };
        let pool = self.regolith.pool().clone();
        self.regolith
            .update(gpu, &self.views, of_scene, new, kinds, how);
        if pool != *self.regolith.pool() {
            self.bind(gpu);
        }
        if new_textures {
            self.bind_textures(gpu);
        }
    }

    /// Puts the draws of each kind of material together.
    fn sort(&mut self, gpu: &Gpu, scene: &Scene) -> bool {
        let kind = |bucket: &u32| scene.kind_of(scene.buckets[*bucket as usize].material);
        self.order.clear();
        self.order.extend(0..scene.buckets.len() as u32);
        // Those with holes last: what is hidden behind the others is not worked out then.
        let has_holes = |kind: usize| scene.kinds[kind].kind.holes;
        self.order.sort_by_key(|b| (has_holes(kind(b)), kind(b)));
        let mut buckets: Vec<_> = scene.buckets.iter().map(|b| [b.material, 0]).collect();
        self.kinds.clear();
        for (draw, bucket) in (0..).zip(&self.order) {
            buckets[*bucket as usize][1] = draw;
            match self.kinds.last_mut() {
                Some((last, draws)) if *last == kind(bucket) => draws.end = draw + 1,
                _ => self.kinds.push((kind(bucket), draw..draw + 1)),
            }
        }
        let materials = scene.regolith.materials().iter();
        let mut is_special = false;
        let packed = materials.map(|m| {
            let kind = scene.kind_of(*m);
            let own = &scene.kinds[kind].kind;
            let flags = u32::from(own.both_sides) << 22 | u32::from(own.reach > 0.0) << 23;
            is_special |= flags != 0;
            m | flags | (kind as u32) << 24
        });
        let packed: Vec<u32> = packed.collect();
        self.regolith.is_special = is_special;
        if !packed.is_empty() {
            self.regolith.fill_materials(gpu, &packed, &mut self.sent);
        }
        self.buckets.fill(gpu, "buckets", &buckets, &mut self.sent)
    }

    fn update_instances(&mut self, gpu: &Gpu, scene: &mut Scene) -> bool {
        let changed = &mut scene.changes.instances;
        if changed.is_empty() {
            return false;
        }
        for &slot in changed.iter() {
            scene.changes.is_listed[slot as usize] = false;
        }
        self.instance_count = scene.instances.len() as u32;
        let size = size_of_val(scene.instances.as_slice()) as u64;
        let new = self.instances.reserve(gpu, "instances", size);
        if new || changed.len() * 2 > scene.instances.len() {
            // Most of it changed, or the new buffer is empty: send all in one piece.
            let sent = &mut self.sent;
            self.instances
                .fill(gpu, "instances", &scene.instances, sent);
        } else {
            self.change_words.clear();
            for &slot in changed.iter() {
                self.change_words.push(slot);
                let record = &scene.instances[slot as usize];
                self.change_words
                    .extend_from_slice(bytemuck::cast_slice(std::slice::from_ref(record)));
            }
            self.changes
                .fill(gpu, "changes", &self.change_words, &mut self.sent);
            self.scatter(gpu, changed.len());
        }
        changed.clear();
        new
    }

    /// Distributes the changes at once and not with the frame, because the frame may be
    /// skipped when the window is hidden.
    fn scatter(&self, gpu: &Gpu, count: usize) {
        let size = (count * CHANGE_WORDS * 4) as u64;
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scatter"),
            layout: &self.scatter.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &self.changes.buffer,
                        offset: 0,
                        size: wgpu::BufferSize::new(size),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.instances.buffer.as_entire_binding(),
                },
            ],
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("scatter"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.scatter);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups((count as u32).div_ceil(64), 1, 1);
        drop(pass);
        gpu.queue.submit([encoder.finish()]);
    }

    fn bind(&mut self, gpu: &Gpu) {
        let cull = |view: &wgpu::Buffer, draws: &Growing, visible: &Growing| {
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("cull"),
                layout: &self.cull.get_bind_group_layout(0),
                entries: &[
                    entry(0, view.as_entire_binding()),
                    entry(1, self.instances.buffer.as_entire_binding()),
                    entry(2, self.meshes.buffer.as_entire_binding()),
                    entry(3, self.buckets.buffer.as_entire_binding()),
                    entry(4, draws.buffer.as_entire_binding()),
                    entry(5, visible.buffer.as_entire_binding()),
                    entry(6, self.sector_ways.buffer.as_entire_binding()),
                ],
            })
        };
        let group = |view: &wgpu::Buffer, shadow: &SunShadow, corners: &wgpu::Buffer| {
            let [shadow_map, shadow_sampler, shadows] = shadow.entries(13);
            let [shade_map, shade_sampler] = self.shade.entries(4);
            let [sky, _] = self.around.views();
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("scene"),
                layout: &self.draw_layout,
                entries: &[
                    entry(0, view.as_entire_binding()),
                    entry(1, self.instances.buffer.as_entire_binding()),
                    entry(2, self.materials.buffer.as_entire_binding()),
                    entry(3, self.sector_ways.buffer.as_entire_binding()),
                    shade_map,
                    shade_sampler,
                    entry(6, corners.as_entire_binding()),
                    entry(7, self.poses.buffer.as_entire_binding()),
                    entry(8, self.shapes.buffer.as_entire_binding()),
                    entry(9, self.faces.buffer.as_entire_binding()),
                    entry(10, self.words.buffer.as_entire_binding()),
                    entry(11, wgpu::BindingResource::TextureView(&sky)),
                    entry(12, wgpu::BindingResource::Sampler(&self.around.sampler)),
                    shadow_map,
                    shadow_sampler,
                    shadows,
                ],
            })
        };
        let (skins, pool) = (&self.skins.buffer, self.regolith.pool());
        let casts = self.views[TURNS..].iter().map(|view| {
            [
                cull(view, &self.cast_draws, &self.cast_visible),
                group(view, &self.no_shadow, skins),
                group(view, &self.no_shadow, pool),
            ]
        });
        let casts = casts.collect();
        let view = &self.views[0];
        let cull = cull(view, &self.draws, &self.visible);
        let [draw, loose] = [skins, pool].map(|corners| group(view, &self.shadow, corners));
        self.casts = casts;
        self.cull_group = Some(cull);
        self.draw_group = Some(draw);
        self.loose_group = Some(loose);
    }

    fn bind_textures(&mut self, gpu: &Gpu) {
        // Metal has no tables with empty places, so white fills them.
        let white = &self.textures[0];
        let table: Vec<_> = (0..MAX_TEXTURES as usize)
            .map(|i| self.textures.get(i).unwrap_or(white))
            .collect();
        self.texture_group = Some(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("textures"),
            layout: &self.texture_layout,
            entries: &[
                entry(0, wgpu::BindingResource::Sampler(&self.sampler)),
                entry(1, wgpu::BindingResource::TextureViewArray(&table)),
            ],
        }));
    }

    /// Sets the view that the next [`cull`](Self::cull) and [`draw`](Self::draw) use.
    pub fn set_view(&self, gpu: &Gpu, view: &View) {
        self.write_view(gpu, view, 0);
        let size = size_of_val(self.sectors.as_slice()) as u64;
        let Some(size) = wgpu::BufferSize::new(size) else {
            return;
        };
        let ways = &self.sector_ways.buffer;
        if let Some(mut ways) = gpu.queue.write_buffer_with(ways, 0, size) {
            for (i, sector) in self.sectors.iter().enumerate() {
                let way = sector.way_from(view.sector);
                ways.slice(i * 8..i * 8 + 8)
                    .copy_from_slice(bytemuck::bytes_of(&[way.x, way.z]));
            }
        }
    }

    fn write_view(&self, gpu: &Gpu, view: &View, slot: usize) {
        let mut uniform = view.uniform;
        uniform.instance_count = self.instance_count;
        uniform.reach = self.reach;
        gpu.queue
            .write_buffer(&self.views[slot], 0, bytemuck::bytes_of(&uniform));
    }

    /// Another number whenever a shadow may look different than before.
    pub(super) fn changes(&self, view: &View) -> u64 {
        let time = if self.reach > 0.0 {
            view.uniform.time.to_bits()
        } else {
            0
        };
        u64::from(self.change_count) << 32 | u64::from(time)
    }

    /// Records how the GPU finds what casts shadows in a level. `view` is seen from the sun, with
    /// the camera where it is, so that everything has the same shape as in the picture. A surface
    /// may be off by `least` metres. What it finds has to be drawn at once with
    /// [`draw_casts`](Self::draw_casts), as the next level uses the same memory.
    pub(super) fn find_casts(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        timing: Option<wgpu::ComputePassTimestampWrites<'_>>,
        (view, level, least): (&View, usize, f32),
    ) {
        debug_assert!(level < LEVELS);
        self.write_view(gpu, view, TURNS + level);
        let group = self.casts.get(level).map(|[cull, ..]| cull);
        self.cull_into(encoder, timing, group, &self.cast_draws);
        if self.has_regolith() {
            let how = (view, [SIZE; 2], Shows::Light);
            let what = (self.instance_count, TURNS + level);
            self.regolith.place(gpu, encoder, None, how, least, what);
        }
    }

    /// Records the draws of what [`find_casts`](Self::find_casts) has found.
    pub(super) fn draw_casts<'a>(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        level: usize,
        of: impl Fn(usize) -> Option<&'a [wgpu::RenderPipeline; 3]>,
    ) {
        let Some([_, group, loose]) = self.casts.get(level) else {
            return;
        };
        if !self.begin(pass, group, &self.cast_visible) {
            return;
        }
        self.draw_meshes(pass, &self.cast_draws, &of);
        self.regolith
            .draw_kinds(pass, (&self.regolith_kinds, 0), |kind| {
                of(kind).map(|all| &all[1])
            });
        pass.set_bind_group(0, loose, &[]);
        let all = self.regolith.loose();
        all.draw(pass, (&self.regolith_kinds, 0), |kind| {
            of(kind).map(|all| &all[2])
        });
    }

    /// Makes room for the rows of bones, of 16 bytes each. What was there may be gone after it.
    pub fn reserve_poses(&mut self, gpu: &Gpu, rows: u32) {
        self.has_poses = rows > 0;
        if self.poses.reserve(gpu, "poses", u64::from(rows) * 16) {
            // The passes of this frame need it already.
            self.bind(gpu);
        }
    }

    /// Sends how much of each shape is seen on each face, in every frame in which that changes.
    ///
    /// The first word is not used. A face has the two words of [`Scene::shape_head`], and then a
    /// decimal number for each of [`Rig::shapes`](super::Rig::shapes). The third word in front of
    /// the bones, see [`Posed`](super::Posed), has the place of the first of these numbers times
    /// 4, or less than 4 for one without a face.
    pub fn set_faces(&mut self, gpu: &Gpu, words: &[u32]) {
        if self.faces.fill(gpu, "faces", words, &mut self.sent) {
            // The passes of this frame need it already.
            self.bind(gpu);
        }
    }

    /// The bones of all entities with [`Posed`](super::Posed), as rows of matrices. A gem for
    /// animation fills it before [`OPAQUE_PASS`](super::OPAQUE_PASS).
    pub fn poses(&self) -> &wgpu::Buffer {
        &self.poses.buffer
    }

    /// The buffers with the `View`, the array of `Instance` and the ways to the sectors, as
    /// [`SCENE_WGSL`] describes them, for passes that look at instances. Others may be there in
    /// the next frame.
    pub fn seen(&self) -> [&wgpu::Buffer; 3] {
        [
            &self.views[0],
            &self.instances.buffer,
            &self.sector_ways.buffer,
        ]
    }

    /// Records the culling: the GPU finds the visible instances and prepares the draws.
    pub fn cull(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        timing: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) {
        self.cull_into(encoder, timing, self.cull_group.as_ref(), &self.draws);
    }

    fn cull_into(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        timing: Option<wgpu::ComputePassTimestampWrites<'_>>,
        group: Option<&wgpu::BindGroup>,
        draws: &Growing,
    ) {
        let Some(group) = group else {
            return;
        };
        if self.draw_count == 0 {
            return;
        }
        let size = u64::from(self.draw_count) * size_of::<DrawIndexedIndirectArgs>() as u64;
        encoder.copy_buffer_to_buffer(&self.empty_draws.buffer, 0, &draws.buffer, 0, Some(size));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("cull"),
            timestamp_writes: timing,
        });
        pass.set_pipeline(&self.cull);
        pass.set_bind_group(0, group, &[]);
        pass.dispatch_workgroups(self.instance_count.div_ceil(64), 1, 1);
    }

    /// Records how the GPU finds what to draw of Regolith meshes. After
    /// [`set_view`](Self::set_view).
    pub(super) fn place_regolith(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        timing: Option<wgpu::ComputePassTimestampWrites<'_>>,
        how: (&View, [u32; 2], Shows),
        turn: usize,
    ) {
        let what = (self.instance_count, turn);
        self.regolith.place(gpu, encoder, timing, how, 0.0, what);
    }

    /// The depth that tells what is hidden.
    pub(super) fn far(&self) -> &Far {
        self.regolith.far()
    }

    /// Whether any mesh is a Regolith one.
    pub(super) fn has_regolith(&self) -> bool {
        self.regolith.is_used()
    }

    /// Whether something is there of a kind for which this is true.
    pub(super) fn uses(&self, is: impl Fn(usize) -> bool) -> bool {
        let both = self.used_kinds.iter().zip(&self.regolith_kinds);
        let mut used = both.enumerate().filter(|(_, (a, b))| **a || **b);
        used.any(|(kind, _)| is(kind))
    }

    /// Records the draws that culling prepared, each kind of material with the pipelines for
    /// meshes, for Regolith ones and for what is loose of them that it gets. Kinds that get none are left
    /// out. Meshes are drawn with the first of the `turns`.
    pub(super) fn draw_kinds<'a>(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        turns: Range<usize>,
        of: impl Fn(usize) -> Option<&'a [wgpu::RenderPipeline; 3]>,
    ) {
        let Some(group) = &self.draw_group else {
            return;
        };
        if self.begin(pass, group, &self.visible) && turns.start == 0 {
            self.draw_meshes(pass, &self.draws, &of);
        }
        let regolith = &self.regolith;
        for turn in turns.clone() {
            regolith.draw_kinds(pass, (&self.regolith_kinds, turn), |kind| {
                of(kind).map(|all| &all[1])
            });
        }
        if let Some(group) = &self.loose_group {
            pass.set_bind_group(0, group, &[]);
            let loose = regolith.loose();
            for turn in turns {
                loose.draw(pass, (&self.regolith_kinds, turn), |kind| {
                    of(kind).map(|all| &all[2])
                });
            }
        }
    }

    /// The draws of all meshes that are not Regolith ones, kind by kind.
    fn draw_meshes<'a>(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        all: &Growing,
        of: impl Fn(usize) -> Option<&'a [wgpu::RenderPipeline; 3]>,
    ) {
        for (kind, draws) in &self.kinds {
            let Some([meshes, ..]) = of(*kind) else {
                continue;
            };
            pass.set_pipeline(meshes);
            let first = u64::from(draws.start) * size_of::<DrawIndexedIndirectArgs>() as u64;
            pass.multi_draw_indexed_indirect(&all.buffer, first, draws.len() as u32);
        }
    }

    /// The same with the same pipelines for everything.
    pub(super) fn draw_shown(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        turn: usize,
        [meshes, regolith, loose]: &[wgpu::RenderPipeline; 3],
    ) {
        if turn == 0 {
            pass.set_pipeline(meshes);
            self.draw(pass);
        } else if let Some(group) = &self.draw_group {
            self.begin(pass, group, &self.visible);
        }
        pass.set_pipeline(regolith);
        self.regolith.draw(pass, turn);
        if let Some(group) = &self.loose_group {
            pass.set_bind_group(0, group, &[]);
            let all = self.regolith.loose();
            all.draw(pass, (&self.regolith_kinds, turn), |_| Some(loose));
        }
    }

    /// What was drawn of Regolith meshes some frames ago.
    pub fn regolith_stats(&self) -> RegolithStats {
        self.regolith.stats()
    }

    /// Records the draws that culling prepared. The pass has a pipeline made with
    /// [`draw_layouts`](Self::draw_layouts) and [`VERTEX_BUFFERS`](Self::VERTEX_BUFFERS).
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(group) = &self.draw_group else {
            return;
        };
        if self.begin(pass, group, &self.visible) && self.draw_count > 0 {
            pass.multi_draw_indexed_indirect(&self.draws.buffer, 0, self.draw_count);
        }
    }

    /// Binds everything. Returns whether something can be drawn.
    fn begin(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        group: &wgpu::BindGroup,
        visible: &Growing,
    ) -> bool {
        let Some(textures) = &self.texture_group else {
            return false;
        };
        pass.set_bind_group(0, group, &[]);
        pass.set_bind_group(1, textures, &[]);
        pass.set_vertex_buffer(0, self.vertices.buffer.slice(..));
        pass.set_vertex_buffer(1, visible.buffer.slice(..));
        pass.set_index_buffer(self.indices.buffer.slice(..), wgpu::IndexFormat::Uint32);
        true
    }

    /// The vertices, and for each instance its slot and material.
    pub const VERTEX_BUFFERS: [wgpu::VertexBufferLayout<'static>; 2] = [
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
        },
        wgpu::VertexBufferLayout {
            array_stride: 8,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![3 => Uint32x2],
        },
    ];

    /// The groups of pipelines that draw the scene. 0 has the view, the instances, the
    /// materials and the sectors, 1 has the sampler and the textures.
    pub fn draw_layouts(&self) -> [&wgpu::BindGroupLayout; 2] {
        [&self.draw_layout, &self.texture_layout]
    }

    /// For a pass that draws with materials of the scene, and not things: a group with the
    /// `materials` at 0 and their `material_words` at 1. Its shader gets the textures from the
    /// second of [`draw_layouts`](Self::draw_layouts).
    pub fn material_layout(&self) -> &wgpu::BindGroupLayout {
        &self.material_layout
    }

    /// The groups for [`material_layout`](Self::material_layout) and for the textures. They are
    /// only right for this frame. None before anything was sent.
    pub fn material_groups(&self, gpu: &Gpu) -> Option<[wgpu::BindGroup; 2]> {
        let textures = self.texture_group.clone()?;
        let materials = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("materials"),
            layout: &self.material_layout,
            entries: &[
                entry(0, self.materials.buffer.as_entire_binding()),
                entry(1, self.words.buffer.as_entire_binding()),
            ],
        });
        Some([materials, textures])
    }

    /// Bytes of scene data sent to the GPU so far. The view and the 8 bytes for each sector
    /// that go with it every frame are not included.
    pub fn bytes_sent(&self) -> u64 {
        self.sent
    }

    /// Waits for the GPU and returns how many instances each draw had. For tests and
    /// tools.
    pub fn read_instance_counts(&self, gpu: &Gpu) -> Vec<u32> {
        let size = u64::from(self.draw_count) * size_of::<DrawIndexedIndirectArgs>() as u64;
        if size == 0 {
            return Vec::new();
        }
        let copy = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("counts"),
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&self.draws.buffer, 0, &copy, 0, Some(size));
        gpu.queue.submit([encoder.finish()]);
        let words = gpu.read(&copy);
        let (words, _) = words.as_chunks::<4>();
        let counts = words.iter().skip(1).step_by(5);
        counts.map(|w| u32::from_le_bytes(*w)).collect()
    }
}
