//! Computes pictures of the slopes of waves, which the light needs.

use std::cell::Cell;

use ae_gem_water::{ACTIVE, Moment, SHORT, Sea, Waves};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{wgpu, wgsl};
use astra_engine_client::world::SECTOR_SIZE;

/// As in `short.wgsl`.
const SIZE: u32 = 512;
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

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
pub struct Smaller {
    pipeline: wgpu::ComputePipeline,
    steps: Vec<(wgpu::BindGroup, u32)>,
}

pub fn compute(
    gpu: &Gpu,
    module: &wgpu::ShaderModule,
    layout: Option<&wgpu::BindGroupLayout>,
    entry: &str,
) -> wgpu::ComputePipeline {
    let layout = layout.map(|layout| {
        gpu.device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(entry),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            })
    });
    gpu.device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entry),
            layout: layout.as_ref(),
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: None,
        })
}

pub fn buffer_type(ty: wgpu::BufferBindingType) -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

/// A picture that a shader writes.
fn written() -> wgpu::BindingType {
    wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format: FORMAT,
        view_dimension: wgpu::TextureViewDimension::D2,
    }
}

pub fn layout(gpu: &Gpu, types: &[wgpu::BindingType]) -> wgpu::BindGroupLayout {
    layout_for(gpu, wgpu::ShaderStages::COMPUTE, types)
}

pub fn layout_for(
    gpu: &Gpu,
    visibility: wgpu::ShaderStages,
    types: &[wgpu::BindingType],
) -> wgpu::BindGroupLayout {
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, &ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        })
        .collect();
    gpu.device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("slopes"),
            entries: &entries,
        })
}

pub fn group(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    resources: &[wgpu::BindingResource<'_>],
) -> wgpu::BindGroup {
    let entries: Vec<_> = (0..)
        .zip(resources)
        .map(|(binding, resource)| wgpu::BindGroupEntry {
            binding,
            resource: resource.clone(),
        })
        .collect();
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("slopes"),
        layout,
        entries: &entries,
    })
}

/// A square picture with all its smaller levels.
pub fn picture(gpu: &Gpu, label: &str, size: u32, more: wgpu::TextureUsages) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: size.ilog2() + 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::STORAGE_BINDING
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | more,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

pub fn level(texture: &wgpu::Texture, level: u32) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        base_mip_level: level,
        mip_level_count: Some(1),
        ..Default::default()
    })
}

impl Smaller {
    pub fn new(gpu: &Gpu, texture: &wgpu::Texture) -> Self {
        let module = gpu.shader("smaller", &[wgsl!("smaller.wgsl")]);
        let pipeline = compute(gpu, &module, None, "halve");
        let levels = texture.mip_level_count();
        let steps = (1..levels)
            .step_by(4)
            .map(|number| {
                let views = [0, 1, 2, 3, 4].map(|i| {
                    if number + i <= levels {
                        return level(texture, number + i - 1);
                    }
                    let unused = gpu.device.create_texture(&wgpu::TextureDescriptor {
                        label: Some("no level"),
                        size: Default::default(),
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: FORMAT,
                        usage: wgpu::TextureUsages::STORAGE_BINDING,
                        view_formats: &[],
                        texture_binding_view_dimension: None,
                    });
                    unused.create_view(&Default::default())
                });
                let resources = views.each_ref().map(wgpu::BindingResource::TextureView);
                let group = group(gpu, &pipeline.get_bind_group_layout(0), &resources);
                (group, (texture.width() >> number).div_ceil(8))
            })
            .collect();
        Self { pipeline, steps }
    }

    pub fn run(&self, pass: &mut wgpu::ComputePass<'_>) {
        pass.set_pipeline(&self.pipeline);
        for (group, count) in &self.steps {
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(*count, *count, 1);
        }
    }

    /// The arguments of the steps, for [`Self::run_indirect`].
    pub fn arguments(&self) -> impl Iterator<Item = [u32; 3]> + '_ {
        self.steps.iter().map(|(_, count)| [*count, *count, 1])
    }

    /// Reads from `arguments` how much there is to do, from the byte `first` on.
    pub fn run_indirect(
        &self,
        pass: &mut wgpu::ComputePass<'_>,
        arguments: &wgpu::Buffer,
        first: u64,
    ) {
        pass.set_pipeline(&self.pipeline);
        for (i, (group, _)) in (0..).zip(&self.steps) {
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups_indirect(arguments, first + i * 12);
        }
    }
}

