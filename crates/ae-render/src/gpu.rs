//! The GPU device.

use std::sync::OnceLock;

use std::fmt;

use ae_core::log;
use ae_ecs::prelude::*;

/// Why there is no GPU to draw with.
#[derive(Debug)]
#[non_exhaustive]
pub enum GpuError {
    /// No adapter is available, not even a software one.
    NoAdapter(wgpu::RequestAdapterError),
    /// The adapter lacks something the renderer needs.
    Unsupported(&'static str),
    /// The adapter refused to create a device.
    NoDevice(wgpu::RequestDeviceError),
    /// The window cannot be drawn to.
    NoSurface(String),
}

impl fmt::Display for GpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoAdapter(e) => write!(f, "no usable GPU: {e}"),
            Self::Unsupported(what) => write!(f, "the GPU does not support {what}"),
            Self::NoDevice(e) => write!(f, "could not create a GPU device: {e}"),
            Self::NoSurface(e) => write!(f, "could not draw to the window: {e}"),
        }
    }
}

impl std::error::Error for GpuError {}

/// The GPU instance, adapter, device and queue. One per process: everything that draws
/// shares it, including Astra in the editor.
#[derive(Resource, Clone, Debug)]
pub struct Gpu {
    /// The wgpu instance.
    pub instance: wgpu::Instance,
    /// The physical device in use.
    pub adapter: wgpu::Adapter,
    /// The logical device.
    pub device: wgpu::Device,
    /// The device's queue.
    pub queue: wgpu::Queue,
}

impl Gpu {
    /// A device without a window, for tests and tools. `WGPU_BACKEND` chooses the backend.
    ///
    /// # Errors
    ///
    /// Fails if there is no suitable GPU, not even a software one.
    pub fn headless() -> Result<Self, GpuError> {
        Self::with_backends(|backends| {
            let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
            descriptor.backends = backends;
            Self::new(wgpu::Instance::new(descriptor), None)
        })
    }

    /// Opens a device with the backends to use: Metal on macOS, Vulkan on Linux, and on
    /// Windows Direct3D 12, or Vulkan if that fails. wgpu itself would prefer Vulkan on
    /// Windows. `WGPU_BACKEND` overrides all of this.
    pub(crate) fn with_backends<T>(
        open: impl Fn(wgpu::Backends) -> Result<T, GpuError>,
    ) -> Result<T, GpuError> {
        if let Some(chosen) = wgpu::Backends::from_env() {
            return open(chosen);
        }
        if cfg!(windows) {
            match open(wgpu::Backends::DX12) {
                Ok(opened) => return Ok(opened),
                Err(error) => log::warn!(%error, "Direct3D 12 does not work, trying Vulkan"),
            }
        }
        open(wgpu::Backends::PRIMARY)
    }

    /// The features that the renderer needs of a device. For a program that opens the device
    /// itself and hands it over with [`shared`](Self::shared), as the editor does.
    pub const FEATURES: wgpu::Features = wgpu::Features::INDIRECT_FIRST_INSTANCE.union(TEXTURES);

