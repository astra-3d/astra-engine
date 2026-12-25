//! What is around everything: the sky that surfaces mirror, and the haze in front of them.
//!
//! The renderer does not know what a sky is. A gem draws one into a picture of its own and says so
//! with [`Surroundings::show_sky`], and the same goes for haze. Without them, surfaces get the even
//! light of [`Sun::ambient`](crate::Sun::ambient), and nothing is looked up.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ae_ecs::prelude::*;

use crate::Gpu;

/// The functions that read the [`Surroundings`], and `mirror_way`, for whoever draws the picture of
/// the sky.
pub const SURROUNDINGS_WGSL: crate::Wgsl = crate::wgsl!("surroundings.wgsl");

/// The sky and the haze, as pictures for the GPU. Copies are the same.
#[derive(Resource, Clone)]
pub struct Surroundings {
    now: Arc<Mutex<Now>>,
    /// For pictures with smaller versions.
    pub(crate) sampler: wgpu::Sampler,
}

struct Now {
    sky: Option<wgpu::TextureView>,
    haze: Option<wgpu::TextureView>,
    ground: [f32; 3],
    /// Goes up when bind groups are for older pictures.
    version: u32,
    /// Stand in where there is none.
    nothing: [wgpu::TextureView; 2],
}

impl Surroundings {
    /// Nothing around.
    pub fn new(gpu: &Gpu) -> Self {
        let view = |dimension| {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("nothing around"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            texture.create_view(&Default::default())
        };
        let now = Now {
            sky: None,
            haze: None,
            ground: [0.0; 3],
            version: 0,
            nothing: [wgpu::TextureDimension::D2, wgpu::TextureDimension::D3].map(view),
        };
        Self {
            now: Arc::new(Mutex::new(now)),
            sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("surroundings"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
        }
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Shows this sky on all surfaces from now on, or none. It is a square picture with smaller
    /// versions of itself, each the average of the one before it. `mirror_way` in
    /// [`SURROUNDINGS_WGSL`] says which direction is where. The sun is not in it, as it shines on
    /// surfaces by itself.
    pub fn show_sky(&self, picture: Option<&wgpu::TextureView>) {
        let mut now = self.now();
        if now.sky.as_ref() != picture {
            now.sky = picture.cloned();
            now.version += 1;
        }
    }

    /// The light that the ground sends up, which is mirrored below the horizon and shines on what
    /// faces down. Linear red, green and blue.
    pub fn set_ground(&self, light: [f32; 3]) {
        self.now().ground = light;
    }

    /// Shows this haze in front of see-through surfaces from now on, or none. It is a volume that
    /// is as wide and high as the picture. `haze_in` in [`SURROUNDINGS_WGSL`] says how far each
    /// slice is: its end has the light of the air until there, and in alpha what gets through.
    /// Solid things get their haze from whoever draws it.
    pub fn show_haze(&self, volume: Option<&wgpu::TextureView>) {
        let mut now = self.now();
        if now.haze.as_ref() != volume {
            now.haze = volume.cloned();
            now.version += 1;
        }
    }

    pub(crate) fn version(&self) -> u32 {
        self.now().version
    }

    /// The picture of the sky and the haze, or something that does no harm.
    pub(crate) fn views(&self) -> [wgpu::TextureView; 2] {
        let now = self.now();
        let [sky, haze] = &now.nothing;
        [
            now.sky.as_ref().unwrap_or(sky).clone(),
            now.haze.as_ref().unwrap_or(haze).clone(),
        ]
    }

    /// The light of the ground, and whether there are a sky and haze.
    pub(crate) fn of_view(&self) -> ([f32; 3], [bool; 2]) {
        let now = self.now();
        (now.ground, [now.sky.is_some(), now.haze.is_some()])
    }
}
