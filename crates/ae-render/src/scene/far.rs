//! Finds out what is hidden, so that nothing is done for it.
//!
//! In each frame, things are drawn in two turns. First comes what was not hidden in the last
//! frame, as far as its depth tells. From what is there then, smaller versions of the depth are
//! made, each with the farthest depth of four texels. The second turn looks at all that the first
//! one has left out, and draws what is not hidden by it. So an old picture only decides when
//! something is drawn, and never whether: nothing is missing when the camera turns a corner.

use std::sync::{Mutex, PoisonError};

use ae_world::Sector;
use ae_world::glam::{Mat4, Vec3};
use bytemuck::{Pod, Zeroable};

use super::buffers::entry;
use crate::shadow::LEVELS;
use crate::{Gpu, View, wgsl};

/// What `behind.wgsl` needs to know.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(super) struct Behind {
    seen_by: Mat4,
    size: [f32; 2],
    levels: u32,
    pub turn: u32,
}

impl Behind {
    /// Nothing is hidden in this turn.
    pub fn none(turn: usize) -> Self {
        Self {
            turn: turn as u32,
            ..Self::default()
        }
    }
}

/// The turns of a frame.
pub(super) const TURNS: usize = 2;

/// All ways in which things are looked for: the turns, and then each level of the shadows. Those
/// come before the turns and use the same memory, so they have to be drawn at once.
pub(super) const SLOTS: usize = TURNS + LEVELS;

/// The turn whose lists a slot writes.
pub(super) fn turn_of(slot: usize) -> usize {
    if slot < TURNS { slot } else { 0 }
}

/// Smaller versions of the depth of one size of picture.
struct Made {
    size: [u32; 2],
    all: wgpu::TextureView,
    levels: Vec<wgpu::TextureView>,
    /// The sizes that each is made with.
    sizes: Vec<([u32; 2], wgpu::Buffer)>,
    /// How each but the first is made.
    groups: Vec<wgpu::BindGroup>,
}

/// From where the last picture was seen.
struct Last {
    sector: Sector,
    camera: Vec3,
    seen_by: Mat4,
}

pub(super) struct Far {
    first: wgpu::ComputePipeline,
    next: wgpu::ComputePipeline,
    /// In place of the others as long as they are not there.
    none: wgpu::TextureView,
    made: Option<Made>,
    last: Mutex<Option<Last>>,
}

impl Far {
    pub fn new(gpu: &Gpu) -> Self {
        let module = gpu.shader("far", &[wgsl!("far.wgsl")]);
        let pipeline = |name| {
            gpu.device
                .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(name),
                    layout: None,
                    module: &module,
                    entry_point: Some(name),
                    compilation_options: Default::default(),
                    cache: None,
                })
        };
        Self {
            first: pipeline("first"),
            next: pipeline("next"),
            none: texture(gpu, [1, 1], 1).create_view(&Default::default()),
            made: None,
            last: Mutex::new(None),
        }
    }

    /// The depth for the compute shaders.
    pub fn texture(&self) -> &wgpu::TextureView {
        self.made.as_ref().map_or(&self.none, |made| &made.all)
    }

    /// Makes room for pictures of this size. Returns whether there is another
    /// [`texture`](Self::texture) now.
    pub fn fit(&mut self, gpu: &Gpu, size: [u32; 2]) -> bool {
        if size.contains(&0) || self.made.as_ref().is_some_and(|made| made.size == size) {
            return false;
        }
        let half = |size: [u32; 2]| size.map(|side| side.div_ceil(2));
        let mut all = vec![(half(size), size)];
        while let Some((last, _)) = all.last().copied().filter(|(last, _)| *last != [1, 1]) {
            all.push((half(last), last));
        }
        // Halves are rounded up, and those of a texture are rounded down.
        let sides = half(size).map(u32::next_power_of_two);
        let texture = texture(gpu, sides, all.len() as u32);
        let view = |first, count| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: first,
                mip_level_count: count,
                ..Default::default()
            })
        };
        let levels: Vec<_> = (0..all.len() as u32).map(|i| view(i, Some(1))).collect();
        let sizes = all.iter().map(|(to, from)| {
            let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("far sizes"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let both = [*to, *from];
            gpu.queue
                .write_buffer(&buffer, 0, bytemuck::bytes_of(&both));
            (*to, buffer)
        });
        let sizes: Vec<_> = sizes.collect();
        let groups = levels.windows(2).zip(&sizes[1..]).map(|(two, (_, sizes))| {
            use wgpu::BindingResource::TextureView;
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("far"),
                layout: &self.next.get_bind_group_layout(0),
                entries: &[
                    entry(1, TextureView(&two[0])),
                    entry(2, TextureView(&two[1])),
                    entry(3, sizes.as_entire_binding()),
                ],
            })
        });
        self.made = Some(Made {
            size,
            all: view(0, None),
            groups: groups.collect(),
            levels,
            sizes,
        });
        *self.last.get_mut().unwrap_or_else(PoisonError::into_inner) = None;
        true
    }

    /// What the shaders compare with in the first or the second turn.
    pub fn behind(&self, view: &View, size: [u32; 2], turn: usize) -> Behind {
        let mut behind = Behind::none(turn);
        behind.size = size.map(|side| side as f32);
        let Some(made) = self.made.as_ref().filter(|made| made.size == size) else {
            return behind;
        };
        let last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(last) = last.as_ref() else {
            return behind;
        };
        // Places are relative to the camera of now.
        let now = view.position();
        let way = now.local - last.camera + now.sector.way_from(last.sector);
        behind.seen_by = last.seen_by * Mat4::from_translation(way);
        behind.levels = made.levels.len() as u32;
        behind
    }

    /// Records how the smaller versions of the depth are made. The second turn compares with them,
    /// and then the first one of the next frame.
    pub fn make(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        timing: Option<wgpu::ComputePassTimestampWrites<'_>>,
        depth: &wgpu::TextureView,
        (view, size): (&View, [u32; 2]),
    ) {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("far"),
            timestamp_writes: timing,
        });
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        *last = None;
        let Some(made) = self.made.as_ref().filter(|made| made.size == size) else {
            return;
        };
        let position = view.position();
        *last = Some(Last {
            sector: position.sector,
            camera: position.local,
            seen_by: view.uniform.view_projection,
        });
        use wgpu::BindingResource::TextureView;
        let first = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("far"),
            layout: &self.first.get_bind_group_layout(0),
            entries: &[
                entry(0, TextureView(depth)),
                entry(2, TextureView(&made.levels[0])),
                entry(3, made.sizes[0].1.as_entire_binding()),
            ],
        });
        pass.set_pipeline(&self.first);
        for (i, (size, _)) in made.sizes.iter().enumerate() {
            if i == 1 {
                pass.set_pipeline(&self.next);
            }
            let group = if i == 0 { &first } else { &made.groups[i - 1] };
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(size[0].div_ceil(8), size[1].div_ceil(8), 1);
        }
    }
}

fn texture(gpu: &Gpu, [width, height]: [u32; 2], levels: u32) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("far"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}
