//! The pass for an eye that is under water, or half under it.

use ae_gem_water::{Bed, Moment, Waves, held};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{COLOR_FORMAT, SCENE_WGSL, View, wgpu, wgsl};

/// The most triangles that can lie on the glass of the camera. As in `under.wgsl`.
const MOST: usize = 12;
/// The distance between points of the grid at the camera. As in `select.rs`.
const SPACING: f32 = 0.5;
/// As in `layout.wgsl`.
const BEAT: f64 = 8.192;

/// Where the water cuts the picture, as `under.wgsl` reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Line {
    count: u32,
    depth: f32,
    padding: [f32; 2],
    triangles: [[f32; 4]; MOST * 3],
}

/// The water that is drawn around the camera.
pub struct Near {
    /// Whether any of the picture is under water.
    pub wet: bool,
    /// Whether the camera is so close that it can see the water from below.
    pub below: bool,
    pub line: Line,
}

impl Near {
    /// Looks at the triangles that `water.wgsl` draws around the camera of `view`.
    pub fn of(view: &View, waves: &Waves, bed: &Bed, moment: Moment) -> Self {
        let eye = view.position();
        let rays = view.rays();
        // The glass is this far from the eye, corners included.
        let corners = [Vec3::ZERO, rays.across, rays.down, rays.across + rays.down]
            .map(|way| (rays.corner + way) * rays.near);
        let reach = corners.iter().map(|c| c.length()).fold(0.0, f32::max);
        let mut line = Line {
            count: 0,
            depth: waves.level() - eye.local.y,
            padding: [0.0; 2],
            triangles: [[0.0; 4]; MOST * 3],
        };
        let highest = waves.significant_height() * 1.6 + 0.5;
        let calm = Self {
            wet: line.depth > 0.0,
            below: line.depth > 0.0,
            line,
        };
        if line.depth.abs() > highest + reach || !line.depth.is_finite() {
            return calm;
        }
        let point = |rest: Vec2| moved(waves, bed, eye, moment, rest);
        // The place at rest of the water that is now at the camera.
        let mut rest = Vec2::ZERO;
        for _ in 0..12 {
            let there = point(rest);
            rest -= Vec2::new(there.x, there.z);
        }
        // The grid stands still in the world.
        let eye_at = Vec2::new(eye.local.x, eye.local.z);
        let first = ((rest + eye_at) / SPACING).floor() - Vec2::ONE;
        let place =
            |x: usize, z: usize| point((first + Vec2::new(x as f32, z as f32)) * SPACING - eye_at);
        let points: [[Vec3; 4]; 4] = std::array::from_fn(|z| std::array::from_fn(|x| place(x, z)));
        let mut found: Vec<(f32, [Vec3; 3])> = Vec::with_capacity(18);
        for z in 0..3 {
            for x in 0..3 {
                let [a, b] = [points[z][x], points[z][x + 1]];
                let [c, d] = [points[z + 1][x], points[z + 1][x + 1]];
                for triangle in [[a, c, d], [a, d, b]] {
                    found.push((outside(triangle), triangle));
                }
            }
        }
        // Those around the glass, the closest first.
        found.retain(|(away, _)| *away <= reach);
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.truncate(MOST);
        let Some((_, [a, b, c])) = found.first() else {
            return calm;
        };
        let normal = (*b - *a).cross(*c - *a);
        line.depth = normal.dot(*a) / normal.y;
        let heights = || found.iter().flat_map(|(_, triangle)| triangle).map(|p| p.y);
        let highest = heights().fold(f32::MIN, f32::max);
        let lowest = heights().fold(f32::MAX, f32::min);
        if lowest > reach {
            // All of the glass is under water.
            return Self {
                wet: true,
                below: true,
                line,
            };
        }
        line.count = found.len() as u32;
        for (i, corner) in found.iter().flat_map(|(_, triangle)| triangle).enumerate() {
            line.triangles[i] = [corner.x, corner.y, corner.z, 0.0];
        }
        Self {
            wet: highest > -reach,
            // Crests around the camera may be higher than it.
            below: true,
            line,
        }
    }
}

