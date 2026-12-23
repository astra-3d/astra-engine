//! Shafts of light in the water, as a table of sums that a pixel reads once.

use astra_engine_client::prelude::*;
use astra_engine_client::render::{View, wgpu, wgsl};

use crate::WaterLook;
use crate::slopes::{self, FORMAT, buffer_type};

/// As in `shafts.wgsl`.
const ANGLES: u32 = 1536;
const TILTS: u32 = 48;
const SLICES: u32 = 24;
const RINGS: u32 = 256;

/// How much of the light that water turns aside leaves the beams of the sun, as in `deep.wgsl`.
const LEAVES_BEAM: f32 = 0.4;

/// `Fan` of `shafts.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Fan {
    sun: [f32; 3],
    depth: f32,
    first: [f32; 3],
    strength: f32,
    second: [f32; 3],
    padding: f32,
    takes: [f32; 3],
    corner_x: f32,
    beam: [f32; 3],
    corner_y: f32,
    ahead: [f32; 3],
    more: f32,
    right: [f32; 3],
    more_right: f32,
    down: [f32; 3],
    more_down: f32,
}

/// The way to the sun in the water, and two ways across it. `sun_in_water` in `through.wgsl` does
/// the same.
pub fn ways(sun: Vec3) -> [Vec3; 3] {
    let level = Vec2::new(sun.x, sun.z) / 1.333;
    let up = (1.0 - level.length_squared()).max(0.3).sqrt();
    let sun = Vec3::new(level.x, up, level.y).normalize();
    // It never points along x: it is at most 57 degrees from upright.
    let first = Vec3::X.reject_from_normalized(sun).normalize();
    [sun, first, sun.cross(first)]
}

/// What a metre of water takes from what one sees, and a metre of depth from the sun, as in
/// `deep.wgsl`.
pub fn takes(look: &WaterLook, sun: Vec3) -> [Vec3; 2] {
    let absorb = Vec3::from(look.absorb).clamp(Vec3::splat(1e-3), Vec3::splat(100.0));
    let scatter = Vec3::from(look.scatter).max(Vec3::ZERO);
    let [sun, ..] = ways(sun);
    [absorb + scatter, (absorb + scatter * LEAVES_BEAM) / sun.y]
}

pub struct Shafts {
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    gather: wgpu::ComputePipeline,
    fill: wgpu::ComputePipeline,
}

impl Shafts {
    pub fn new(gpu: &Gpu, pattern: &wgpu::TextureView, sampler: &wgpu::Sampler) -> Self {
        let buffer = |label, size, usage| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let uniform = buffer(
            "shafts of light",
            size_of::<Fan>() as u64,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let sums = buffer(
            "sums of light",
            u64::from(ANGLES * (RINGS + 1)) * 16,
            wgpu::BufferUsages::STORAGE,
        );
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shafts of light"),
            size: wgpu::Extent3d {
                width: ANGLES,
                height: TILTS,
                depth_or_array_layers: SLICES,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: FORMAT,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        let layout = slopes::layout(
            gpu,
            &[
                buffer_type(wgpu::BufferBindingType::Uniform),
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                buffer_type(wgpu::BufferBindingType::Storage { read_only: false }),
                wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: FORMAT,
                    view_dimension: wgpu::TextureViewDimension::D3,
                },
            ],
        );
        let group = slopes::group(
            gpu,
            &layout,
            &[
                uniform.as_entire_binding(),
                wgpu::BindingResource::TextureView(pattern),
                wgpu::BindingResource::Sampler(sampler),
                sums.as_entire_binding(),
                wgpu::BindingResource::TextureView(&view),
            ],
        );
        let module = gpu.shader("shafts", &[wgsl!("layers.wgsl"), wgsl!("shafts.wgsl")]);
        let [gather, fill] =
            ["gather", "fill"].map(|entry| slopes::compute(gpu, &module, Some(&layout), entry));
        Self {
            view,
            // Angles go around, and nothing else does.
            sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("shafts of light"),
                address_mode_u: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            uniform,
            group,
            gather,
            fill,
        }
    }

    /// Fills the table for an eye `depth` metres under the water at rest.
    pub fn run(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        view: &View,
        (look, sun, depth): (&WaterLook, Vec3, f32),
    ) {
        let [takes, beam] = takes(look, sun);
        let [sun, first, second] = ways(sun);
        let place = view.position().local;
        let rays = view.rays();
        let ahead = rays.corner + (rays.across + rays.down) * 0.5;
        let half = |way: Vec3| way * (2.0 / way.length_squared());
        let (right, down) = (half(rays.across), half(rays.down));
        // A cell of the table is up to 0.1 radians wide.
        let room = |way: Vec3| 0.13 * way.length() + 0.12;
        let fan = Fan {
            sun: sun.to_array(),
            depth: depth.max(0.0),
            first: first.to_array(),
            strength: look.shafts,
            second: second.to_array(),
            padding: 0.0,
            takes: takes.to_array(),
            corner_x: place.x,
            beam: beam.to_array(),
            corner_y: place.z,
            ahead: (ahead / ahead.length_squared()).to_array(),
            more: 0.0,
            right: right.to_array(),
            more_right: room(right),
            down: down.to_array(),
            more_down: room(down),
        };
        gpu.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&fan));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("shafts of light"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_pipeline(&self.gather);
        pass.dispatch_workgroups(ANGLES / 64, 1, 1);
        pass.set_pipeline(&self.fill);
        pass.dispatch_workgroups(ANGLES / 8, TILTS / 8, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ways_are_across_the_sun() {
        for sun in [
            Vec3::Y,
            Vec3::X,
            Vec3::new(-0.7, 0.2, 0.5).normalize(),
            Vec3::NEG_Z,
        ] {
            let [sun, first, second] = ways(sun);
            assert!(sun.y > 0.6, "{sun}");
            assert!(sun.dot(first).abs() < 1e-6 && sun.dot(second).abs() < 1e-6);
            assert!(first.dot(second).abs() < 1e-6);
            assert!((second.length() - 1.0).abs() < 1e-5);
        }
    }
}
