//! Showing pictures in a window.

use std::fmt;

use ae_core::log;
use ae_ecs::prelude::*;

use crate::{Gpu, GpuError};

type CreateSurface = Box<
    dyn Fn(&wgpu::Instance) -> Result<wgpu::Surface<'static>, wgpu::CreateSurfaceError>
        + Send
        + Sync,
>;

/// The chain of pictures that a window shows.
///
/// Handles resizing, minimised windows and lost surfaces. Drawing is linear: the view of a
/// frame encodes to sRGB when it is written.
#[derive(Resource)]
pub struct WindowSurface {
    create: CreateSurface,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    view_format: wgpu::TextureFormat,
    stale: bool,
}

/// A picture to draw into, to be handed back with [`Frame::present`].
pub struct Frame {
    texture: wgpu::SurfaceTexture,
    /// The view to draw into.
    pub view: wgpu::TextureView,
    /// Width and height in pixels.
    pub size: [u32; 2],
}

impl Frame {
    /// Shows the picture. Submit the commands that draw it first.
    pub fn present(self, gpu: &Gpu) {
        gpu.queue.present(self.texture);
    }
}

impl WindowSurface {
    /// Creates the device and a surface for `window`, which is a shared handle.
    ///
    /// # Errors
    ///
    /// Fails if no suitable GPU can draw to the window.
    pub fn open<W>(window: W) -> Result<(Gpu, Self), GpuError>
    where
        W: wgpu::WindowHandle + wgpu::rwh::HasDisplayHandle + Clone + fmt::Debug + 'static,
    {
        let (create, surface, gpu) = Gpu::with_backends(|backends| {
            let window = window.clone();
            let mut descriptor = wgpu::InstanceDescriptor::new_with_display_handle_from_env(
                Box::new(window.clone()),
            );
            descriptor.backends = backends;
            let instance = wgpu::Instance::new(descriptor);
            let create: CreateSurface =
                Box::new(move |instance| instance.create_surface(window.clone()));
            let surface = create(&instance).map_err(|e| GpuError::NoSurface(e.to_string()))?;
            let gpu = Gpu::new(instance, Some(&surface))?;
            Ok((create, surface, gpu))
        })?;
        let mut config = surface
            .get_default_config(&gpu.adapter, 1, 1)
            .ok_or_else(|| GpuError::NoSurface("no format in common".into()))?;
        let view_format = config.format.add_srgb_suffix();
        // Both ways: the picture is drawn as light, and an interface over it in plain colours.
        config.view_formats = [view_format, view_format.remove_srgb_suffix()]
            .into_iter()
            .filter(|format| *format != config.format)
            .collect();
        config.present_mode = wgpu::PresentMode::AutoVsync;
        let surface = Self {
            create,
            surface,
            config,
            view_format,
            stale: true,
        };
        Ok((gpu, surface))
    }

    /// The format that frames are drawn in.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.view_format
    }

    /// The next picture for a window of this size, or `None` if there is nothing to draw
    /// into now, for example because the window is hidden.
    pub fn frame(&mut self, gpu: &Gpu, size: [u32; 2]) -> Option<Frame> {
        if size.contains(&0) {
            return None;
        }
        if size != [self.config.width, self.config.height] {
            [self.config.width, self.config.height] = size;
            self.stale = true;
        }
        // Once more after repairing the surface; if that fails too, the next frame tries.
        for _ in 0..2 {
            if std::mem::take(&mut self.stale) {
                self.surface.configure(&gpu.device, &self.config);
            }
            match self.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(texture) => {
                    return Some(self.wrap(texture, size));
                }
                wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                    self.stale = true;
                    return Some(self.wrap(texture, size));
                }
                wgpu::CurrentSurfaceTexture::Outdated => self.stale = true,
                wgpu::CurrentSurfaceTexture::Lost => match (self.create)(&gpu.instance) {
                    Ok(surface) => {
                        self.surface = surface;
                        self.stale = true;
                    }
                    Err(error) => {
                        log::warn!(%error, "the window surface was lost");
                        return None;
                    }
                },
                wgpu::CurrentSurfaceTexture::Validation => {
                    log::error!("the window surface is not valid");
                    return None;
                }
                wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                    return None;
                }
            }
        }
        None
    }

    fn wrap(&self, texture: wgpu::SurfaceTexture, size: [u32; 2]) -> Frame {
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.view_format),
            ..Default::default()
        });
        Frame {
            texture,
            view,
            size,
        }
    }
}
