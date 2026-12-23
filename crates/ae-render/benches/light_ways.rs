//! Ways to find the lamps that light a place, compared before one was chosen for the engine.
//!
//! ```sh
//! cargo bench -p ae-render --bench light_ways
//! ```
//!
//! Draws a village that is only calculated at 2560 x 1440 with 256 and 512 lamps in view.
//! Every way gives the same picture, which is checked. All shade in the same manner, so only
//! finding the lamps differs. "CPU" is the time to assign and send, "GPU" that of an
//! assignment there, and "picture" that of drawing, without what it takes with no lamps. Lower
//! quartiles in milliseconds, all ways in turn.
//!
//! - **lists**: the CPU makes a list for each cell of a grid.
//! - **grid**: a compute shader tests all lamps against each cell and sets bits.
//! - **bins**: bits for tiles of the picture, and the first and last lamp for slabs of depth
//!   (Drobot, 2017).
//! - **slabs**: bits for tiles, and bits for slabs of depth too.
//! - **heads**: the same with one more word for each tile and slab, which says which of its
//!   words are not 0. The lamps are sorted by distance and then by place in the picture, so
//!   that few are.
//! - **nested**: as heads, with one loop for words and one in it for bits.
//! - **ready**: as nested, and what only depends on the surface is calculated once and not for
//!   each lamp. The engine does this.

use std::time::Instant;

use ae_render::{Gpu, wgpu, wgsl};
use ae_world::glam::{Vec2, Vec3, Vec4};
use bytemuck::{Pod, Zeroable};

