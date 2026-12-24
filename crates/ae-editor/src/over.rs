//! The passes that draw the grid and the edge around what is selected.

use crate::eye::Eye;
use crate::look;
use astra_engine_client::math::camera::rh::proj::directx::perspective_infinite_reverse;
use astra_engine_client::math::{Affine3A, Mat4, Vec4};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    DEPTH_TEXTURE, TONE_PASS, TextureDescription, Vertex, wgpu, wgsl,
};
use astra_engine_client::scene::linear;
use std::sync::Arc;
use wgpu::util::DeviceExt;

const MASK: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
const CLEAR: &str = "clear";

/// Behind everything, linear.
#[derive(Resource)]
pub struct Backdrop(pub [f32; 3]);

/// What lies over the picture. Without it, nothing does.
#[derive(Resource)]
pub struct Over {
    eye: wgpu::Buffer,
    /// Vertices, indices, their number, and the matrix.
    chosen: Vec<(Arc<Uploaded>, wgpu::Buffer)>,
}

/// A mesh on the GPU, as its picture alone does not show where it ends.
struct Uploaded {
    of: Arc<Mesh>,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}
/// Meshes that were just selected.
#[derive(Default)]
pub struct Uploads(Vec<Arc<Uploaded>>);

impl Over {
    pub fn new(
        gpu: &Gpu,
        uploads: &mut Uploads,
        eye: Eye,
        [width, height]: [u32; 2],
        grid: bool,
        chosen: &[(Arc<Mesh>, Affine3A)],
    ) -> Self {
        let shape = width as f32 / height.max(1) as f32;
        let (camera, ..) = eye.camera();
        let [right, up, forward] = eye.axes();
        let color = |c: astra::Color, w: f32| -> Vec4 {
            let [r, g, b] = linear([c.r, c.g, c.b]);
            Vec4::new(r, g, b, w)
        };
        // As wide on every screen.
        let edge = if chosen.is_empty() {
            0.
        } else {
            (height as f32 / 450.).clamp(1.5, 3.)
        };
        let values = [
            eye.position().extend(camera.near),
            (right * Eye::SPREAD * shape).extend(0.),
            (up * Eye::SPREAD).extend(0.),
            forward.extend(eye.distance),
            color(look::WIRE, f32::from(u8::from(grid))),
            color(look::EDGE, edge),
            color(look::AXES[0], 0.),
            color(look::AXES[2], 0.),
        ];
        let numbers: Vec<u8> = values.iter().flat_map(|v| bytes(&v.to_array())).collect();
        let buffer = |usage, contents: &[u8]| {
            (gpu.device).create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("editor"),
                contents,
                usage,
            })
        };
        uploads
            .0
            .retain(|u| chosen.iter().any(|(mesh, _)| Arc::ptr_eq(mesh, &u.of)));
        let projection = perspective_infinite_reverse(camera.fov_y, shape, camera.near);
        let (_, _, at) = eye.camera();
        let seen = projection
            * Mat4::from_quat(at.rotation.inverse())
            * Mat4::from_translation(-eye.position());
        let chosen = chosen.iter().map(|(mesh, place)| {
            let known = uploads.0.iter().find(|u| Arc::ptr_eq(&u.of, mesh));
            let uploaded = known.cloned().unwrap_or_else(|| {
                let places = mesh
                    .vertices
                    .iter()
                    .flat_map(|v: &Vertex| bytes(&v.position));
                let vertices: Vec<u8> = places.collect();
                let indices = mesh.primitives.iter().flat_map(|p| &p.indices);
                let indices: Vec<u8> = indices.flat_map(|i| i.to_le_bytes()).collect();
                let new = Arc::new(Uploaded {
                    of: Arc::clone(mesh),
                    vertices: buffer(wgpu::BufferUsages::VERTEX, &vertices),
                    indices: buffer(wgpu::BufferUsages::INDEX, &indices),
                    count: (indices.len() / 4) as u32,
                });
                uploads.0.push(Arc::clone(&new));
                new
            });
            let matrix = (seen * Mat4::from(*place)).to_cols_array();
            (
                uploaded,
                buffer(wgpu::BufferUsages::VERTEX, &bytes(&matrix)),
            )
        });
        Self {
            chosen: chosen.collect(),
            eye: buffer(wgpu::BufferUsages::UNIFORM, &numbers),
        }
    }
}
fn bytes(numbers: &[f32]) -> Vec<u8> {
    numbers.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// The first pass of all, which has to be there before others say that they come after it.
pub fn add_clear(graph: &mut RenderGraph) {
    let screen = graph.screen();
    graph.add(Pass::new(CLEAR).writes(screen).run(move |world, cx| {
        let [r, g, b] = world.resource::<Backdrop>().0.map(f64::from);
        let color = wgpu::Color { r, g, b, a: 1. };
        let view = cx.view(screen).clone();
        begin(cx.encoder, &view, wgpu::LoadOp::Clear(color));
    }));
}
fn begin<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("editor"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}

pub fn add_passes(gpu: &Gpu, graph: &mut RenderGraph) {
    let screen = graph.screen();
    let depth = (graph.find(DEPTH_TEXTURE)).expect("the scene has a depth texture");
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    let description = TextureDescription {
        format: MASK,
        usage,
    };
    let mask = graph.texture("chosen", description);
    let module = gpu.shader("editor", &[wgsl!("over.wgsl")]);
    let place = wgpu::vertex_attr_array![0 => Float32x3];
    let matrix = wgpu::vertex_attr_array![
        1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4
    ];
    let buffers = [
        Some(wgpu::VertexBufferLayout {
            array_stride: 12,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &place,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: 64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &matrix,
        }),
    ];
    let pipeline = |vertex, fragment, buffers: &[_], target: wgpu::ColorTargetState| {
        let descriptor = wgpu::RenderPipelineDescriptor {
            label: Some(vertex),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(vertex),
                compilation_options: Default::default(),
                buffers,
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(fragment),
                compilation_options: Default::default(),
                targets: &[Some(target)],
            }),
            multiview_mask: None,
            cache: None,
        };
        gpu.device.create_render_pipeline(&descriptor)
    };
    let chosen = pipeline("chosen_vertex", "chosen_fragment", &buffers, MASK.into());
    let over = wgpu::ColorTargetState {
        format: graph.screen_format(),
        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    };
    let over = pipeline("vertex", "fragment", &[], over);
    graph.add(Pass::new("chosen").writes(mask).run(move |world, cx| {
        let view = cx.view(mask).clone();
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        let mut pass = begin(cx.encoder, &view, clear);
        let Some(over) = world.get_resource::<Over>() else {
            return;
        };
        pass.set_pipeline(&chosen);
        for (mesh, matrix) in over.chosen.iter().filter(|(mesh, _)| mesh.count > 0) {
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            pass.set_vertex_buffer(1, matrix.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.count, 0, 0..1);
        }
    }));
    let draw = move |world: &World, cx: &mut astra_engine_client::render::PassContext<'_>| {
        let Some(on) = world.get_resource::<Over>() else {
            return;
        };
        let resources = [
            on.eye.as_entire_binding(),
            wgpu::BindingResource::TextureView(cx.view(depth)),
            wgpu::BindingResource::TextureView(cx.view(mask)),
        ];
        let mut number = 0..;
        let entries = resources.map(|resource| wgpu::BindGroupEntry {
            binding: number.next().unwrap_or(0),
            resource,
        });
        let group = cx.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("editor"),
            layout: &over.get_bind_group_layout(0),
            entries: &entries,
        });
        let view = cx.view(screen).clone();
        let mut pass = begin(cx.encoder, &view, wgpu::LoadOp::Load);
        pass.set_pipeline(&over);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    };
    graph.add(
        Pass::new("editor")
            .reads(depth)
            .reads(mask)
            .writes(screen)
            .after(TONE_PASS)
            // The interface of the game is in front of the grid.
            .before("interface")
            .run(draw),
    );
}
