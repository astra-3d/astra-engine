//! Where the glass of the camera is in water that flows.
//!
//! Only the GPU knows how high that water is. It draws the triangles around the camera from above
//! into a tiny picture of heights, and `under.wgsl` cuts the view of the same frame along them.
//! The CPU gets the picture a few frames later, which is soon enough to decide what to draw.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use astra_engine_client::prelude::*;
use astra_engine_client::render::{View, wgpu, wgsl};

use crate::select::{QUADS, Square};
use crate::slopes;
use crate::under::Near;

/// Heights along a side. As in `under.wgsl`.
const SIDE: u32 = 16;
/// The bytes of a row in a buffer.
const ROW: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
/// How far water goes to the side at most, in metres.
const ASIDE: f32 = 3.0;
/// The CPU knows what was a few frames ago. The water may be so many metres higher or lower now.
const LATE: f32 = 0.3;
/// The height where there is no water.
const NONE: f32 = -1e9;

/// A picture on its way to the CPU.
struct Letter {
    buffer: wgpu::Buffer,
    is_here: Arc<AtomicBool>,
    state: State,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Free,
    /// Written in the last frame, with the camera at this height.
    Written(f32),
    Sent(f32),
}

/// The heights of the water at the glass, in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Heights {
    lowest: f32,
    middle: f32,
    highest: f32,
}

pub struct Glass {
    /// The picture, for `under.wgsl`.
    pub view: wgpu::TextureView,
    depth: wgpu::TextureView,
    size: wgpu::Buffer,
    group: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
    letters: [Letter; 4],
    known: Option<Heights>,
}

/// Half of what the picture shows, for the glass of a view, and how far that is from the eye.
fn half(view: &View) -> [f32; 2] {
    let rays = view.rays();
    let corners = [Vec3::ZERO, rays.across, rays.down, rays.across + rays.down];
    let away = corners.map(|way| (rays.corner + way).length() * rays.near);
    let reach = away.into_iter().fold(0.0, f32::max);
    [reach * 1.2, reach]
}

impl Heights {
    /// From the rows of a picture that was taken from a height of `eye`.
    fn of(bytes: &[u8], eye: f32) -> Self {
        let mut out = Self {
            lowest: f32::MAX,
            middle: NONE,
            highest: f32::MIN,
        };
        for (z, row) in (0..SIDE).zip(bytes.chunks(ROW as usize)) {
            for (x, height) in (0..SIDE).zip(row.as_chunks::<4>().0) {
                let height = f32::from_le_bytes(*height) + eye;
                out.lowest = out.lowest.min(height);
                out.highest = out.highest.max(height);
                if x == SIDE / 2 && z == SIDE / 2 {
                    out.middle = height;
                }
            }
        }
        out
    }
}