impl ShortSlopes {
    pub fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        let texture = picture(
            gpu,
            "slopes of short waves",
            SIZE,
            wgpu::TextureUsages::empty(),
        );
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
        let layout = layout(
            gpu,
            &[
                buffer_type(wgpu::BufferBindingType::Uniform),
                buffer_type(wgpu::BufferBindingType::Storage { read_only: false }),
                written(),
            ],
        );
        let first = level(&texture, 0);
        let group = group(
            gpu,
            &layout,
            &[
                uniform.as_entire_binding(),
                lines.as_entire_binding(),
                wgpu::BindingResource::TextureView(&first),
            ],
        );
        let module = gpu.shader("short waves", &[wgsl!("short.wgsl")]);
        let [fill_lines, add_waves] =
            ["fill_lines", "add_waves"].map(|entry| compute(gpu, &module, Some(&layout), entry));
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

/// As in `ripples.wgsl`.
const RIPPLE_SIZE: u32 = 256;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct RipplesUniform {
    wind: [f32; 2],
    peak: f32,
    strength: f32,
    moment: u32,
    wide: f32,
    longest: f32,
    shortest: f32,
    more: f32,
    unused: [f32; 7],
}

/// Which waves a picture of ripples has, all in metres.
#[derive(Clone, Copy, Debug)]
pub struct Band {
    /// The side of its square.
    pub wide: f32,
    longest: f32,
    shortest: f32,
    /// Each picture has waves of its own, or one would see the same twice.
    seed: u64,
}

/// Waves that one sees from a boat.
pub const RIPPLES: Band = Band {
    wide: 32.0,
    longest: 8.0,
    shortest: 0.28,
    seed: 0x9E37_79B9_7F4A_7C15,
};

/// Waves that one sees from close by.
pub const FINE: Band = Band {
    wide: 4.0,
    longest: 0.56,
    shortest: 0.035,
    seed: 0x1D8E_4E27_C47D_124F,
};

/// The slopes of waves shorter than 8 m, in a square that repeats. The colours are as in
/// [`ShortSlopes`].
pub struct Ripples {
    band: Band,
    pub view: wgpu::TextureView,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// The wind of the waves that are in the buffer.
    known: Cell<Option<[f32; 4]>>,
    follow_wind: wgpu::ComputePipeline,
    rows: wgpu::ComputePipeline,
    columns: wgpu::ComputePipeline,
    sharpen: wgpu::ComputePipeline,
    smaller: Smaller,
}

/// Numbers from a bell curve around 0 with a spread of 1. Always the same ones.
fn chances(count: usize, seed: u64) -> Vec<f32> {
    let mut state = seed;
    let mut even = || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut x = state;
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        // Never 0, because of the logarithm.
        (((x ^ (x >> 31)) >> 40) as f32 + 0.5) / 16_777_216.0
    };
    let pairs = (0..count / 2).flat_map(|_| {
        let far = (-2.0 * even().ln()).sqrt();
        let (sin, cos) = (even() * std::f32::consts::TAU).sin_cos();
        [far * cos, far * sin]
    });
    pairs.collect()
}

