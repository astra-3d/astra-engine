//! The pass for an eye that is under water, or half under it.

use ae_gem_water::{Bed, Moment, Waves, held};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{COLOR_FORMAT, SCENE_WGSL, View, wgpu, wgsl};

use crate::WaterLook;
use crate::bottom::Bottom;
use crate::sand;
use crate::shafts::{Shafts, ways};
use crate::slopes::buffer_type;

/// The most triangles that can lie on the glass of the camera. As in `under.wgsl`.
const MOST: usize = 12;
/// In place of a number of triangles: there is a picture of heights. As in `under.wgsl`.
const PICTURE: u32 = 99;
/// How many small and large things float around the camera. As in `motes.wgsl`.
const MOTES: [u32; 2] = [8192, 1024];
/// The distance between points of the grid at the camera.
/// Water that flows has more, and `glass.rs` finds its line.
const SPACING: f32 = 2.0 * crate::select::SPACING as f32;

/// Where the water cuts the picture, as `under.wgsl` reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Line {
    count: u32,
    depth: f32,
    pub rest: f32,
    height: f32,
    gain: [f32; 3],
    shafts: f32,
    sun: [f32; 4],
    across: [[f32; 4]; 2],
    triangles: [[f32; 4]; MOST * 3],
}

impl Line {
    /// Without triangles, for an eye `deep` metres under the water at rest.
    fn new(deep: f32, eye: Position) -> Self {
        Self {
            count: 0,
            depth: deep,
            rest: deep,
            height: eye.local.y,
            gain: [1.0; 3],
            shafts: 0.0,
            sun: [0.0; 4],
            across: [[0.0; 4]; 2],
            triangles: [[0.0; 4]; MOST * 3],
        }
    }

    /// Takes the water from the picture of `glass.wgsl`. The eye is `deep` under it. `half` is
    /// half of what the picture shows, or nothing if all of the view is under water.
    pub fn see(&mut self, deep: f32, half: Option<f32>) {
        self.depth = deep;
        self.count = half.map_or(0, |_| PICTURE);
        self.across[0][3] = half.unwrap_or(1.0);
    }

    /// Whether the water may end somewhere in the view.
    pub fn is_cut(&self) -> bool {
        self.count > 0
    }

    /// Adds what the light of the sun needs.
    pub fn lit(mut self, look: &WaterLook, sun: &Sun) -> Self {
        let direction = sun.direction.normalize_or(Vec3::Y);
        let [way, first, second] = ways(direction);
        self.sun = way.extend(0.0).to_array();
        self.across = [first.extend(self.across[0][3]), second.extend(0.0)].map(|v| v.to_array());
        self.shafts = if has_shafts(look, direction) {
            look.shafts
        } else {
            0.0
        };
        let (gain, used) = gain(look, sun, self.rest);
        self.gain = gain.to_array();
        self.sun[3] = used;
        self
    }
}

/// Whether there are any shafts of light.
pub fn has_shafts(look: &WaterLook, sun: Vec3) -> bool {
    look.shafts > 0.0 && sun.y > 0.0
}

/// How much more an eye sees that has been `deep` metres under water for a while.
///
/// The picture is as bright as it should be for the land. Under water there is less light: some
/// stays outside when the sun is low, and the water takes some, mostly red. Eyes and cameras
/// get used to both, but not all the way.
///
/// The last number is how far the eye is used to it, from 0 to [`WaterLook::adapt`].
fn gain(look: &WaterLook, sun: &Sun, deep: f32) -> (Vec3, f32) {
    const EYE: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);
    // How much of a change in colour an eye gets used to.
    const COLOR: f32 = 0.6;
    let direction = sun.direction.normalize_or(Vec3::Y);
    let up = direction.y.max(0.0);
    let (color, ambient) = (Vec3::from(sun.color), Vec3::from(sun.ambient));
    // As in `mirrored` in `layout.wgsl`.
    let inside = 1.0 - (0.02 + 0.98 * (1.0 - up).powi(5));
    let kept = Vec3::from(look.absorb) * 1.15 + Vec3::from(look.scatter) * 0.06;
    let kept = (kept * -deep.max(0.0)).exp();
    let here = (color * (up * inside) + ambient * 0.93) * kept;
    let land = color * up.max(0.7) + ambient;
    let less = here.dot(EYE) / land.dot(EYE).max(1e-6);
    // It begins at the surface, so nothing jumps when the eye dives.
    let begun = (deep / 1.5).clamp(0.0, 1.0);
    let part = look.adapt.clamp(0.0, 1.0) * begun * begun * (3.0 - 2.0 * begun);
    let bright = less.clamp(1e-4, 1.0).powf(-part).min(60.0);
    let turned = kept / kept.dot(EYE).max(1e-9);
    let color = turned.max(Vec3::splat(1e-3)).map(|c| c.powf(-COLOR * part));
    (color * bright, part)
}