impl Glass {
    pub fn new(gpu: &Gpu, water: &wgpu::Buffer, points: &wgpu::Buffer) -> Self {
        let picture = |format, usage| {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("water at the glass"),
                size: wgpu::Extent3d {
                    width: SIDE,
                    height: SIDE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            texture.create_view(&Default::default())
        };
        let size = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("water at the glass"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let types = [
            wgpu::BufferBindingType::Uniform,
            wgpu::BufferBindingType::Uniform,
            wgpu::BufferBindingType::Storage { read_only: true },
        ];
        let mut binding = 0..;
        let entries = types.map(|ty| wgpu::BindGroupLayoutEntry {
            binding: binding.next().expect("without an end"),
            visibility: wgpu::ShaderStages::VERTEX,
            ty: slopes::buffer_type(ty),
            count: None,
        });
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("water at the glass"),
                entries: &entries,
            });
        let parts = [water, &size, points].map(|buffer| buffer.as_entire_binding());
        let group = slopes::group(gpu, &layout, &parts);
        let module = gpu.shader(
            "water at the glass",
            &[wgsl!("layout.wgsl"), wgsl!("glass.wgsl")],
        );
        let pipeline_layout = gpu
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("water at the glass"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
        let pipeline = gpu
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("water at the glass"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 4,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![0 => Uint32],
                    })],
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::TextureFormat::R32Float.into())],
                }),
                multiview_mask: None,
                cache: None,
            });
        let letters = [(); 4].map(|()| Letter {
            buffer: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("water at the glass"),
                size: u64::from(ROW * SIDE),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
            is_here: Arc::default(),
            state: State::Free,
        });
        Self {
            view: picture(
                wgpu::TextureFormat::R32Float,
                wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            ),
            depth: picture(
                wgpu::TextureFormat::Depth32Float,
                wgpu::TextureUsages::empty(),
            ),
            size,
            group,
            pipeline,
            letters,
            known: None,
        }
    }

    /// Reads what has come from earlier frames. Without `is_used` that is forgotten.
    pub fn read(&mut self, is_used: bool) {
        for letter in &mut self.letters {
            match letter.state {
                State::Free => {}
                State::Written(eye) => {
                    letter.is_here.store(false, Ordering::Relaxed);
                    let is_here = letter.is_here.clone();
                    letter
                        .buffer
                        .map_async(wgpu::MapMode::Read, .., move |result| {
                            is_here.store(result.is_ok(), Ordering::Release);
                        });
                    letter.state = State::Sent(eye);
                }
                State::Sent(eye) => {
                    if letter.is_here.load(Ordering::Acquire) {
                        if let Ok(bytes) = letter.buffer.get_mapped_range(..) {
                            self.known = Some(Heights::of(&bytes, eye));
                        }
                        letter.buffer.unmap();
                        letter.state = State::Free;
                    }
                }
            }
        }
        if !is_used {
            self.known = None;
        }
    }

    /// Draws the picture for a view. `squares` are all that are drawn, whose points are ready.
    pub fn run(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        view: &View,
        (squares, numbers, indices): (&[Square], &wgpu::Buffer, &wgpu::Buffer),
    ) {
        let [half, _] = half(view);
        gpu.queue
            .write_buffer(&self.size, 0, bytemuck::bytes_of(&[half, 0.0, 0.0, 0.0]));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("water at the glass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: f64::from(NONE),
                        ..wgpu::Color::BLACK
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.set_vertex_buffer(0, numbers.slice(..));
        let count = (indices.size() / 2) as u32;
        for (i, square) in (0..).zip(squares) {
            let size = square.spacing * QUADS as f32;
            let is_here = square
                .corner
                .iter()
                .all(|low| *low < half + ASIDE && low + size > -half - ASIDE);
            if is_here {
                pass.draw_indexed(0..count, 0, i..i + 1);
            }
        }
        drop(pass);
        let free = |letter: &&mut Letter| letter.state == State::Free;
        let Some(letter) = self.letters.iter_mut().find(free) else {
            return;
        };
        let texture = self.view.texture();
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &letter.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(ROW),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        letter.state = State::Written(view.position().local.y);
    }

    /// Puts what the GPU has seen in place of what the formula says.
    pub fn correct(&self, near: &mut Near, view: &View) {
        let Some(known) = self.known else {
            return;
        };
        let eye = view.position().local.y;
        let [half, reach] = half(view);
        near.wet = known.highest - eye > -reach - LATE;
        near.below = near.wet;
        let is_deep = known.lowest - eye > reach + LATE;
        near.line
            .see((known.middle - eye).max(-10.0), (!is_deep).then_some(half));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_are_read_row_by_row() {
        let mut bytes = vec![0; (ROW * SIDE) as usize];
        for z in 0..SIDE {
            for x in 0..SIDE {
                let at = (z * ROW + x * 4) as usize;
                let height = z as f32 + x as f32 * 0.01;
                bytes[at..at + 4].copy_from_slice(&height.to_le_bytes());
            }
        }
        let found = Heights::of(&bytes, 2.0);
        assert_eq!((found.lowest, found.highest), (2.0, 17.15));
        assert_eq!(found.middle, 10.08);
    }
}
