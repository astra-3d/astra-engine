//! Shadows that things cast in the light of the sun.
//!
//! The scene is drawn from the sun into a map of depth with four square levels around the camera.
//! Each goes 4.5 times as far as the one before it. Where they are does not depend on where the
//! camera looks, and their middles move by whole texels, so edges of shadows stand still.
//!
//! Only that part of a level is drawn whose shadows fall into the view, with a margin. If the
//! camera leaves it, it is drawn again at once. Otherwise the finest level is drawn in each frame
//! in which something moves, and the others take turns. A level remembers from where it was drawn,
//! so an old one is still in the right place.

use std::sync::{Mutex, PoisonError};

use ae_ecs::prelude::*;
use ae_world::glam::{DVec3, Mat4, Vec2, Vec3, Vec4};
use ae_world::{Position, SECTOR_SIZE};
use bytemuck::{Pod, Zeroable};

use crate::Gpu;

/// The struct `Shadows`, and `sun_shadow`, which reads the map.
pub const SHADOW_WGSL: crate::Wgsl = crate::wgsl!("shadow.wgsl");

/// How many levels there are.
pub(crate) const LEVELS: usize = 4;
/// How far each goes to each side, in metres.
const REACH: [f32; LEVELS] = [12.0, 54.0, 243.0, 1094.0];
/// How wide a texel is, in metres.
pub(crate) fn texel(level: usize) -> f32 {
    2.0 * REACH[level] / SIZE as f32
}

/// Texels along a side.
pub(crate) const SIZE: u32 = 2048;
/// The part of its reach in which a level is used, as in `shadow_inside`.
const USED: f32 = 0.88;
/// So much more than what is seen is drawn to each side, as a part of the reach.
const MARGIN: f32 = 0.15;
/// What casts a shadow can be this much further towards the sun, in metres.
const TALL: f32 = 600.0;

/// The shadows of the sun. All surfaces read them.
#[derive(Resource, Clone, Debug)]
pub struct SunShadow {
    /// Whether things cast shadows.
    pub is_on: bool,
    map: wgpu::TextureView,
    pub(crate) levels: [wgpu::TextureView; LEVELS],
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
}

/// `Shadows` in `shadow.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct ShadowUniform {
    levels: [Mat4; LEVELS],
    texels: [f32; LEVELS],
    count: u32,
    padding: [u32; 3],
}

/// How a level is seen from the sun, for a camera at one place.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Level {
    camera: Position,
    sun: Vec3,
    /// To the right and up in the map.
    axes: [Vec3; 2],
    /// The part of it that was drawn, in metres from the camera along these.
    drawn: [Vec2; 2],
    /// From places relative to that camera to the map, as a camera does it.
    pub view_projection: Mat4,
    /// Pointing inwards: left, right, bottom, top, and the end behind everything.
    pub planes: [Vec4; 5],
}

impl Level {
    fn new(i: usize, camera: Position, sun: Vec3, corners: &[Vec3; 4]) -> Self {
        let reach = REACH[i];
        let side = if sun.y.abs() > 0.999 {
            Vec3::X
        } else {
            Vec3::Y
        };
        let right = side.cross(sun).normalize();
        let up = sun.cross(right);
        // The middle is on a grid that is fixed in the world.
        let sector = DVec3::new(f64::from(camera.sector.x), 0.0, f64::from(camera.sector.z));
        let place = sector * f64::from(SECTOR_SIZE) + camera.local.as_dvec3();
        let texel = f64::from(2.0 * reach / SIZE as f32);
        let to_grid = |way: Vec3| {
            let along = way.as_dvec3().dot(place);
            ((along / texel).round() * texel - along) as f32
        };
        let (x, y) = (to_grid(right), to_grid(up));
        let axes = [right, up];
        let [low, high] = seen(corners, axes, reach * USED);
        let more = Vec2::splat(reach * MARGIN);
        let drawn = [low - more, high + more];
        let deep = reach + TALL;
        let row = |way: Vec3, middle: f32, reach: f32| (way / reach).extend(-middle / reach);
        let [x, y] = [row(right, x, reach), row(up, y, reach)];
        let z = (sun / (2.0 * deep)).extend(0.5);
        let view_projection = Mat4::from_cols(x, y, z, Vec4::W).transpose();
        let [low, high] = drawn;
        let planes = [
            right.extend(-low.x),
            (-right).extend(high.x),
            up.extend(-low.y),
            (-up).extend(high.y),
            z / z.truncate().length(),
        ];
        Self {
            camera,
            sun,
            axes,
            drawn,
            view_projection,
            planes,
        }
    }