impl Near {
    /// The same for water whose surface is nearly flat around the camera of `view`. That is
    /// `deep` metres under it.
    pub fn flat(view: &View, deep: f32, normal: Vec3) -> Self {
        let rays = view.rays();
        let corners = [Vec3::ZERO, rays.across, rays.down, rays.across + rays.down]
            .map(|way| (rays.corner + way) * rays.near);
        let reach = corners.iter().map(|c| c.length()).fold(0.0, f32::max) * 1.5;
        let mut line = Line {
            count: 0,
            depth: deep,
            padding: [0.0; 2],
            triangles: [[0.0; 4]; MOST * 3],
        };
        if deep.abs() <= reach {
            line.count = 1;
            let places = [[-50.0, -50.0], [-50.0, 100.0], [100.0, -50.0]];
            for (corner, [x, z]) in line.triangles.iter_mut().zip(places) {
                *corner = [x, deep - (normal.x * x + normal.z * z) / normal.y, z, 0.0];
            }
        }
        Self {
            wet: deep > -reach,
            // Crests around the camera may be higher than it.
            below: deep > -2.0,
            line,
        }
    }
}

/// How far the camera is outside of a triangle that is seen from above.
fn outside([a, b, c]: [Vec3; 3]) -> f32 {
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    let edge = |p: Vec3, q: Vec3| {
        let (p, q) = (flat(p), flat(q));
        let along = (q - p).normalize_or_zero();
        // Positive outside. Triangles go around the other way in x and z.
        along.perp_dot(-p)
    };
    edge(a, b).max(edge(b, c)).max(edge(c, a))
}

/// Where the water goes that is at `rest` without waves, both relative to `eye`. The vertex
/// shader does the same.
fn moved(waves: &Waves, bed: &Bed, eye: Position, moment: Moment, rest: Vec2) -> Vec3 {
    let mut place = Vec3::new(rest.x, 0.0, rest.y);
    let here = eye + place;
    let shallow = bed.shallow(here, waves.level());
    for wave in waves.list() {
        let number = Vec2::from(wave.number());
        let turn = crate::slopes::part_of_turn(wave.turn(eye, moment)) * std::f32::consts::TAU;
        let (sin, cos) = (number.dot(rest) + turn).sin_cos();
        let part = held(number.length(), shallow.calm, shallow.reach);
        place.y += wave.height * cos * part;
        let aside = number.normalize() * wave.height * waves.aside() * sin * part;
        place -= Vec3::new(aside.x, 0.0, aside.y);
    }
    place.y = place.y.max(-0.9 * shallow.calm) + wash(waves, bed, here, moment);
    place.y += waves.level() - eye.local.y;
    place
}

/// `wash` of `layout.wgsl`.
fn wash(waves: &Waves, bed: &Bed, place: Position, moment: Moment) -> f32 {
    let depth = bed.depth(place, waves.level());
    let smooth = |from: f32, to: f32| {
        let part = ((depth - from) / (to - from)).clamp(0.0, 1.0);
        part * part * (3.0 - 2.0 * part)
    };
    let zone = (1.0 - smooth(0.0, 1.2)) * smooth(-1.5, -0.5);
    if zone <= 0.0 {
        return 0.0;
    }
    let time = bed.shore(place).map_or(0.0, |shore| shore.time);
    let turn = (f64::from(time) + moment.seconds()) / BEAT * std::f64::consts::TAU;
    crate::draw::surf(waves) * 0.22 * zone * turn.cos() as f32
}

/// Draws it.
pub struct Under {
    uniform: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    take: wgpu::RenderPipeline,
    give: wgpu::RenderPipeline,
}