    /// Uses a device that something else opened, with all limits of its adapter.
    ///
    /// # Errors
    ///
    /// If the adapter or the device lacks something that the renderer needs.
    pub fn shared(
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
    ) -> Result<Self, GpuError> {
        check(&adapter)?;
        if !device.features().contains(Self::FEATURES) {
            return Err(GpuError::Unsupported("all features that were asked for"));
        }
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
        })
    }

    pub(crate) fn new(
        instance: wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Self, GpuError> {
        let request = |force_fallback_adapter| {
            pollster::block_on(
                instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::from_env()
                        .unwrap_or(wgpu::PowerPreference::HighPerformance),
                    force_fallback_adapter,
                    compatible_surface: surface,
                    ..Default::default()
                }),
            )
        };
        let adapter = match request(false) {
            Ok(adapter) => adapter,
            Err(first) => request(true).map_err(|_| GpuError::NoAdapter(first))?,
        };
        check(&adapter)?;
        let device = wgpu::DeviceDescriptor {
            label: Some("astra-engine"),
            // Large scenes need larger buffers than the guaranteed minimum.
            required_limits: adapter.limits(),
            // Timestamps are for measuring; what uses them checks first.
            required_features: Self::FEATURES
                | (adapter.features() & wgpu::Features::TIMESTAMP_QUERY),
            ..Default::default()
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&device)).map_err(GpuError::NoDevice)?;
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
        })
    }

    /// Waits for all submitted work and copies a buffer that has the usage `MAP_READ`. It
    /// stalls, so it is for tests and tools and not for frames.
    ///
    /// # Panics
    ///
    /// If the buffer cannot be mapped or the device is lost.
    pub fn read(&self, buffer: &wgpu::Buffer) -> Vec<u8> {
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |result| {
            result.expect("the buffer can be read");
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the GPU finishes its work");
        let bytes = slice
            .get_mapped_range()
            .expect("the buffer is mapped")
            .to_vec();
        buffer.unmap();
        bytes
    }

    /// The device for tests that draw, or `None` with a message on a machine without a
    /// GPU.
    ///
    /// # Panics
    ///
    /// If there is no GPU although `AE_REQUIRE_GPU` is set, so that CI cannot skip unnoticed.
    pub fn for_test() -> Option<Self> {
        // All tests of a program share one device. The Vulkan loader on Linux crashes now and
        // then when a thread looks for devices while another one uses its own.
        static SHARED: OnceLock<Result<Gpu, GpuError>> = OnceLock::new();
        match SHARED.get_or_init(Self::headless) {
            Ok(gpu) => Some(gpu.clone()),
            Err(error) => {
                let required = std::env::var("AE_REQUIRE_GPU").is_ok_and(|v| !v.is_empty());
                assert!(!required, "{error}");
                eprintln!("skipping GPU test: {error}");
                None
            }
        }
    }

    /// Whether the CPU does the work of the GPU, as on servers and in CI.
    pub fn is_software(&self) -> bool {
        self.adapter.get_info().device_type == wgpu::DeviceType::Cpu
    }

    /// The adapter in words, for logs and benchmark reports.
    pub fn summary(&self) -> String {
        let info = self.adapter.get_info();
        format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type)
    }
}

const TEXTURES: wgpu::Features = wgpu::Features::TEXTURE_BINDING_ARRAY
    .union(wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING);

/// Whether the renderer can work with an adapter.
fn check(adapter: &wgpu::Adapter) -> Result<(), GpuError> {
    let downlevel = adapter.get_downlevel_capabilities().flags;
    if !downlevel.contains(wgpu::DownlevelFlags::INDIRECT_EXECUTION) {
        return Err(GpuError::Unsupported("draws that the GPU prepares itself"));
    }
    for (feature, name) in [
        (
            wgpu::Features::INDIRECT_FIRST_INSTANCE,
            "indirect draws with a first instance",
        ),
        (TEXTURES, "tables of textures"),
    ] {
        if !adapter.features().contains(feature) {
            return Err(GpuError::Unsupported(name));
        }
    }
    let room = adapter.limits().max_binding_array_elements_per_shader_stage;
    if room < crate::scene::MAX_TEXTURES {
        return Err(GpuError::Unsupported("enough textures at once"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_system_uses_its_own_graphics_api() {
        if wgpu::Backends::from_env().is_some() {
            return;
        }
        let Some(gpu) = Gpu::for_test() else { return };
        let expected = if cfg!(windows) {
            wgpu::Backend::Dx12
        } else if cfg!(target_os = "macos") {
            wgpu::Backend::Metal
        } else {
            wgpu::Backend::Vulkan
        };
        assert_eq!(gpu.adapter.get_info().backend, expected);
    }
}