/// The water that is drawn around the camera.
pub struct Near {
    /// Whether any of the picture is under water.
    pub wet: bool,
    /// Whether the camera can see the water from below. Over the water, it meets its upper side
    /// first, wherever it looks.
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
        let mut line = Line::new(waves.level() - eye.local.y, eye);
        let highest = waves.significant_height() * 1.6 + waves.surf().highest() + 0.5;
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
        let wet = highest > -reach;
        Self {
            wet,
            below: wet,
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
        let mut line = Line::new(deep, view.position());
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
    let coast = bed.coast(here, waves.level());
    let sea = place.y.max(-0.9 * shallow.calm);
    let lifted = waves.surf().lift(&coast, here, moment, sea);
    let aside = coast.towards.normalize_or_zero() * lifted.aside;
    place += Vec3::new(aside.x, 0.0, aside.y);
    place.y = lifted.height + waves.level() - eye.local.y;
    place
}

/// Draws it.
pub struct Under {
    uniform: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    take: wgpu::RenderPipeline,
    give: wgpu::RenderPipeline,
    motes: wgpu::RenderPipeline,
    chances: wgpu::TextureView,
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
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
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
                    entry(
                        2,
                        wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D3,
                            multisampled: false,
                        },
                    ),
                    entry(
                        3,
                        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    ),
                    entry(
                        4,
                        buffer_type(wgpu::BufferBindingType::Storage { read_only: true }),
                    ),
                    entry(
                        5,
                        wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Uint,
                            view_dimension: wgpu::TextureViewDimension::D2Array,
                            multisampled: false,
                        },
                    ),
                    entry(
                        6,
                        wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                    ),
                    entry(
                        7,
                        wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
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
                wgsl!("layers.wgsl"),
                wgsl!("through.wgsl"),
                wgsl!("deep.wgsl"),
                wgsl!("sand.wgsl"),
                wgsl!("under.wgsl"),
                wgsl!("motes.wgsl"),
            ],
        );
        let pipeline_layout = gpu
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("under water"),
                bind_group_layouts: &[Some(groups[0]), Some(groups[1]), Some(&layout)],
                immediate_size: 0,
            });
        let pipeline = |vertex, entry, source, target| {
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
                        entry_point: Some(vertex),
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
            take: pipeline("vertex", "take", Zero, Src),
            give: pipeline("vertex", "give", One, One),
            motes: pipeline("mote", "mote_light", One, One),
            layout,
            chances: sand::picture(gpu),
        }
    }

    /// Draws into a pass that has the first two groups set.
    pub fn draw(
        &self,
        gpu: &Gpu,
        pass: &mut wgpu::RenderPass<'_>,
        (depth, shafts, bottom, glass): (&wgpu::TextureView, &Shafts, &Bottom, &wgpu::TextureView),
        line: &Line,
        motes: f32,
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
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&shafts.view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&shafts.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: bottom.table.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&bottom.view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&self.chances),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(glass),
                },
            ],
        });
        pass.set_bind_group(2, &group, &[]);
        for pipeline in [&self.take, &self.give] {
            pass.set_pipeline(pipeline);
            pass.draw(0..3, 0..1);
        }
        let [small, large] = MOTES.map(|many| (many as f32 * motes.clamp(0.0, 1.0)) as u32);
        pass.set_pipeline(&self.motes);
        for many in [0..small, MOTES[0]..MOTES[0] + large] {
            if !many.is_empty() {
                pass.draw(0..6, many);
            }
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