impl Under {
    pub fn new(gpu: &Gpu, groups: [&wgpu::BindGroupLayout; 2]) -> Self {
        let uniform = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("water line"),
            size: size_of::<Line>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("under water"),
                entries: &[
                    entry(0, depth_picture()),
                    entry(
                        1,
                        wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                    ),
                ],
            });
        let [shade, air, read] = ae_gem_atmosphere_client::AIR_WGSL;
        let module = gpu.shader(
            "under water",
            &[
                shade,
                air,
                read,
                SCENE_WGSL,
                wgsl!("layout.wgsl"),
                wgsl!("common.wgsl"),
                wgsl!("through.wgsl"),
                wgsl!("under.wgsl"),
            ],
        );
        let pipeline_layout = gpu
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("under water"),
                bind_group_layouts: &[Some(groups[0]), Some(groups[1]), Some(&layout)],
                immediate_size: 0,
            });
        let pipeline = |entry, source, target| {
            let color = wgpu::BlendComponent {
                src_factor: source,
                dst_factor: target,
                operation: wgpu::BlendOperation::Add,
            };
            // What is drawn stays drawn.
            let alpha = wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            };
            gpu.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&pipeline_layout),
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
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: COLOR_FORMAT,
                            blend: Some(wgpu::BlendState { color, alpha }),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
        };
        use wgpu::BlendFactor::{One, Src, Zero};
        Self {
            uniform,
            take: pipeline("take", Zero, Src),
            give: pipeline("give", One, One),
            layout,
        }
    }

    /// Draws into a pass that has the first two groups set.
    pub fn draw(
        &self,
        gpu: &Gpu,
        pass: &mut wgpu::RenderPass<'_>,
        depth: &wgpu::TextureView,
        line: &Line,
    ) {
        gpu.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(line));
        // The depth is another one after the window has changed its size.
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("under water"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.uniform.as_entire_binding(),
                },
            ],
        });
        pass.set_bind_group(2, &group, &[]);
        for pipeline in [&self.take, &self.give] {
            pass.set_pipeline(pipeline);
            pass.draw(0..3, 0..1);
        }
    }
}

pub fn depth_picture() -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Depth,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ae_gem_water::Sea;

    use super::*;

    fn near(above: f32, seconds: f32) -> (Near, f32) {
        let waves = Waves::of(&Sea {
            wind: [12.0, 9.0],
            ..Sea::default()
        });
        let moment = Moment::after(Duration::from_secs_f32(seconds));
        let sector = Sector::new(70_000, -3);
        let place = Vec3::new(-211.3, 0.0, 87.9);
        let water = waves.surface(Position::new(sector, place), moment).height;
        let place = Transform::at(place + Vec3::Y * (water + above));
        let size = [1280, 720];
        let view = View::new(
            &Camera::default(),
            (sector, &place),
            &Default::default(),
            size,
        );
        (Near::of(&view, &waves, &Bed::default(), moment), above)
    }

    /// The triangles around the camera are where the water is.
    #[test]
    fn the_line_is_where_the_water_is() {
        for i in 0..40 {
            let (near, above) = near((i % 5) as f32 * 0.02 - 0.04, i as f32 * 3.7);
            assert!(near.wet && near.below, "{i}");
            assert!(near.line.count > 0, "{i}");
            // Between points half a metre apart, waves of 8 m bend by up to a few centimetres.
            assert!(
                (near.line.depth + above).abs() < 0.03,
                "{i} {} {above}",
                near.line.depth
            );
        }
    }

    #[test]
    fn away_from_the_water_there_is_no_line() {
        for seconds in [0.0, 5.0, 11.0] {
            let (high, _) = near(3.0, seconds);
            assert!(!high.wet);
            let (deep, _) = near(-5.0, seconds);
            assert!(deep.wet && deep.below && deep.line.count == 0);
            assert!((deep.line.depth - 5.0).abs() < 0.03, "{}", deep.line.depth);
        }
    }
}
