//! Whether compute shaders are faster than the graphics card's own path for tiny triangles.
//!
//! ```sh
//! cargo bench -p ae-render --bench tiny
//! ```
//!
//! Small triangles all over a picture of 2560 x 1440, some of them behind others, with corners that
//! are in their places already, as Regolith has them. Both ways find the depth and the number of
//! the nearest triangle for each pixel, which is checked. Milliseconds until the GPU is done, without
//! what an empty list of commands takes, lower quartiles, all ways in turn.
//!
//! - **card**: a draw into a depth and a picture of numbers.
//! - **compute**: only depths and numbers of 32 bits, which every graphics card has. The first round
//!   finds the nearest depth for each pixel, the second one the triangle that has it.
//! - **first**: the first round alone, which is less than any such way can need.

use std::time::Instant;

use ae_render::{Gpu, wgpu};
use wgpu::util::DeviceExt;

const SIZE: [u32; 2] = [2560, 1440];

const SHADER: &str = "
struct Placed { place: vec3f, normal: u32, uv: vec2f, material: u32, thing: u32 }
@group(0) @binding(0) var<storage, read> placed: array<Placed>;
@group(0) @binding(1) var<storage, read> indices: array<u32>;
@group(0) @binding(2) var<storage, read_write> depths: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> numbers: array<u32>;
const SIZE = vec2f(2560.0, 1440.0);

struct Out { @builtin(position) at: vec4f, @location(0) @interpolate(flat) number: u32 }
@vertex fn corner(@location(0) place: vec3f, @location(1) number: u32) -> Out {
    return Out(vec4f(place.xy / SIZE * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), place.z, 1.0), number);
}
@fragment fn show(in: Out) -> @location(0) u32 { return in.number; }

@compute @workgroup_size(64, 1) fn clear(@builtin(global_invocation_id) id: vec3u) {
    let start = (id.y * 14400u + id.x) * 16u;
    for (var i = start; i < start + 16u; i++) {
        atomicStore(&depths[i], 0u);
        numbers[i] = 0u;
    }
}

fn draw(triangle: u32, is_first: bool) {
    if triangle * 3u >= arrayLength(&indices) { return; }
    let one = placed[indices[triangle * 3u]];
    let a = one.place;
    let b = placed[indices[triangle * 3u + 1u]].place;
    let c = placed[indices[triangle * 3u + 2u]].place;
    // Whole parts of a pixel, as the graphics card has them, so that edges fit.
    let p = array(vec2i(round(a.xy * 256.0)), vec2i(round(b.xy * 256.0)), vec2i(round(c.xy * 256.0)));
    let ab = p[1] - p[0];
    let ac = p[2] - p[0];
    let area = ab.x * ac.y - ab.y * ac.x;
    if area >= 0 { return; }
    let low = max((min(p[0], min(p[1], p[2])) + 127) >> vec2u(8u), vec2i());
    let high = min((max(p[0], max(p[1], p[2])) - 128) >> vec2u(8u), vec2i(SIZE) - 1);
    let share = 1.0 / f32(area);
    for (var y = low.y; y <= high.y; y++) {
        for (var x = low.x; x <= high.x; x++) {
            let at = vec2i(x, y) * 256 + 128 - p[0];
            let u = at.x * ac.y - at.y * ac.x;
            let v = ab.x * at.y - ab.y * at.x;
            let w = area - u - v;
            if u > 0 || v > 0 || w > 0 { continue; }
            let depth = a.z + (b.z - a.z) * f32(u) * share + (c.z - a.z) * f32(v) * share;
            let to = u32(y) * 2560u + u32(x);
            let bits = bitcast<u32>(depth);
            if is_first {
                atomicMax(&depths[to], bits);
            } else if atomicLoad(&depths[to]) == bits {
                numbers[to] = one.thing;
            }
        }
    }
}
// Groups of 128 triangles, as cells have them.
@compute @workgroup_size(128) fn first(@builtin(workgroup_id) g: vec3u, @builtin(local_invocation_index) i: u32) {
    draw((g.y * 256u + g.x) * 128u + i, true);
}
@compute @workgroup_size(128) fn second(@builtin(workgroup_id) g: vec3u, @builtin(local_invocation_index) i: u32) {
    draw((g.y * 256u + g.x) * 128u + i, false);
}
";

/// Grids of triangles with legs of `long` pixels in several layers.
fn triangles(count: u32, long: f32) -> (Vec<[u32; 8]>, Vec<u32>) {
    // 8 x 8 quads with 81 corners.
    let cells = count / 128;
    let across = SIZE[0] as f32 / (8.0 * long);
    let down = SIZE[1] as f32 / (8.0 * long);
    let mut corners = Vec::with_capacity(cells as usize * 81);
    let mut indices = Vec::with_capacity(count as usize * 3);
    let mut state = 1_u32;
    let mut chance = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as f32 / (1 << 24) as f32
    };
    for cell in 0..cells {
        let start = [chance() * (across - 1.0), chance() * (down - 1.0)].map(|v| v * 8.0 * long);
        let depth = 0.1 + 0.8 * chance();
        let first = corners.len() as u32;
        for i in 0..81_u32 {
            let [x, y] = [i % 9, i / 9].map(|v| v as f32 * long);
            let place = [
                start[0] + x + chance() * 0.3 * long,
                start[1] + y + chance() * 0.3 * long,
                depth + 0.001 * chance(),
            ];
            let [x, y, z] = place.map(f32::to_bits);
            corners.push([x, y, z, 0, 0, 0, 0, cell + 1]);
        }
        for i in 0..64 {
            let a = first + i / 8 * 9 + i % 8;
            indices.extend([a, a + 9, a + 1, a + 1, a + 9, a + 10]);
        }
    }
    (corners, indices)
}

