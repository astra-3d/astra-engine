//! The GPU device.

use std::fmt;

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
        let descriptor = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
        Self::new(wgpu::Instance::new(descriptor), None)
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
        let downlevel = adapter.get_downlevel_capabilities().flags;
        if !downlevel.contains(wgpu::DownlevelFlags::INDIRECT_EXECUTION) {
            return Err(GpuError::Unsupported("draws that the GPU prepares itself"));
        }
        let textures = wgpu::Features::TEXTURE_BINDING_ARRAY
            | wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING;
        let needed = wgpu::Features::INDIRECT_FIRST_INSTANCE | textures;
        for (feature, name) in [
            (
                wgpu::Features::INDIRECT_FIRST_INSTANCE,
                "indirect draws with a first instance",
            ),
            (textures, "tables of textures"),
        ] {
            if !adapter.features().contains(feature) {
                return Err(GpuError::Unsupported(name));
            }
        }
        let room = adapter.limits().max_binding_array_elements_per_shader_stage;
        if room < crate::scene::MAX_TEXTURES {
            return Err(GpuError::Unsupported("enough textures at once"));
        }
        let device = wgpu::DeviceDescriptor {
            label: Some("astra-engine"),
            // Large scenes need larger buffers than the guaranteed minimum.
            required_limits: adapter.limits(),
            // Timestamps are for measuring; what uses them checks first.
            required_features: needed | (adapter.features() & wgpu::Features::TIMESTAMP_QUERY),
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

    /// Compiles a WGSL shader.
    ///
    /// # Panics
    ///
    /// If it has mistakes, naming the lines. wgpu's own message leaves those out.
    pub fn shader(&self, label: &str, source: &str) -> wgpu::ShaderModule {
        let errors = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });
        if let Some(error) = pollster::block_on(errors.pop()) {
            let info = pollster::block_on(module.get_compilation_info());
            let mut text = format!("the shader `{label}` has mistakes");
            for message in info.messages {
                let line = message.location.map_or(0, |l| l.line_number as usize);
                let code = source.lines().nth(line.saturating_sub(1)).unwrap_or("");
                text += &format!("\n  line {line}: {}\n    {}", message.message, code.trim());
            }
            panic!("{text}\n{error}");
        }
        module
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

    /// The device for a test that draws, or `None` with a message on a machine without a
    /// GPU.
    ///
    /// # Panics
    ///
    /// If there is no GPU although `AE_REQUIRE_GPU` is set, so that CI cannot skip unnoticed.
    pub fn for_test() -> Option<Self> {
        match Self::headless() {
            Ok(gpu) => Some(gpu),
            Err(error) => {
                let required = std::env::var("AE_REQUIRE_GPU").is_ok_and(|v| !v.is_empty());
                assert!(!required, "{error}");
                eprintln!("skipping GPU test: {error}");
                None
            }
        }
    }

    /// The adapter in words, for logs and benchmark reports.
    pub fn summary(&self) -> String {
        let info = self.adapter.get_info();
        format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type)
    }
}
