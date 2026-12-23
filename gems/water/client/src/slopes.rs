//! Computes pictures of the slopes of waves, which the light needs.

use ae_gem_water::{ACTIVE, Moment, SHORT, Waves};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{wgpu, wgsl};
use astra_engine_client::world::SECTOR_SIZE;

/// As in `short.wgsl`.
const SIZE: u32 = 512;
const LEVELS: u32 = 10;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct ShortWave {
    times: [f32; 2],
    turn: f32,
    padding: f32,
    slope: [f32; 2],
    squeeze: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Short {
    waves: [ShortWave; ACTIVE],
    count: u32,
    padding: [u32; 3],
}

/// The slopes of waves up to [`SHORT`] metres long, in a square as large as a sector.
///
/// Red and green are the slopes along the wind and across it, blue and alpha their squares. In
/// the smaller levels these are averages, so a pixel gets both the mean slope and how much is
/// hidden in it.
pub struct ShortSlopes {
    pub view: wgpu::TextureView,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    fill_lines: wgpu::ComputePipeline,
    add_waves: wgpu::ComputePipeline,
    smaller: Smaller,
}

/// Fills the smaller levels of a texture.
struct Smaller {
    pipeline: wgpu::ComputePipeline,
    steps: Vec<(wgpu::BindGroup, u32)>,
}

fn compute(gpu: &Gpu, module: &wgpu::ShaderModule, entry: &str) -> wgpu::ComputePipeline {
    gpu.device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entry),
            layout: None,
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: None,
        })
}

fn level(texture: &wgpu::Texture, level: u32) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        base_mip_level: level,
        mip_level_count: Some(1),
        ..Default::default()
    })
}

impl Smaller {
    fn new(gpu: &Gpu, texture: &wgpu::Texture) -> Self {
        let module = gpu.shader("smaller", &[wgsl!("smaller.wgsl")]);
        let pipeline = compute(gpu, &module, "halve");
        let steps = (1..texture.mip_level_count())
            .map(|number| {
                let views = [level(texture, number - 1), level(texture, number)];
                let entries = [0, 1].map(|i| wgpu::BindGroupEntry {
                    binding: i as u32,
                    resource: wgpu::BindingResource::TextureView(&views[i]),
                });
                let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("smaller"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &entries,
                });
                (group, (texture.width() >> number).div_ceil(8))
            })
            .collect();
        Self { pipeline, steps }
    }

    fn run(&self, pass: &mut wgpu::ComputePass<'_>) {
        pass.set_pipeline(&self.pipeline);
        for (group, count) in &self.steps {
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(*count, *count, 1);
        }
    }
}

impl ShortSlopes {
    pub fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("slopes of short waves"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let uniform = buffer(
            "short waves",
            size_of::<Short>() as u64,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let lines = buffer(
            "lines of short waves",
            u64::from(SIZE) * 2 * ACTIVE as u64 * 8,
            wgpu::BufferUsages::STORAGE,
        );
        let types = [
            wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: false },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: FORMAT,
                view_dimension: wgpu::TextureViewDimension::D2,
            },
        ];
        let entries: Vec<_> = (0..)
            .zip(types)
            .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty,
                count: None,
            })
            .collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("short waves"),
            entries: &entries,
        });
        let first = level(&texture, 0);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("short waves"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: lines.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&first),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("short waves"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = gpu.shader("short waves", &[wgsl!("short.wgsl")]);
        let [fill_lines, add_waves] = ["fill_lines", "add_waves"].map(|entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        });
        Self {
            view: texture.create_view(&Default::default()),
            uniform,
            group,
            fill_lines,
            add_waves,
            smaller: Smaller::new(gpu, &texture),
        }
    }

    /// Computes the slopes at a moment. `wind` is its direction.
    pub fn run(
        &self,
        gpu: &Gpu,
        pass: &mut wgpu::ComputePass<'_>,
        (waves, wind, moment): (&Waves, Vec2, Moment),
    ) {
        let mut short = Short {
            waves: [ShortWave::default(); ACTIVE],
            count: 0,
            padding: [0; 3],
        };
        let corner = Position {
            sector: Sector::ORIGIN,
            local: Vec3::new(-0.5, 0.0, -0.5) * SECTOR_SIZE,
        };
        for wave in waves.list() {
            let number = Vec2::from(wave.number());
            if !is_short(number) {
                continue;
            }
            // Along the wind and across it.
            let turned = Vec2::new(number.dot(wind), number.dot(wind.perp()));
            let aside = turned / number.length() * (waves.aside() * wave.height);
            short.waves[short.count as usize] = ShortWave {
                times: (number * (SECTOR_SIZE / std::f32::consts::TAU))
                    .round()
                    .to_array(),
                turn: part_of_turn(wave.turn(corner, moment)),
                padding: 0.0,
                slope: (turned * wave.height).to_array(),
                squeeze: (aside * turned).to_array(),
            };
            short.count += 1;
        }
        gpu.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&short));
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_pipeline(&self.fill_lines);
        pass.dispatch_workgroups(SIZE * 2 / 64, 1, 1);
        pass.set_pipeline(&self.add_waves);
        pass.dispatch_workgroups(SIZE / 8, SIZE / 2 / 8, 1);
        self.smaller.run(pass);
    }
}

/// Whether a wave with this number is in [`ShortSlopes`].
pub fn is_short(number: Vec2) -> bool {
    // Half a metre more, because lengths are rounded to whole waves per sector.
    std::f32::consts::TAU / number.length() < SHORT + 0.5
}

/// From parts of 2³² to parts of a turn.
pub fn part_of_turn(turn: u32) -> f32 {
    (f64::from(turn) / 4_294_967_296.0) as f32
}