impl Ripples {
    pub fn new(gpu: &Gpu, band: Band) -> Self {
        use wgpu::BufferUsages as Usage;
        let texture = picture(
            gpu,
            "slopes of ripples",
            RIPPLE_SIZE,
            wgpu::TextureUsages::empty(),
        );
        let buffer = |label, size: usize, usage| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage,
                mapped_at_creation: false,
            })
        };
        let uniform = buffer(
            "ripples",
            size_of::<RipplesUniform>(),
            Usage::UNIFORM | Usage::COPY_DST,
        );
        let count = (RIPPLE_SIZE * RIPPLE_SIZE) as usize;
        let chance = buffer("chance", count * 8, Usage::STORAGE | Usage::COPY_DST);
        let numbers = chances(count * 2, band.seed);
        gpu.queue
            .write_buffer(&chance, 0, bytemuck::cast_slice(&numbers));
        let between = buffer("ripples in rows", count * 16, Usage::STORAGE);
        let waves = buffer("ripples of the wind", count * 16, Usage::STORAGE);
        let uniform_type = buffer_type(wgpu::BufferBindingType::Uniform);
        let storage = |read_only| buffer_type(wgpu::BufferBindingType::Storage { read_only });
        let layout = layout(
            gpu,
            &[
                uniform_type,
                storage(true),
                storage(false),
                written(),
                storage(false),
            ],
        );
        let first = level(&texture, 0);
        let group = group(
            gpu,
            &layout,
            &[
                uniform.as_entire_binding(),
                chance.as_entire_binding(),
                between.as_entire_binding(),
                wgpu::BindingResource::TextureView(&first),
                waves.as_entire_binding(),
            ],
        );
        let module = gpu.shader("ripples", &[wgsl!("ripples.wgsl")]);
        let [follow_wind, rows, columns, sharpen] = ["follow_wind", "rows", "columns", "sharpen"]
            .map(|entry| compute(gpu, &module, Some(&layout), entry));
        Self {
            band,
            view: texture.create_view(&Default::default()),
            uniform,
            group,
            known: Cell::new(None),
            follow_wind,
            rows,
            columns,
            sharpen,
            smaller: Smaller::new(gpu, &texture),
        }
    }

    /// Computes the slopes at a moment. `wind` is its direction.
    pub fn run(
        &self,
        gpu: &Gpu,
        pass: &mut wgpu::ComputePass<'_>,
        (sea, wind, moment): (&Sea, Vec2, Moment),
    ) {
        let spectrum = sea.spectrum();
        let uniform = RipplesUniform {
            wind: wind.to_array(),
            // Without wind there are none.
            peak: spectrum.map_or(1.0, |spectrum| spectrum.peak as f32),
            strength: spectrum.map_or(0.0, |spectrum| spectrum.strength as f32),
            moment: moment.0,
            wide: self.band.wide,
            longest: self.band.longest,
            shortest: self.band.shortest,
            more: spectrum.map_or(0.0, |spectrum| {
                more(
                    spectrum.peak,
                    spectrum.strength,
                    f64::from(Vec2::from(sea.wind).length().min(60.0)),
                )
            }) as f32,
            unused: [0.0; 7],
        };
        gpu.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        pass.set_bind_group(0, &self.group, &[]);
        let [x, z] = uniform.wind;
        let wind = Some([x, z, uniform.peak, uniform.strength]);
        if self.known.replace(wind) != wind {
            pass.set_pipeline(&self.follow_wind);
            pass.dispatch_workgroups(RIPPLE_SIZE / 8, RIPPLE_SIZE / 8, 1);
        }
        for pipeline in [&self.rows, &self.columns] {
            pass.set_pipeline(pipeline);
            pass.dispatch_workgroups(RIPPLE_SIZE, 1, 1);
        }
        pass.set_pipeline(&self.sharpen);
        pass.dispatch_workgroups(RIPPLE_SIZE / 8, RIPPLE_SIZE / 8, 1);
        self.smaller.run(pass);
    }
}

