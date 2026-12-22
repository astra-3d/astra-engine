//! The shade of things that float high over the ground, such as clouds.
//!
//! The renderer does not know what they are. A gem draws into [`SunShade::map`] how much
//! sunlight gets through, and says with [`SunShade::area`] which part of the world the map
//! shows. All surfaces read it, and so can haze and water.
//!
//! The map lies at the bottom of the layer. A place finds its texel by going along the light
//! up to there. The middle of the map is the finest part: `spread` metres from it, a texel is
//! already about 4 times as wide, and the edge is some 19 times `spread` away.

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
    /// [`FORMAT`](Self::FORMAT) and size [`SIDE`](Self::SIDE) draw into it.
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
    /// In the middle, a texel is this wide times 2 / [`SunShade::SIDE`].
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
    /// Texels along a side of the map.
    pub const SIDE: u32 = 512;

    /// A map without any shade.
    pub fn new(gpu: &Gpu) -> Self {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shade"),
            size: wgpu::Extent3d {
                width: Self::SIDE,
                height: Self::SIDE,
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