    /// Whether all is in it that a camera sees which is so far away from the one it was made for.
    fn has(&self, way: Vec3, corners: &[Vec3; 4], reach: f32) -> bool {
        let way = Vec2::new(way.dot(self.axes[0]), way.dot(self.axes[1]));
        let [low, high] = seen(corners, self.axes, reach * USED).map(|at| at + way);
        // The map ends before the margin does.
        let [first, last] = self.drawn;
        let edge = Vec2::splat(reach * 0.99);
        low.cmpge(first.max(-edge)).all() && high.cmple(last.min(edge)).all()
    }

    /// The same for places relative to another camera, and with x and y from 0 to 1.
    fn on_map(&self, camera: Position) -> Mat4 {
        let way = camera.sector.way_from(self.camera.sector) + camera.local - self.camera.local;
        let half = Mat4::from_translation(Vec3::new(0.5, 0.5, 0.0))
            * Mat4::from_scale(Vec3::new(0.5, -0.5, 1.0));
        half * self.view_projection * Mat4::from_translation(way)
    }
}

/// The box around what a camera sees of a level, in metres from the camera along two axes.
/// `corners` are the ways through the corners of the picture, one after the other.
fn seen(corners: &[Vec3; 4], [right, up]: [Vec3; 2], reach: f32) -> [Vec2; 2] {
    let ways = corners.map(|way| Vec2::new(way.dot(right), way.dot(up)));
    let mut shape = vec![
        Vec2::new(-reach, -reach),
        Vec2::new(reach, -reach),
        Vec2::new(reach, reach),
        Vec2::new(-reach, reach),
    ];
    // From the sun, what is seen is a wedge between two of the four, or all if the sun or its
    // opposite is in the picture.
    let side = |sign: f32| {
        let is_last = |a: &&Vec2| ways.iter().all(|b| a.perp_dot(*b) * sign >= 0.0);
        ways.iter().find(is_last)
    };
    let (Some(first), Some(last)) = (side(1.0), side(-1.0)) else {
        return [Vec2::splat(-reach), Vec2::splat(reach)];
    };
    for inwards in [first.perp(), -last.perp()] {
        let mut cut = Vec::with_capacity(6);
        for (i, a) in shape.iter().enumerate() {
            let b = shape[(i + 1) % shape.len()];
            let (from, to) = (a.dot(inwards), b.dot(inwards));
            if from >= 0.0 {
                cut.push(*a);
            }
            if (from >= 0.0) != (to >= 0.0) {
                cut.push(a.lerp(b, from / (from - to)));
            }
        }
        shape = cut;
    }
    // The camera itself is always in it.
    let all = shape.iter();
    all.fold([Vec2::ZERO; 2], |[low, high], at| {
        [low.min(*at), high.max(*at)]
    })
}

/// Which levels are there, and which come next.
#[derive(Debug, Default)]
pub(crate) struct Turns(Mutex<State>);

#[derive(Debug, Default)]
struct State {
    made: [Option<Level>; LEVELS],
    /// How often anything had changed when each was drawn.
    changes: [u64; LEVELS],
    frame: usize,
}