const SIZE: [u32; 2] = [2560, 1440];
const FAR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
const LIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Frame {
    camera: Vec3,
    count: u32,
    right: Vec3,
    words: u32,
    up: Vec3,
    slab_scale: f32,
    ahead: Vec3,
    slab_offset: f32,
    half: Vec2,
    size: Vec2,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Lamp {
    place: Vec3,
    inverse_range: f32,
    color: Vec3,
    radius: f32,
    ball: Vec4,
}

/// The slopes between which a ball is seen, along one axis. `side` and `ahead` are its middle.
fn slopes(side: f32, ahead: f32, radius: f32) -> [f32; 2] {
    let root = side * side + ahead * ahead - radius * radius;
    if root <= 0.0 {
        return [f32::NEG_INFINITY, f32::INFINITY];
    }
    let (root, along) = (radius * root.sqrt(), side * ahead);
    let below = ahead * ahead - radius * radius;
    if ahead > radius && below > 1e-6 {
        return [(along - root) / below, (along + root) / below];
    }
    // It reaches behind the camera, so there is only one edge.
    let edge = |sum: f32| (side * side - radius * radius) / sum;
    if side > 0.0 && along + root > 0.0 {
        [edge(along + root), f32::INFINITY]
    } else if side < 0.0 && root - along > 0.0 {
        [f32::NEG_INFINITY, -edge(root - along)]
    } else {
        [f32::NEG_INFINITY, f32::INFINITY]
    }
}

/// The part of a ball between two planes, as a smaller ball.
fn cut(middle: f32, radius: f32, low: f32, high: f32) -> Option<(f32, f32)> {
    let nearest = middle.clamp(low, high);
    let away = middle - nearest;
    let rest = radius * radius - away * away;
    (rest > 0.0).then(|| (nearest, rest.sqrt()))
}

fn cells([from, to]: [f32; 2], half: f32, count: u32) -> std::ops::Range<u32> {
    let place = |slope: f32| (slope / half * 0.5 + 0.5) * count as f32;
    let first = (place(from) - 0.01).clamp(0.0, count as f32) as u32;
    let end = (place(to) + 1.01).clamp(0.0, count as f32) as u32;
    first..end
}

/// Calls `each` with the rows and the columns of tiles that a ball is in.
fn tiles(ball: Vec4, half: Vec2, grid: [u32; 2], mut each: impl FnMut(u32, std::ops::Range<u32>)) {
    let [x, y, z, radius] = ball.to_array();
    let rows = cells(slopes(y, z, radius), half.y, grid[1]);
    for row in rows {
        // The planes of a row lean, so the ball is cut by the nearer one.
        let slope = |row: u32| (row as f32 / grid[1] as f32 * 2.0 - 1.0) * half.y;
        let (low, high) = (slope(row), slope(row + 1));
        let (mut ahead, mut smaller) = (z, radius);
        let edge = if y > high * z {
            Some(high)
        } else if y < low * z {
            Some(low)
        } else {
            None
        };
        if let Some(edge) = edge {
            let away = (y - edge * z) / (1.0 + edge * edge);
            let rest = radius * radius - away * away * (1.0 + edge * edge);
            if rest > 0.0 {
                ahead = z + away * edge;
                smaller = rest.sqrt();
            }
        }
        each(row, cells(slopes(x, ahead, smaller), half.x, grid[0]));
    }
}

const GRID: [u32; 3] = [32, 18, 24];

struct Assigned {
    across: Vec<u32>,
    along: Vec<u32>,
    pairs: Vec<(u32, u32)>,
    scale: f32,
    offset: f32,
}

impl Assigned {
    /// Fits slabs of depth to the lamps, each a little thicker than the one before it.
    fn fit(&mut self, lamps: &[Lamp], slabs: u32) {
        let near = lamps.iter().map(|l| l.ball.z - l.ball.w);
        let near = near.fold(f32::MAX, f32::min).max(0.5) * 0.999;
        let far = lamps.iter().map(|l| l.ball.z + l.ball.w);
        let far = far.fold(0.0, f32::max).max(near * 1.01) * 1.001;
        self.scale = slabs as f32 / (far / near).log2();
        self.offset = -near.log2() * self.scale;
    }

    fn slab(&self, depth: f32, slabs: u32) -> u32 {
        let slab = depth.max(1e-3).log2() * self.scale + self.offset;
        slab.clamp(0.0, slabs as f32 - 1.0) as u32
    }

    fn lists(&mut self, lamps: &[Lamp], half: Vec2) {
        let [width, height, depth] = GRID;
        self.fit(lamps, depth);
        self.pairs.clear();
        self.across.clear();
        self.across.resize((width * height * depth) as usize + 1, 0);
        for (i, lamp) in (0..).zip(lamps) {
            let [x, y, z, radius] = lamp.ball.to_array();
            for slab in self.slab(z - radius, depth)..=self.slab(z + radius, depth) {
                let edge = |slab: u32| ((slab as f32 - self.offset) / self.scale).exp2();
                let low = if slab == 0 { 0.0 } else { edge(slab) * 0.999 };
                let Some((z, radius)) = cut(z, radius, low, edge(slab + 1) * 1.001) else {
                    continue;
                };
                let ball = Vec4::new(x, y, z, radius);
                tiles(ball, half, [width, height], |row, columns| {
                    for column in columns {
                        let cell = (slab * height + row) * width + column;
                        self.pairs.push((cell, i));
                        self.across[cell as usize + 1] += 1;
                    }
                });
            }
        }
        for i in 1..self.across.len() {
            self.across[i] += self.across[i - 1];
        }
        self.along.clear();
        self.along.resize(self.pairs.len().max(1), 0);
        for &(cell, lamp) in self.pairs.iter().rev() {
            // Counts down from the end, which leaves the beginning of each list.
            let place = &mut self.across[cell as usize + 1];
            *place -= 1;
            self.along[*place as usize] = lamp;
        }
        // Now each number is one place too far.
        self.across.copy_within(1.., 0);
        *self.across.last_mut().expect("not empty") = self.pairs.len() as u32;
    }

    fn heads(&mut self, lamps: &[Lamp], half: Vec2, tile: [u32; 2], slabs: u32) {
        let stride = lamps.len().div_ceil(32) as u32 + 1;
        self.fit(lamps, slabs);
        self.across.clear();
        self.across.resize((tile[0] * tile[1] * stride) as usize, 0);
        self.along.clear();
        self.along.resize((slabs * stride) as usize, 0);
        for (i, lamp) in (0..).zip(lamps) {
            let (word, bit) = (i / 32, 1 << (i % 32));
            tiles(lamp.ball, half, tile, |row, columns| {
                for column in columns {
                    let head = ((row * tile[0] + column) * stride) as usize;
                    self.across[head] |= 1 << word;
                    self.across[head + 1 + word as usize] |= bit;
                }
            });
            let [_, _, z, radius] = lamp.ball.to_array();
            for slab in self.slab(z - radius, slabs)..=self.slab(z + radius, slabs) {
                let head = (slab * stride) as usize;
                self.along[head] |= 1 << word;
                self.along[head + 1 + word as usize] |= bit;
            }
        }
    }

    fn masks(&mut self, lamps: &[Lamp], half: Vec2, tile: [u32; 2], slabs: u32, all_bits: bool) {
        let words = lamps.len().div_ceil(32) as u32;
        self.fit(lamps, slabs);
        self.across.clear();
        self.across.resize((tile[0] * tile[1] * words) as usize, 0);
        self.along.clear();
        let empty = if all_bits { 0 } else { 0xffff };
        self.along.resize(slabs as usize, empty);
        if all_bits {
            self.along.resize((slabs * (words + 1)) as usize, 0);
        }
        for (i, lamp) in (0..).zip(lamps) {
            let (word, bit) = (i / 32, 1 << (i % 32));
            tiles(lamp.ball, half, tile, |row, columns| {
                for column in columns {
                    self.across[((row * tile[0] + column) * words + word) as usize] |= bit;
                }
            });
            let [_, _, z, radius] = lamp.ball.to_array();
            for slab in self.slab(z - radius, slabs)..=self.slab(z + radius, slabs) {
                let range = self.along[slab as usize];
                let (mut first, mut last) = (range & 0xffff, range >> 16);
                if all_bits {
                    first = if last == 0 { word } else { first };
                    last = word + 1;
                    self.along[(slabs + slab * words + word) as usize] |= bit;
                } else {
                    first = first.min(i);
                    last = i;
                }
                self.along[slab as usize] = first | last << 16;
            }
        }
    }
}

/// Views of the village: from where, and the direction.
fn views() -> [(&'static str, Vec3, Vec3, f32); 4] {
    [
        (
            "street, 1.8 m",
            Vec3::new(16.0, 1.8, 16.0),
            Vec3::new(1.0, -0.02, 0.35),
            1.0,
        ),
        (
            "hill, 60 m",
            Vec3::new(0.0, 60.0, 0.0),
            Vec3::new(1.0, -0.45, 0.2),
            1.0,
        ),
        (
            "above, 400 m",
            Vec3::new(0.0, 400.0, 0.0),
            Vec3::new(0.3, -1.0, 0.0),
            1.0,
        ),
        // Lamps of a stadium or a harbour, which reach far.
        (
            "above, 20 km",
            Vec3::new(0.0, 20_000.0, 0.0),
            Vec3::new(0.1, -1.0, 0.0),
            30.0,
        ),
    ]
}

/// The nearest lamps in view.
fn village(count: usize, (eye, ahead, large): (Vec3, Vec3, f32), frame: &Frame) -> Vec<Lamp> {
    let mut lamps = Vec::new();
    let step = 16.0 * large;
    let middle = eye
        + ahead
            * if ahead.y < -0.1 {
                eye.y / -ahead.y
            } else {
                200.0
            };
    let middle = (middle / step).round() * step;
    for i in 0..200 * 200_i32 {
        let noise = |n: u32| {
            let x = (i as u32 ^ n.wrapping_mul(0x9E37_79B9)).wrapping_mul(0x85EB_CA6B);
            f32::from(((x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35) >> 16) as u16) / 65_535.0
        };
        let grid = Vec3::new((i % 200 - 100) as f32, 0.0, (i / 200 - 100) as f32) * step;
        let off = Vec3::new(noise(1), 0.0, noise(2)) * step;
        let place = Vec3::new(middle.x, 4.0 + 3.0 * noise(3), middle.z) + grid + off - eye;
        let range = (18.0 + 14.0 * noise(4)) * large;
        let ball = Vec3::new(
            place.dot(frame.right),
            place.dot(frame.up),
            place.dot(ahead),
        );
        let sees = |side: f32, half: f32| {
            (ball.z * half - side.abs()) / (1.0 + half * half).sqrt() > -range
        };
        if ball.z > -range && sees(ball.x, frame.half.x) && sees(ball.y, frame.half.y) {
            lamps.push(Lamp {
                place,
                inverse_range: 1.0 / (range * range),
                color: Vec3::new(1.0, 0.7, 0.4) * 10.0 * large * large,
                radius: 0.1,
                ball: ball.extend(range),
            });
        }
    }
    lamps.sort_by(|a, b| a.place.length().total_cmp(&b.place.length()));
    lamps.truncate(count);
    lamps.sort_by_key(|l| {
        let z = l.ball.z.max(1.0);
        let side = |v: f32, half: f32| ((v / (z * half) * 0.5 + 0.5).clamp(0.0, 1.0) * 31.0) as u32;
        let (x, y) = (side(l.ball.x, frame.half.x), side(l.ball.y, frame.half.y));
        let near = (0..5).fold(0, |key, bit| {
            key | (x >> bit & 1) << (2 * bit) | (y >> bit & 1) << (2 * bit + 1)
        });
        ((z.log2() * 2.0) as u32) << 10 | near
    });
    lamps
}

struct Way {
    name: &'static str,
    fragment: &'static str,
    pipeline: wgpu::RenderPipeline,
    tile: [u32; 2],
    slabs: u32,
}

fn main() {
    let gpu = Gpu::headless().expect("a GPU to measure");
    println!("{}", gpu.summary());
    assert!(
        gpu.device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY)
    );
    let module = gpu.shader("light ways", &[wgsl!("light_ways.wgsl")]);
    use wgpu::BufferUsages as Usage;
    let buffer = |label, size, usage| {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let storage = Usage::STORAGE | Usage::COPY_DST;
    let uniform = buffer(
        "frame",
        size_of::<Frame>() as u64,
        Usage::UNIFORM | Usage::COPY_DST,
    );
    let lamp_buffer = buffer("lamps", 1024 * size_of::<Lamp>() as u64, storage);
    let across = buffer("across", 8 << 20, storage);
    let along = buffer("along", 8 << 20, storage);
    let made = buffer("made", 8 << 20, storage);
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let read = wgpu::BufferBindingType::Storage { read_only: true };
    let write = wgpu::BufferBindingType::Storage { read_only: false };
    let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
        gpu.device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: None,
                entries,
            })
    };
    let (fragment, compute) = (wgpu::ShaderStages::FRAGMENT, wgpu::ShaderStages::COMPUTE);
    let texture = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: fragment,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let of_frame = wgpu::BufferBindingType::Uniform;
    let shading = layout(&[
        entry(0, fragment, of_frame),
        entry(1, fragment, read),
        entry(2, fragment, read),
        entry(3, fragment, read),
    ]);
    let making = layout(&[
        entry(0, compute, of_frame),
        entry(1, compute, read),
        entry(4, compute, write),
    ]);
    let looking = layout(&[texture(0), texture(1)]);
    let bind = |layout, entries: &[(u32, &wgpu::Buffer)]| {
        let entries: Vec<_> = entries
            .iter()
            .map(|(binding, buffer)| wgpu::BindGroupEntry {
                binding: *binding,
                resource: buffer.as_entire_binding(),
            })
            .collect();
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout,
            entries: &entries,
        })
    };
    let from_cpu = [(0, &uniform), (1, &lamp_buffer), (2, &across), (3, &along)];
    let from_cpu = bind(&shading, &from_cpu);
    let from_gpu = [(0, &uniform), (1, &lamp_buffer), (2, &made), (3, &along)];
    let from_gpu = bind(&shading, &from_gpu);
    let make_group = bind(&making, &[(0, &uniform), (1, &lamp_buffer), (4, &made)]);
    let target = |format| {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: SIZE[0],
                height: SIZE[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        texture.create_view(&Default::default())
    };
    let [places, normals] = [target(FAR_FORMAT), target(FAR_FORMAT)];
    let light = target(LIGHT_FORMAT);
    let seen = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &looking,
        entries: &[&places, &normals].map(|view| wgpu::BindGroupEntry {
            binding: u32::from(std::ptr::eq(view, &normals)),
            resource: wgpu::BindingResource::TextureView(view),
        }),
    });
    let pipeline_layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
        gpu.device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: groups,
                immediate_size: 0,
            })
    };
    let pipeline = |entry_point, tile: [u32; 2], slabs: u32, formats: &[wgpu::TextureFormat]| {
        let groups = [Some(&shading), Some(&looking)];
        let is_village = entry_point == "village";
        let groups = if is_village {
            &groups[..1]
        } else {
            &groups[..]
        };
        let constants = [
            ("TILES_X", f64::from(tile[0])),
            ("TILES_Y", f64::from(tile[1])),
            ("SLABS", f64::from(slabs)),
        ];
        let used = matches!(entry_point, "bins" | "slabs" | "heads" | "nested" | "ready");
        let targets: Vec<_> = formats.iter().map(|&format| Some(format.into())).collect();
        gpu.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry_point),
                layout: Some(&pipeline_layout(groups)),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry_point),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: if used { &constants } else { &[] },
                        ..Default::default()
                    },
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: None,
            })
    };
    let see = pipeline("village", [1, 1], 1, &[FAR_FORMAT, FAR_FORMAT]);
    let assign = gpu
        .device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("assign"),
            layout: Some(&pipeline_layout(&[Some(&making)])),
            module: &module,
            entry_point: Some("assign"),
            compilation_options: Default::default(),
            cache: None,
        });
    let way = |name, fragment, tile, slabs| Way {
        name,
        fragment,
        pipeline: pipeline(fragment, tile, slabs, &[LIGHT_FORMAT]),
        tile,
        slabs,
    };
    let ways = [
        way("no lamps", "dark", [1, 1], 1),
        way("lists 32x18x24", "lists", [1, 1], 1),
        way("grid 32x18x24", "grid", [1, 1], 1),
        way("bins 40x24+128", "bins", [40, 24], 128),
        way("slabs 32x18+64", "slabs", [32, 18], 64),
        way("slabs 40x24+128", "slabs", [40, 24], 128),
        way("heads 40x24+128", "heads", [40, 24], 128),
        way("nested 40x24+128", "nested", [40, 24], 128),
        way("ready 40x24+128", "ready", [40, 24], 128),
        way("ready 64x36+128", "ready", [64, 36], 128),
    ];
    let counting = pipeline("count", [1, 1], 1, &[LIGHT_FORMAT]);
    let reference = pipeline("all", [1, 1], 1, &[LIGHT_FORMAT]);

    let queries = gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
        label: None,
        ty: wgpu::QueryType::Timestamp,
        count: 4,
    });
    let resolved = buffer("times", 32, Usage::QUERY_RESOLVE | Usage::COPY_SRC);
    let mapped = buffer("times", 32, Usage::MAP_READ | Usage::COPY_DST);
    let draw = |encoder: &mut wgpu::CommandEncoder,
                pipeline: &wgpu::RenderPipeline,
                groups: &[&wgpu::BindGroup],
                views: &[&wgpu::TextureView]| {
        let targets: Vec<_> = views
            .iter()
            .map(|view| {
                Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })
            })
            .collect();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &targets,
            timestamp_writes: Some(wgpu::RenderPassTimestampWrites {
                query_set: &queries,
                beginning_of_pass_write_index: Some(2),
                end_of_pass_write_index: Some(3),
            }),
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        for (i, group) in (0..).zip(groups) {
            pass.set_bind_group(i, *group, &[]);
        }
        pass.draw(0..3, 0..1);
    };
    let picture = || {
        let row = SIZE[0] * 8;
        let size = u64::from(row * SIZE[1]);
        let copy = buffer("picture", size, Usage::MAP_READ | Usage::COPY_DST);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            light.texture().as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &copy,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            light.texture().size(),
        );
        gpu.queue.submit([encoder.finish()]);
        gpu.read(&copy)
    };

    let mut assigned = Assigned {
        across: Vec::new(),
        along: Vec::new(),
        pairs: Vec::new(),
        scale: 1.0,
        offset: 0.0,
    };
    for (name, eye, ahead, large) in views() {
        for count in [256, 512] {
            let ahead = ahead.normalize();
            let right = ahead.cross(Vec3::Y).normalize();
            let half = 22.5_f32.to_radians().tan();
            let mut frame = Frame {
                camera: eye,
                count: 0,
                right,
                words: 0,
                up: right.cross(ahead),
                slab_scale: 1.0,
                ahead,
                slab_offset: 0.0,
                half: Vec2::new(half * SIZE[0] as f32 / SIZE[1] as f32, half),
                size: Vec2::new(SIZE[0] as f32, SIZE[1] as f32),
            };
            let lamps = village(count, (eye, ahead, large), &frame);
            frame.count = lamps.len() as u32;
            frame.words = frame.count.div_ceil(32);
            gpu.queue
                .write_buffer(&uniform, 0, bytemuck::bytes_of(&frame));
            gpu.queue
                .write_buffer(&lamp_buffer, 0, bytemuck::cast_slice(&lamps));
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            draw(&mut encoder, &see, &[&from_cpu], &[&places, &normals]);
            draw(&mut encoder, &reference, &[&from_cpu, &seen], &[&light]);
            gpu.queue.submit([encoder.finish()]);
            let right_picture = picture();
            let texels = |bytes: &[u8]| -> Vec<u16> { bytemuck::cast_slice(bytes).to_vec() };
            let right_picture = texels(&right_picture);

            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            draw(&mut encoder, &counting, &[&from_cpu, &seen], &[&light]);
            gpu.queue.submit([encoder.finish()]);
            // Whole numbers up to 2,048 are exact in half floats.
            let value = |bits: u16| match bits {
                0 => 0.0,
                _ => f64::from(1024 + (bits & 1023)) * 2_f64.powi(i32::from(bits >> 10) - 25),
            };
            let reach: f64 = texels(&picture())
                .iter()
                .step_by(4)
                .map(|&bits| value(bits))
                .sum();
            let reach = reach / f64::from(SIZE[0] * SIZE[1]);
            println!("\n{name}, {} lamps, {reach:.1} reach a pixel", lamps.len());
            println!("                      CPU     GPU   picture     sent");
            let mut times: Vec<[Vec<f64>; 3]> = ways.iter().map(|_| Default::default()).collect();
            let mut sent = vec![0; ways.len()];
            for round in 0..40 {
                for (i, way) in ways.iter().enumerate() {
                    let start = Instant::now();
                    let is_grid = way.fragment == "grid";
                    match way.fragment {
                        "lists" => assigned.lists(&lamps, frame.half),
                        "grid" => assigned.fit(&lamps, GRID[2]),
                        "bins" | "slabs" => assigned.masks(
                            &lamps,
                            frame.half,
                            way.tile,
                            way.slabs,
                            way.fragment == "slabs",
                        ),
                        "heads" | "nested" | "ready" => {
                            assigned.heads(&lamps, frame.half, way.tile, way.slabs);
                        }
                        _ => {}
                    }
                    (frame.slab_scale, frame.slab_offset) = (assigned.scale, assigned.offset);
                    gpu.queue
                        .write_buffer(&uniform, 0, bytemuck::bytes_of(&frame));
                    if !is_grid && way.fragment != "dark" {
                        let bytes = bytemuck::cast_slice(&assigned.across);
                        gpu.queue.write_buffer(&across, 0, bytes);
                        gpu.queue
                            .write_buffer(&along, 0, bytemuck::cast_slice(&assigned.along));
                        sent[i] = 4 * (assigned.across.len() + assigned.along.len());
                    }
                    let cpu = start.elapsed().as_secs_f64() * 1e3;
                    let mut encoder = gpu.device.create_command_encoder(&Default::default());
                    if is_grid {
                        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                            label: None,
                            timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                                query_set: &queries,
                                beginning_of_pass_write_index: Some(0),
                                end_of_pass_write_index: Some(1),
                            }),
                        });
                        pass.set_pipeline(&assign);
                        pass.set_bind_group(0, &make_group, &[]);
                        pass.dispatch_workgroups(GRID.iter().product::<u32>().div_ceil(64), 1, 1);
                    }
                    let group = if is_grid { &from_gpu } else { &from_cpu };
                    draw(&mut encoder, &way.pipeline, &[group, &seen], &[&light]);
                    gpu.queue.submit([encoder.finish()]);
                    gpu.device
                        .poll(wgpu::PollType::wait_indefinitely())
                        .expect("the GPU finishes");
                    let mut encoder = gpu.device.create_command_encoder(&Default::default());
                    encoder.resolve_query_set(&queries, 0..4, &resolved, 0);
                    encoder.copy_buffer_to_buffer(&resolved, 0, &mapped, 0, None);
                    gpu.queue.submit([encoder.finish()]);
                    let ticks = gpu.read(&mapped);
                    let ticks: &[u64] = bytemuck::cast_slice(&ticks);
                    let ms = f64::from(gpu.queue.get_timestamp_period()) / 1e6;
                    let since = |a: usize| ticks[a + 1].saturating_sub(ticks[a]) as f64 * ms;
                    if round >= 4 {
                        times[i][0].push(cpu);
                        times[i][1].push(if is_grid { since(0) } else { 0.0 });
                        times[i][2].push(since(2));
                    }
                    if round == 0 && way.fragment != "dark" {
                        // Half floats of nearly the same light differ by a few steps.
                        let same = texels(&picture());
                        let off = same.iter().zip(&right_picture);
                        let off = off.map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
                        assert!(off <= 8, "{}: {off} steps off", way.name);
                    }
                }
            }
            let quartile = |times: &mut Vec<f64>| {
                times.sort_by(f64::total_cmp);
                times[times.len() / 4]
            };
            let dark = quartile(&mut times[0][2]);
            for (i, way) in ways.iter().enumerate().skip(1) {
                let [cpu, assign, drawn] = &mut times[i];
                println!(
                    "{:<16} {:>8.3} {:>7.3} {:>9.3} {:>7} K",
                    way.name,
                    quartile(cpu),
                    quartile(assign),
                    quartile(drawn) - dark,
                    sent[i] / 1024
                );
            }
        }
    }
}
