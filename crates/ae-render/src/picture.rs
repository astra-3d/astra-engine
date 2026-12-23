//! Drawing into memory instead of a window, for tests and tools.

use ae_app::{App, Render};
use ae_ecs::prelude::*;

use crate::{Gpu, RenderGraph, RenderStartup, Screen};

/// A finished picture, four bytes per pixel, row by row from the top left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// Width and height in pixels.
    pub size: [u32; 2],
    /// The channels in the order of [`Picture::FORMAT`].
    pub pixels: Vec<[u8; 4]>,
}

impl Picture {
    /// The screen format of a graph that draws pictures.
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

    /// Makes an application draw pictures instead of to a window, with `gpu`. Does what
    /// the gem for a window does when that opens.
    ///
    /// # Panics
    ///
    /// If the gems of the application do not fit together.
    pub fn set_up(app: &mut App, gpu: &Gpu) {
        crate::configure(app);
        app.build().expect("the gems fit together");
        app.insert_resource(gpu.clone())
            .insert_resource(RenderGraph::new(Self::FORMAT));
        app.world_mut().run_schedule(RenderStartup);
    }

    /// Draws a frame of an application that was [set up](Self::set_up) for it.
    ///
    /// # Panics
    ///
    /// Like [`draw`](Self::draw).
    pub fn take(app: &mut App, size: [u32; 2]) -> Self {
        let world = app.world_mut();
        world.insert_resource(Screen::of(size));
        world.run_schedule(Render);
        let gpu = world.resource::<Gpu>().clone();
        world.resource_scope(|world, mut graph: Mut<RenderGraph>| {
            Self::draw(&mut graph, world, &gpu, size)
        })
    }

    /// Writes it to a PNG file. Where nothing was drawn, the file is black.
    ///
    /// # Errors
    ///
    /// If the file cannot be written.
    pub fn save(&self, path: impl AsRef<std::path::Path>) -> std::io::Result<()> {
        let file = std::io::BufWriter::new(std::fs::File::create(path)?);
        let mut encoder = png::Encoder::new(file, self.size[0], self.size[1]);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        let pixels = self.pixels.iter().flat_map(|&[r, g, b, _]| [r, g, b]);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&pixels.collect::<Vec<u8>>())?;
        Ok(writer.finish()?)
    }

    /// Draws one frame of `graph`, waits for the GPU and reads the result.
    ///
    /// # Panics
    ///
    /// If the graph has another screen format than [`Picture::FORMAT`], its passes do not
    /// fit together, or the GPU fails.
    pub fn draw(graph: &mut RenderGraph, world: &World, gpu: &Gpu, size: [u32; 2]) -> Self {
        assert_eq!(graph.screen_format(), Self::FORMAT);
        let extent = wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Self::FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[Self::FORMAT.remove_srgb_suffix()],
            texture_binding_view_dimension: None,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let view = texture.create_view(&Default::default());
        graph
            .record(world, gpu, &mut encoder, &view, size)
            .expect("the passes fit together");

        let row = (size[0] * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("picture"),
            size: u64::from(row) * u64::from(size[1]),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            extent,
        );
        gpu.queue.submit([encoder.finish()]);
        let bytes = gpu.read(&buffer);
        let pixels = bytes
            .chunks_exact(row as usize)
            .flat_map(|line| line[..size[0] as usize * 4].as_chunks::<4>().0)
            .copied()
            .collect();
        Self { size, pixels }
    }

    /// The pixel at a place counted from the top left.
    pub fn at(&self, x: u32, y: u32) -> [u8; 4] {
        self.pixels[(y * self.size[0] + x) as usize]
    }
}