impl Turns {
    /// The levels that have to be drawn in this frame. `changes` counts what has changed in the
    /// scene. With `all`, none of them waits for its turn.
    pub fn next(
        &self,
        (camera, corners): (Position, &[Vec3; 4]),
        sun: Vec3,
        changes: u64,
        all: bool,
    ) -> Vec<(usize, Level)> {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.frame += 1;
        let turn = [1, 2, 1, 3][state.frame % 4];
        let mut next = Vec::new();
        let way = |made: &Level| {
            let way = camera.sector.way_from(made.camera.sector) + camera.local;
            way - made.camera.local
        };
        for (i, reach) in REACH.into_iter().enumerate() {
            let is_right = state.made[i].is_some_and(|made| {
                way(&made).length() <= reach * 0.02
                    && made.sun == sun
                    && state.changes[i] == changes
            });
            // Something is seen that is not in it.
            let is_short = state.made[i].is_none_or(|made| !made.has(way(&made), corners, reach));
            if !is_short && (is_right || !(all || i == 0 || i == turn)) {
                continue;
            }
            let level = Level::new(i, camera, sun, corners);
            state.made[i] = Some(level);
            state.changes[i] = changes;
            next.push((i, level));
        }
        next
    }

    /// Forgets all, for a scene without shadows.
    pub fn forget(&self) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.made = [None; LEVELS];
    }
}

impl SunShadow {
    pub(crate) fn new(gpu: &Gpu) -> Self {
        let texture = texture(gpu, SIZE, LEVELS as u32);
        let level = |i| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: i,
                array_layer_count: Some(1),
                ..Default::default()
            })
        };
        Self {
            is_on: true,
            levels: [0, 1, 2, 3].map(level),
            ..Self::around(gpu, &texture)
        }
    }

    /// One that is never drawn into. It is bound while the map itself is drawn.
    pub(crate) fn nothing(gpu: &Gpu) -> Self {
        Self::around(gpu, &texture(gpu, 1, 2))
    }

    fn around(gpu: &Gpu, texture: &wgpu::Texture) -> Self {
        let map = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        Self {
            is_on: false,
            levels: [(); LEVELS].map(|()| map.clone()),
            map,
            sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("shadow"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                // Lit is what is at least as near to the sun as the map says.
                compare: Some(wgpu::CompareFunction::GreaterEqual),
                ..Default::default()
            }),
            uniform: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("shadow"),
                size: size_of::<ShadowUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }

    /// Tells the shaders where the levels are for a camera at this place.
    pub(crate) fn send(&self, gpu: &Gpu, turns: &Turns, camera: Position) {
        let state = turns.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut uniform = ShadowUniform::default();
        if state.made.iter().all(Option::is_some) {
            uniform.count = LEVELS as u32;
            for (i, made) in state.made.iter().flatten().enumerate() {
                uniform.levels[i] = made.on_map(camera);
                uniform.texels[i] = texel(i);
            }
        }
        gpu.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
    }

    /// The layouts of the map, its sampler and `Shadows`, for fragment shaders.
    pub fn layout(first: u32, visibility: wgpu::ShaderStages) -> [wgpu::BindGroupLayoutEntry; 3] {
        let entry = |i, ty| wgpu::BindGroupLayoutEntry {
            binding: first + i,
            visibility,
            ty,
            count: None,
        };
        [
            entry(
                0,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
            ),
            entry(
                1,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
            ),
            entry(
                2,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
        ]
    }

    /// What belongs into a group with the entries of [`layout`](Self::layout). It stays the same.
    pub fn entries(&self, first: u32) -> [wgpu::BindGroupEntry<'_>; 3] {
        let entry = |i, resource| wgpu::BindGroupEntry {
            binding: first + i,
            resource,
        };
        [
            entry(0, wgpu::BindingResource::TextureView(&self.map)),
            entry(1, wgpu::BindingResource::Sampler(&self.sampler)),
            entry(2, self.uniform.as_entire_binding()),
        ]
    }
}

fn texture(gpu: &Gpu, side: u32, layers: u32) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shadow"),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: layers,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

#[cfg(test)]
mod tests {
    use ae_world::Sector;

    use super::*;