/// How much more energy the shortest ripples have than the formula for long waves gives them.
///
/// That formula leaves them the same in every wind. On real seas they grow with it: Cox and Munk
/// measured in 1954 how steep all waves together are. What is missing goes to the ripples, except
/// for a part that belongs to waves of less than a few centimetres.
fn more(peak: f64, strength: f64, speed: f64) -> f64 {
    let real = 0.85 * (0.003 + 0.00512 * speed);
    // Each time waves are 2.7 times shorter, they add half of the strength.
    let longest = std::f64::consts::TAU * 9.81 / (peak * peak);
    let there = 0.5 * strength * ((longest / f64::from(FINE.shortest)).ln() - 0.8).max(0.0);
    // Over as many of these steps is it added.
    let steps = 3.0;
    ((real - there) / (0.5 * strength * steps)).clamp(0.0, 4.0)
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

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// The slopes along the wind and across it, for all places of the square.
    fn ripples(gpu: &Gpu, sea: &Sea, seconds: f32) -> Vec<Vec2> {
        let ripples = Ripples::new(gpu, RIPPLES);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let mut pass = encoder.begin_compute_pass(&Default::default());
        let moment = Moment::after(Duration::from_secs_f32(seconds));
        let wind = Vec2::from(sea.wind).normalize();
        ripples.run(gpu, &mut pass, (sea, wind, moment));
        drop(pass);
        let row = RIPPLE_SIZE * 8;
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * RIPPLE_SIZE),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            ripples.view.texture().as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: RIPPLE_SIZE,
                height: RIPPLE_SIZE,
                depth_or_array_layers: 1,
            },
        );
        gpu.queue.submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |result| result.unwrap());
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let bytes = buffer.get_mapped_range(..).unwrap();
        let halves: Vec<f32> = bytes
            .as_chunks()
            .0
            .iter()
            .map(|b| half::f16::from_le_bytes(*b).to_f32())
            .collect();
        let texels = halves.as_chunks::<4>().0.iter();
        texels.map(|c| Vec2::new(c[0], c[1])).collect()
    }

    const SEA: Sea = Sea {
        wind: [8.0, 6.0],
        fetch: 200.0,
        level: 0.0,
        sharpness: 1.0,
    };

    /// The transform and the formulas in the shader, against a plain sum over all waves.
    #[test]
    fn ripples_are_as_steep_as_the_wind_makes_them() {
        let Some(gpu) = Gpu::for_test() else { return };
        let slopes = ripples(&gpu, &SEA, 100.0);
        let measured: Vec2 = slopes.iter().map(|s| *s * *s).sum::<Vec2>() / slopes.len() as f32;
        let spectrum = SEA.spectrum().unwrap();
        let step = std::f64::consts::TAU / 32.0;
        let mut wanted = [0.0_f64; 2];
        for i in -128..128 {
            for j in -128..128 {
                let [x, z] = [i, j].map(|n| f64::from(n) * step);
                let number = x.hypot(z);
                let size = std::f64::consts::TAU / number;
                if !(0.28..=8.0).contains(&size) {
                    continue;
                }
                let part = ((size - 0.28) / 0.28).clamp(0.0, 1.0);
                let part = part * part * (3.0 - 2.0 * part);
                let way = z.atan2(x);
                let energy = spectrum.energy(number) * spectrum.share(number, way);
                let short = ((4.0 / size).ln() / (4.0_f64 / 0.28).ln()).clamp(0.0, 1.0);
                let short = short * short * (3.0 - 2.0 * short);
                let more = more(
                    spectrum.peak,
                    spectrum.strength,
                    f64::from(Vec2::from(SEA.wind).length()),
                );
                let steep = energy * (1.0 + more * short) * step * step * part * part;
                let (sin, cos) = (way - spectrum.towards).sin_cos();
                wanted[0] += steep * cos * cos;
                wanted[1] += steep * sin * sin;
            }
        }
        for (measured, wanted) in measured.to_array().into_iter().zip(wanted) {
            // Chance decides how high single waves are.
            let ratio = f64::from(measured) / wanted;
            assert!((0.85..1.15).contains(&ratio), "{measured} {wanted}");
        }
    }

    #[test]
    fn ripples_run_with_the_wind() {
        let Some(gpu) = Gpu::for_test() else { return };
        let (before, after) = (ripples(&gpu, &SEA, 100.0), ripples(&gpu, &SEA, 100.25));
        // How well the later slopes fit to earlier ones that moved by (4, 3) texels, 0.6 m.
        let fits = |sign: i32| -> f32 {
            let side = RIPPLE_SIZE as i32;
            let place = |x: i32, z: i32| (z.rem_euclid(side) * side + x.rem_euclid(side)) as usize;
            let all = (0..side).flat_map(|z| (0..side).map(move |x| (x, z)));
            all.map(|(x, z)| after[place(x, z)].dot(before[place(x - 4 * sign, z - 3 * sign)]))
                .sum()
        };
        assert!(fits(1) > 2.0 * fits(-1).abs(), "{} {}", fits(1), fits(-1));
    }
}
