//! What ships leave behind on the water, and hulls that keep it out.

use std::collections::VecDeque;

use astra_engine_client::prelude::*;
use astra_engine_client::render::{Smooth, wgpu, wgsl};

use crate::SeaTime;
use crate::slopes::{FORMAT, Smaller, level, picture};

/// Texels along a side of each picture.
const SIZE: u32 = 1024;
/// How many metres the pictures show along a side: one of what is near, and one of more.
pub const WIDE: [f32; 2] = [256.0, 1_024.0];
/// How long a wake can be seen, in seconds.
const LASTS: f32 = 45.0;
/// The most places that a ship remembers.
const MOST_PLACES: usize = 96;
/// The most points that are drawn in a frame. Ships that are further away go first.
const MOST_POINTS: usize = 24_576;

/// Leaves a wake on the water: for ships, boats, swimmers and all that moves through it.
///
/// It is only for the eye and does not move other ships.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Trail)]
pub struct Wake {
    /// The length and width of the part that is in the water, in metres.
    pub size: [f32; 2],
    /// Where the water parts, from the middle of the entity along its forward way.
    pub bow: f32,
    /// How strong the wake is. 1 is a ship with a full hull.
    pub strength: f32,
}

/// Where an entity with a [`Wake`] has been.
#[derive(Component, Clone, Debug, Default)]
pub struct Trail {
    places: VecDeque<Place>,
}

#[derive(Clone, Copy, Debug)]
struct Place {
    at: Position,
    /// In seconds of [`SeaTime`].
    time: f32,
    speed: f32,
}

/// Keeps water out of a boat that is open at the top.
///
/// The outline is the edge of the hull, as seen from above and relative to the entity. It must
/// not turn inwards. Water that is higher still comes over the edge.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct KeepsWaterOut {
    /// The corners of the edge, in order.
    pub outline: Vec<Vec3>,
}

/// Remembers where ships have been.
pub fn remember(
    time: Res<SeaTime>,
    frame: Res<FrameTime>,
    mut ships: Query<(&Sector, &Transform, Option<&Smooth>, &Wake, &mut Trail)>,
) {
    let now = time.0.as_secs_f32();
    for (&sector, &transform, smooth, wake, mut trail) in &mut ships {
        let place = (sector, transform);
        let (sector, transform) = smooth.map_or(place, |s| s.seen(place, frame.fraction));
        let bow = transform.rotation * Vec3::NEG_Z * wake.bow;
        let at = Position::new(sector, transform.translation) + bow;
        trail.go_on(at, now, wake.size[0]);
    }
}

impl Trail {
    fn go_on(&mut self, at: Position, now: f32, length: f32) {
        if !at.local.is_finite() {
            return;
        }
        let places = &mut self.places;
        // A clock that was set back, or a jump, begins a new wake.
        if let Some(last) = places.back() {
            let passed = now - last.time;
            let way = at - last.at;
            let way = Vec2::new(way.x, way.z).length();
            if passed < 0.0 || way > 60.0 + 60.0 * passed {
                places.clear();
            }
        }
        while places.front().is_some_and(|p| now - p.time > LASTS) {
            places.pop_front();
        }
        let way = |a: &Place| {
            let way = at - a.at;
            Vec2::new(way.x, way.z).length()
        };
        // The last place moves on with the ship until it is far enough from the one before.
        let apart = (length * 0.25).clamp(0.5, 8.0);
        let count = places.len();
        if count >= 2 && way(&places[count - 2]) < apart {
            places.pop_back();
        }
        let speed = places.back().map_or(0.0, |last| {
            let passed = now - last.time;
            if passed > 1e-4 {
                way(last) / passed
            } else {
                last.speed
            }
        });
        // Slowly, as places are close to each other.
        let speed = places
            .back()
            .map_or(speed, |last| last.speed + (speed - last.speed) * 0.35);
        if places.len() >= MOST_PLACES {
            places.pop_front();
        }
        places.push_back(Place {
            at,
            time: now,
            speed,
        });
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Point {
    place: [f32; 2],
    side: [f32; 2],
    behind: f32,
    age: f32,
    speed: f32,
    ship: [f32; 3],
}

/// The pictures of all wakes around the camera.
pub struct Wakes {
    pub views: [wgpu::TextureView; 2],
    targets: [wgpu::TextureView; 2],
    smaller: [Smaller; 2],
    pipeline: wgpu::RenderPipeline,
    maps: [wgpu::BindGroup; 2],
    points: [wgpu::Buffer; 2],
    lists: [Vec<Point>; 2],
    /// The middle of each picture, relative to the camera.
    pub middles: [Vec2; 2],
}

impl Wakes {
    pub fn new(gpu: &Gpu) -> Self {
        use wgpu::BufferUsages as Usage;
        let textures = ["near wakes", "far wakes"]
            .map(|label| picture(gpu, label, SIZE, wgpu::TextureUsages::RENDER_ATTACHMENT));
        let layout = crate::slopes::layout_for(
            gpu,
            wgpu::ShaderStages::VERTEX_FRAGMENT,
            &[crate::slopes::buffer_type(wgpu::BufferBindingType::Uniform)],
        );
        let maps = WIDE.map(|wide| {
            let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("wakes"),
                size: 16,
                usage: Usage::UNIFORM | Usage::COPY_DST,
                mapped_at_creation: false,
            });
            let map = [2.0 / wide, wide / SIZE as f32, 0.0, 0.0];
            gpu.queue.write_buffer(&buffer, 0, bytemuck::bytes_of(&map));
            crate::slopes::group(gpu, &layout, &[buffer.as_entire_binding()])
        });
        let points = [0, 1].map(|_| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("wakes"),
                size: (MOST_POINTS * size_of::<Point>()) as u64,
                usage: Usage::VERTEX | Usage::COPY_DST,
                mapped_at_creation: false,
            })
        });
        Self {
            views: [0, 1].map(|i| textures[i].create_view(&Default::default())),
            targets: [0, 1].map(|i| level(&textures[i], 0)),
            smaller: [0, 1].map(|i| Smaller::new(gpu, &textures[i])),
            pipeline: pipeline(gpu, &layout),
            maps,
            points,
            lists: Default::default(),
            middles: [Vec2::ZERO; 2],
        }
    }

    /// Lists the wakes around `eye`. Returns whether there are any.
    pub fn prepare(&mut self, world: &World, eye: Position) -> bool {
        self.lists.iter_mut().for_each(Vec::clear);
        let Some(mut ships) = world.try_query::<(&Wake, &Trail)>() else {
            return false;
        };
        // Texels stay where they are in the world, or the pictures would crawl.
        self.middles = WIDE.map(|wide| {
            let texel = wide / SIZE as f32;
            let at = Vec2::new(eye.local.x, eye.local.z);
            (at / texel).round() * texel - at
        });
        let mut found: Vec<(f32, &Wake, &Trail)> = ships
            .iter(world)
            .filter_map(|(wake, trail)| {
                let last = trail.places.back()?;
                let away = last.at - eye;
                let reach = LASTS * 20.0 + WIDE[1];
                (trail.places.len() > 1 && away.length() < reach).then_some((
                    away.length(),
                    wake,
                    trail,
                ))
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, wake, trail) in found {
            for (i, list) in self.lists.iter_mut().enumerate() {
                ribbon(list, wake, trail, eye, self.middles[i], WIDE[i] / 2.0);
            }
        }
        !self.lists[1].is_empty()
    }

    /// Draws the listed wakes into the pictures.
    pub fn run(&self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder) {
        for i in 0..2 {
            let list = &self.lists[i];
            gpu.queue
                .write_buffer(&self.points[i], 0, bytemuck::cast_slice(list));
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("wakes"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets[i],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.maps[i], &[]);
            pass.set_vertex_buffer(0, self.points[i].slice(..));
            pass.draw(0..list.len() as u32, 0..1);
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("wakes"),
            timestamp_writes: None,
        });
        for smaller in &self.smaller {
            smaller.run(&mut pass);
        }
    }
}

