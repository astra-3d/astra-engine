//! Lamps: lights with a place, of which there can be thousands.
//!
//! Entities with a [`PointLight`] or a [`SpotLight`] light all surfaces around them. Every
//! frame the CPU chooses those that matter for the picture, at most [`LocalLights::MOST`], and
//! notes in which parts of the picture and at which distances they are. A pixel looks up its
//! part of the picture and its distance, and calculates only the lamps that are in both.
//!
//! This only leaves lamps out that do not reach a place, so the picture never shows where a
//! part ends. Nothing depends on earlier frames.
//!
//! # In a pass of your own
//!
//! The lamps are bind group [`LocalLights::GROUP`], always the same one. Make two pipelines
//! from the same shader: one with [`LIGHTS_WGSL`] and that group in its layout, and one with
//! [`NO_LIGHTS_WGSL`] and without the group, in which there never are any lamps. While
//! [`LocalLights::count`] is 0, draw with the second one, and lamps cost nothing.
//!
//! ```wgsl
//! // A surface. Places are relative to the camera, and `eye` is the direction to it.
//! light += reflect_lights(in.place, normal, eye, color, roughness, metallic);
//!
//! // Or one lamp at a time, for shading of your own.
//! var walk = lights_at(in.place);
//! for (var i = next_light(&walk); i != NO_LIGHT; i = next_light(&walk)) {
//!     let lamp = light_here(i, in.place);
//!     light += lamp.color * how_much_goes_to_the_eye(lamp.toward, lamp.size);
//! }
//! ```
//!
//! Lamps shine through walls for now. Once they have shadows, `reflect_lights` and
//! `light_here` will take them into account, and what they need will be in the same group. So
//! nothing changes for those who use them.

mod assign;
mod store;

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use ae_ecs::prelude::*;
use ae_look::{PointLight, SpotLight};

use crate::{Gpu, View};
use assign::Assignment;
pub(crate) use store::{Lamps, forget_point, forget_spot, sync};

/// Finding the lamps at a place, and how a surface looks in their light: `reflect_lights`,
/// `lights_at`, `next_light` and `light_here`. It needs [`LIGHT_WGSL`](crate::LIGHT_WGSL), and
/// the group [`LocalLights::GROUP`] in the layout of the pipeline.
pub const LIGHTS_WGSL: crate::Wgsl = crate::wgsl!("lights.wgsl");

/// The same functions as in [`LIGHTS_WGSL`] for a world without lamps. It has no bindings.
pub const NO_LIGHTS_WGSL: crate::Wgsl = crate::wgsl!("no_lights.wgsl");

/// The lamps of a frame on the GPU, for passes that shade something.
///
/// The pass [`CULL_PASS`](crate::CULL_PASS) fills it, so a pass that uses it runs after that
/// one, as everything does that runs after [`OPAQUE_PASS`](crate::OPAQUE_PASS).
#[derive(Resource)]
pub struct LocalLights {
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    lamps: wgpu::Buffer,
    masks: wgpu::Buffer,
    count: AtomicU32,
    sent: AtomicU64,
    assignment: Mutex<Assignment>,
}

impl LocalLights {
    /// A picture is never made with more lamps than this. If there are more in view, those that
    /// matter least for the picture are left out. The next ones are darker, so none comes or
    /// goes at once.
    pub const MOST: usize = 512;

    /// The number of the bind group, in all shaders with [`LIGHTS_WGSL`].
    pub const GROUP: u32 = 3;

    pub(crate) fn new(gpu: &Gpu) -> Self {
        use wgpu::BufferUsages as Usage;
        let buffer = |size: usize, usage| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("local lights"),
                size: size as u64,
                usage: usage | Usage::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let uniform = buffer(size_of::<assign::Uniform>(), Usage::UNIFORM);
        let lamps = buffer(Self::MOST * size_of::<assign::Record>(), Usage::STORAGE);
        let masks = buffer(assign::MOST_WORDS * 4, Usage::STORAGE);
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let read = wgpu::BufferBindingType::Storage { read_only: true };
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("local lights"),
                entries: &[
                    entry(0, wgpu::BufferBindingType::Uniform),
                    entry(1, read),
                    entry(2, read),
                ],
            });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("local lights"),
            layout: &layout,
            entries: &[(0, &uniform), (1, &lamps), (2, &masks)].map(|(binding, buffer)| {
                wgpu::BindGroupEntry {
                    binding,
                    resource: buffer.as_entire_binding(),
                }
            }),
        });
        Self {
            layout,
            group,
            uniform,
            lamps,
            masks,
            count: AtomicU32::new(0),
            sent: AtomicU64::new(0),
            assignment: Mutex::default(),
        }
    }

    /// How many lamps light this picture. While it is 0, use the pipeline without lamps.
    pub fn count(&self) -> u32 {
        self.count.load(Ordering::Relaxed)
    }

    /// The layout of the [`group`](Self::group), for fragment and compute shaders.
    pub fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    /// The bind group for the place [`GROUP`](Self::GROUP). It stays the same one.
    pub fn group(&self) -> &wgpu::BindGroup {
        &self.group
    }

    /// Bytes sent to the GPU so far.
    pub fn bytes_sent(&self) -> u64 {
        self.sent.load(Ordering::Relaxed)
    }

    /// Chooses and assigns the lamps for a view, and sends them.
    pub(crate) fn prepare(&self, gpu: &Gpu, lamps: &Lamps, view: &View, size: [u32; 2]) {
        let mut assignment = self.assignment.lock().expect("no panic while held");
        if !assignment.update(lamps, view, size) {
            return;
        }
        let count = assignment.records.len();
        self.count.store(count as u32, Ordering::Relaxed);
        if count == 0 {
            return;
        }
        let write = |buffer, bytes: &[u8]| {
            gpu.queue.write_buffer(buffer, 0, bytes);
            self.sent.fetch_add(bytes.len() as u64, Ordering::Relaxed);
        };
        write(&self.uniform, bytemuck::bytes_of(&assignment.uniform));
        write(&self.lamps, bytemuck::cast_slice(&assignment.records));
        write(&self.masks, bytemuck::cast_slice(&assignment.masks));
    }
}