fn main() {
    let gpu = Gpu::headless().expect("a GPU");
    println!("{}", gpu.summary());
    let device = &gpu.device;
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tiny"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    println!("  million   legs     card  compute    first  other pixels");
    for (million, long) in [(1, 1.0), (4, 0.7), (4, 1.0), (4, 2.0), (4, 4.0)] {
        run(&gpu, &module, million, long);
    }
}

fn run(gpu: &Gpu, module: &wgpu::ShaderModule, million: u32, long: f32) {
    use wgpu::BufferUsages as Usage;
    let device = &gpu.device;
    let (corners, indices) = triangles(million * 1_000_000, long);
    let full = |label, contents: &[u8], usage| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents,
            usage: usage | Usage::STORAGE,
        })
    };
    let count = indices.len() as u32;
    let placed = full("places", bytemuck::cast_slice(&corners), Usage::VERTEX);
    let list = full("indices", bytemuck::cast_slice(&indices), Usage::INDEX);
    drop((corners, indices));
    let pixels = u64::from(SIZE[0] * SIZE[1]) * 4;
    let empty = |label, size, usage| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let depths = empty("depths", pixels, Usage::STORAGE);
    let numbers = empty("numbers", pixels, Usage::STORAGE | Usage::COPY_SRC);
    let texture = |format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("tiny"),
            size: wgpu::Extent3d {
                width: SIZE[0],
                height: SIZE[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let color = texture(wgpu::TextureFormat::R32Uint, wgpu::TextureUsages::COPY_SRC);
    let depth = texture(
        wgpu::TextureFormat::Depth32Float,
        wgpu::TextureUsages::TEXTURE_BINDING,
    );
    let card = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("card"),
        layout: None,
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("corner"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: 32,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Uint32,
                        offset: 28,
                        shader_location: 1,
                    },
                ],
            })],
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("show"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::TextureFormat::R32Uint.into())],
        }),
        multiview_mask: None,
        cache: None,
    });
    let entry = |binding, read_only| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tiny"),
        entries: &[
            entry(0, true),
            entry(1, true),
            entry(2, false),
            entry(3, false),
        ],
    });
    let both = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("tiny"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let [clear, first, second] = ["clear", "first", "second"].map(|name| {
        device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(name),
            layout: Some(&both),
            module,
            entry_point: Some(name),
            compilation_options: Default::default(),
            cache: None,
        })
    });
    let buffers = [&placed, &list, &depths, &numbers];
    let entries: Vec<_> = (0..)
        .zip(buffers)
        .map(|(binding, buffer)| wgpu::BindGroupEntry {
            binding,
            resource: buffer.as_entire_binding(),
        })
        .collect();
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("tiny"),
        layout: &layout,
        entries: &entries,
    });
    let copies = Usage::COPY_DST | Usage::MAP_READ;
    let groups = (count / 3).div_ceil(128);
    let (color_view, depth_view) = (
        color.create_view(&Default::default()),
        depth.create_view(&Default::default()),
    );
    let mut times = [const { Vec::new() }; 4];
    // The clocks in passes are not good enough here: some drivers say 0 for a pass that draws.
    let time = |record: &dyn Fn(&mut wgpu::CommandEncoder)| {
        let mut encoder = device.create_command_encoder(&Default::default());
        record(&mut encoder);
        let before = Instant::now();
        gpu.queue.submit([encoder.finish()]);
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the GPU is done");
        before.elapsed().as_secs_f64() * 1000.0
    };
    let calculate = |encoder: &mut wgpu::CommandEncoder, rounds: &[&wgpu::ComputePipeline]| {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_bind_group(0, &group, &[]);
        pass.set_pipeline(&clear);
        pass.dispatch_workgroups(SIZE[0] * SIZE[1] / 1024 / 16, 16, 1);
        for round in rounds {
            pass.set_pipeline(round);
            pass.dispatch_workgroups(256, groups.div_ceil(256), 1);
        }
    };
    for _ in 0..40 {
        times[3].push(time(&|_| {}));
        times[2].push(time(&|encoder| calculate(encoder, &[&first])));
        times[1].push(time(&|encoder| calculate(encoder, &[&first, &second])));
        times[0].push(time(&|encoder| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("card"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                ..Default::default()
            });
            pass.set_pipeline(&card);
            pass.set_vertex_buffer(0, placed.slice(..));
            pass.set_index_buffer(list.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..count, 0, 0..1);
        }));
    }
    let [a, b] = [(); 2].map(|()| empty("check", pixels, copies));
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(&numbers, 0, &a, 0, Some(pixels));
    encoder.copy_texture_to_buffer(
        color.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &b,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE[0] * 4),
                rows_per_image: None,
            },
        },
        color.size(),
    );
    gpu.queue.submit([encoder.finish()]);
    let (a, b) = (gpu.read(&a), gpu.read(&b));
    let both = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0);
    let other = both.filter(|(a, b)| a != b).count();
    let [card, compute, first, nothing] = times.map(|mut times| {
        times.sort_by(f64::total_cmp);
        times[times.len() / 4]
    });
    println!(
        "  {million:>7} {long:>6.1} {:>8.2} {:>8.2} {:>8.2}  {:.2}%",
        card - nothing,
        compute - nothing,
        first - nothing,
        other as f64 * 100.0 / (pixels / 4) as f64
    );
}
