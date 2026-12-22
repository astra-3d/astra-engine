//! The shade of things that float high over the ground, such as clouds.
//!
//! The renderer does not know what they are. A gem draws into [`SunShade::map`] how much
//! sunlight gets through, and says with [`SunShade::area`] which part of the world the map
//! shows. All surfaces read it, and so can haze and water.
//!
//! The map lies at the bottom of the layer. A place finds its texel by going along the light
//! up to there. The map has three square levels side by side, all around the same middle. The
//! first goes `spread` metres to each side, and each other one 5 times as far as the one before
//! it. Within a level all texels are equally wide. So when the middle moves by whole texels of
//! the last level, see [`SunShade::grid`], all texels are where others were, and nothing jumps.

use ae_ecs::prelude::*;
use ae_world::Position;
use bytemuck::{Pod, Zeroable};

use crate::Gpu;

/// The struct `Shade`, and `sun_reaches`, which reads the map.
pub const SHADE_WGSL: crate::Wgsl = crate::wgsl!("shade.wgsl");

/// How much sunlight gets to places under something that floats.
#[derive(Resource, Clone, Debug)]
pub struct SunShade {
    /// What gets through: 1 is all of it. Render targets of the format
    /// [`FORMAT`](Self::FORMAT) and size [`SIZE`](Self::SIZE) draw into it.
    pub map: wgpu::TextureView,
    /// For reading the map.
    pub sampler: wgpu::Sampler,
    /// What the map shows. Without it nothing takes light away.
    pub area: Option<ShadeArea>,
}

/// The part of the world that a [`SunShade`] is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadeArea {
    /// The middle, at the bottom of the layer that takes the light.
    pub center: Position,
    /// The thickness of that layer in metres. Things in it get part of the shade, and things
    /// over it none.
    pub thick: f32,
    /// How far the finest level goes from there to each side, in metres.
    pub spread: f32,
}

/// `Shade` in `shade.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct ShadeUniform {
    center: [f32; 2],
    spread: f32,
    thick: f32,
    bottom: f32,
    padding: [f32; 3],
}

impl SunShade {
    /// The format of the map.
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
    /// How many levels there are, side by side.
    pub const LEVELS: u32 = 3;
    /// Width and height of the map in texels.
    pub const SIZE: [u32; 2] = [256 * Self::LEVELS, 256];

    /// A map without any shade.
    pub fn new(gpu: &Gpu) -> Self {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shade"),
            size: wgpu::Extent3d {
                width: Self::SIZE[0],
                height: Self::SIZE[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Self::FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Self {
            map: texture.create_view(&Default::default()),
            sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("shade"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            area: None,
        }
    }

    /// The distance in metres that the middle has to move by, if one level has `texels` along a
    /// side and the finest goes `spread` metres to each side.
    pub fn grid(spread: f32, texels: u32) -> f64 {
        let grows = 5.0_f64.powi(Self::LEVELS as i32 - 1);
        2.0 * f64::from(spread) * grows / f64::from(texels)
    }

    /// The values for the shader, for a camera at this place.
    pub fn uniform(&self, camera: Position) -> ShadeUniform {
        let Some(area) = self.area else {
            return ShadeUniform::default();
        };
        let way = area.center.sector.way_from(camera.sector) + area.center.local - camera.local;
        ShadeUniform {
            center: [way.x, way.z],
            spread: area.spread,
            thick: area.thick.max(1.0),
            bottom: way.y,
            padding: [0.0; 3],
        }
    }

    /// The layouts of the map and its sampler, for fragment shaders.
    pub fn layout(first: u32, visibility: wgpu::ShaderStages) -> [wgpu::BindGroupLayoutEntry; 2] {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        [
            entry(
                first,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            entry(
                first + 1,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ),
        ]
    }

    /// The map and its sampler, for a group with the entries of [`layout`](Self::layout).
    pub fn entries(&self, first: u32) -> [wgpu::BindGroupEntry<'_>; 2] {
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        [
            entry(first, wgpu::BindingResource::TextureView(&self.map)),
            entry(first + 1, wgpu::BindingResource::Sampler(&self.sampler)),
        ]
    }
}