/// Adds the triangles of a wake that may be in a picture.
fn ribbon(
    list: &mut Vec<Point>,
    wake: &Wake,
    trail: &Trail,
    eye: Position,
    middle: Vec2,
    reach: f32,
) {
    let [length, width] = wake.size.map(|n| n.clamp(0.1, 2_000.0));
    let strength = wake.strength.clamp(0.0, 4.0);
    let ship = [width / 2.0, length, strength];
    let flat = |p: &Place| {
        let way = p.at - eye;
        Vec2::new(way.x, way.z) - middle
    };
    let places = &trail.places;
    let newest = places[places.len() - 1].time;
    let mut behind = 0.0;
    let mut last: Option<[Point; 3]> = None;
    for i in (0..places.len()).rev() {
        let here = flat(&places[i]);
        let after = flat(&places[(i + 1).min(places.len() - 1)]);
        let before = flat(&places[i.saturating_sub(1)]);
        behind += here.distance(after);
        let along = (after - before).normalize_or(Vec2::X);
        let side = Vec2::new(-along.y, along.x);
        let point = |side: Vec2| Point {
            place: here.to_array(),
            side: side.to_array(),
            behind,
            age: newest - places[i].time,
            speed: places[i].speed,
            ship,
        };
        let now = [point(side), point(Vec2::ZERO), point(-side)];
        if let Some(last) = last {
            let far = behind * 0.5 + width * 2.0 + 40.0;
            let near = here.abs().max_element() < reach + far;
            if near && list.len() + 12 <= MOST_POINTS {
                // The middle belongs to both halves, with the side of each.
                for (outer, sign) in [(0, side), (2, -side)] {
                    let core = |mut p: Point| {
                        p.side = [sign.x * 1e-3, sign.y * 1e-3];
                        p
                    };
                    let [a, b] = [last[outer], now[outer]];
                    let [c, d] = [core(last[1]), core(now[1])];
                    list.extend([a, c, b, b, c, d]);
                }
            }
        }
        last = Some(now);
    }
}

fn pipeline(gpu: &Gpu, layout: &wgpu::BindGroupLayout) -> wgpu::RenderPipeline {
    let module = gpu.shader("wakes", &[wgsl!("wake.wgsl")]);
    let layout = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("wakes"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
    let add = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("wakes"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Point>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x2, 1 => Float32x2, 2 => Float32, 3 => Float32, 4 => Float32,
                        5 => Float32x3
                    ],
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: Some(wgpu::BlendState {
                        color: add,
                        alpha: add,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trail_follows_its_ship_and_ends() {
        let mut trail = Trail::default();
        let start = Position::new(Sector::new(9_000, 4), Vec3::new(500.0, 0.0, 0.0));
        for i in 0..6_000 {
            let now = i as f32 / 60.0;
            trail.go_on(start + Vec3::X * (now * 8.0), now, 20.0);
        }
        let places = &trail.places;
        let way = places.back().unwrap().at - places.front().unwrap().at;
        assert!((330.0..365.0).contains(&way.x), "{way}");
        assert!(places.len() < MOST_PLACES);
        assert!(places.iter().skip(5).all(|p| (p.speed - 8.0).abs() < 0.2));
        // A jump leaves no line across the world.
        trail.go_on(start + Vec3::X * 50_000.0, 100.1, 20.0);
        assert_eq!(trail.places.len(), 1);
    }
}