    /// A picture twice as wide as high, along -Z.
    const AHEAD: [Vec3; 4] = [
        Vec3::new(-0.8, 0.4, -1.0),
        Vec3::new(0.8, 0.4, -1.0),
        Vec3::new(0.8, -0.4, -1.0),
        Vec3::new(-0.8, -0.4, -1.0),
    ];

    fn at(x: f32) -> Position {
        Position {
            sector: Sector::new(3, -2),
            local: Vec3::new(x, 5.0, 7.0),
        }
    }

    #[test]
    fn edges_stand_still_while_the_camera_moves() {
        let sun = Vec3::new(0.3, 0.8, -0.4).normalize();
        // The same place in the world, seen from two cameras.
        let texel = |x: f32| {
            let level = Level::new(1, at(x), sun, &AHEAD);
            let place = Vec3::new(20.0 - x, -4.0, 1.0);
            level.on_map(at(x)).transform_point3(place) * SIZE as f32
        };
        let (a, b) = (texel(1.0), texel(4.37));
        let moved = (b - a).truncate();
        assert!((moved - moved.round()).length() < 0.02, "{moved}");
        assert!((a.z - b.z).abs() < 5.0);
    }

    #[test]
    fn an_old_level_is_still_in_the_right_place() {
        let level = Level::new(0, at(1.0), Vec3::new(0.0, 0.6, 0.8), &AHEAD);
        let place = Vec3::new(2.0, -1.0, 3.0);
        let [old, new] = [0.0, 1.5].map(|x| {
            let map = level.on_map(at(1.0 + x));
            map.transform_point3(place - Vec3::X * x)
        });
        assert!(old.distance(new) < 1e-5);
        assert!(old.cmpgt(Vec3::ZERO).all() && old.cmplt(Vec3::ONE).all());
    }

    #[test]
    fn nothing_is_drawn_again_without_a_reason() {
        let turns = Turns::default();
        let next = |x: f32, corners: &[Vec3; 4], changes, all| {
            let seen = (at(x), corners);
            turns.next(seen, Vec3::Y, changes, all).len()
        };
        assert_eq!(next(0.0, &AHEAD, 0, false), LEVELS);
        assert_eq!(next(0.0, &AHEAD, 0, false), 0);
        // The finest one, and one of the others.
        assert_eq!(next(0.0, &AHEAD, 1, false), 2);
        assert_eq!(next(0.01, &AHEAD, 2, true), LEVELS);
        // A small step only matters for the finest one.
        assert_eq!(next(0.5, &AHEAD, 2, true), 1);
        // What was behind the camera is in none of them.
        assert_eq!(next(0.5, &AHEAD.map(|way| -way), 2, false), LEVELS);
    }

    #[test]
    fn all_that_is_seen_is_in_the_box() {
        for (x, y) in [
            (0.0, 0.0),
            (-0.4, 1.0),
            (0.2, 2.5),
            (-1.5, 4.0),
            (-0.9, 5.0),
        ] {
            let turn = Mat4::from_rotation_y(y) * Mat4::from_rotation_x(x);
            let corners = AHEAD.map(|way| turn.transform_vector3(way));
            for sun in [Vec3::new(0.3, 0.8, -0.4), Vec3::new(-0.9, 0.1, 0.2)] {
                let level = Level::new(1, at(0.0), sun.normalize(), &corners);
                assert!(level.has(Vec3::ZERO, &corners, REACH[1]));
                for i in 0..400_u16 {
                    let [a, b, far] = [7, 11, 13].map(|n| f32::from(i * n % 101) / 101.0);
                    let top = corners[0].lerp(corners[1], a);
                    let bottom = corners[3].lerp(corners[2], a);
                    let place = top.lerp(bottom, b) * far * 40.0;
                    let on_map = level.axes.map(|axis| axis.dot(place).abs());
                    if on_map.iter().all(|at| *at < REACH[1] * USED) {
                        let is_in = |p: &Vec4| p.dot(place.extend(1.0)) >= 0.0;
                        assert!(level.planes.iter().all(is_in), "{place} {x} {y} {sun}");
                    }
                }
            }
        }
    }
}
