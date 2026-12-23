//! Lakes and rivers: their triangles on the GPU, and which of them are in the picture.

use std::collections::BTreeMap;
use std::ops::Range;
use std::thread::JoinHandle;

use ae_gem_water::{Bed, Bodies, Body, Kind, Moment, WaterMesh, Waters, Waves};
use astra_engine_client::ecs::change_detection::Tick;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{View, wgpu};

/// Triangles are left out in pieces of this size, in metres.
const PIECE: f32 = 256.0;
/// Lakes with more square metres than this are cut up on a thread of their own, and appear
/// when that is done.
const LARGE: f32 = 300_000.0;
/// The most lakes and rivers in a picture.
pub const MOST: usize = 255;

/// The numbers of a point, as `lakes.wgsl` reads them.
const POINT: usize = 13;

pub const POINTS: wgpu::VertexBufferLayout<'_> = wgpu::VertexBufferLayout {
    array_stride: (POINT * 4) as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32x4, 2 => Float32x4, 3 => Float32x2
    ],
};

pub const MIDDLES: wgpu::VertexBufferLayout<'_> = wgpu::VertexBufferLayout {
    array_stride: 12,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![4 => Float32x3],
};

/// Triangles that lie close together.
#[derive(Clone, Debug, PartialEq)]
struct Piece {
    middle: Vec3,
    radius: f32,
    indices: Range<u32>,
}

/// A mesh as the GPU wants it.
#[derive(Debug)]
struct Cut {
    sector: Sector,
    points: Vec<[f32; POINT]>,
    indices: Vec<u32>,
    pieces: Vec<Piece>,
}

/// Sorts a mesh into pieces, and adds how its points go up.
fn cut(mesh: &WaterMesh) -> Cut {
    let mut normals = vec![Vec3::ZERO; mesh.points.len()];
    let mut sorted: BTreeMap<[i32; 2], Vec<[u32; 3]>> = BTreeMap::new();
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|i| mesh.points[i as usize].place);
        let normal = (b - a).cross(c - a);
        for i in triangle {
            normals[*i as usize] += normal;
        }
        let middle = (a + b + c) / 3.0;
        let cell = [middle.x, middle.z].map(|v| (v / PIECE).floor() as i32);
        sorted.entry(cell).or_default().push(*triangle);
    }
    let points = mesh.points.iter().zip(&normals).map(|(p, normal)| {
        let slope = if normal.y > 0.0 {
            -Vec2::new(normal.x, normal.z) / normal.y
        } else {
            Vec2::ZERO
        };
        [
            p.place.x, p.place.y, p.place.z, p.depth, p.calm, p.reach, p.spacing, p.flow.x,
            p.flow.y, p.white, p.share, slope.x, slope.y,
        ]
    });
    let points = points.collect();
    let mut indices: Vec<u32> = Vec::with_capacity(mesh.triangles.len() * 3);
    let mut pieces = Vec::new();
    for triangles in sorted.values() {
        let first = indices.len() as u32;
        indices.extend(triangles.iter().flatten());
        let places = || {
            let numbers = triangles.iter().flatten();
            numbers.map(|i| mesh.points[*i as usize].place)
        };
        let low = places().fold(Vec3::INFINITY, Vec3::min);
        let high = places().fold(Vec3::NEG_INFINITY, Vec3::max);
        pieces.push(Piece {
            middle: (low + high) / 2.0,
            radius: low.distance(high) / 2.0,
            indices: first..indices.len() as u32,
        });
    }
    Cut {
        sector: mesh.sector,
        points,
        indices,
        pieces,
    }
}

/// A mesh on the GPU.
struct Ready {
    sector: Sector,
    points: wgpu::Buffer,
    indices: wgpu::Buffer,
    pieces: Vec<Piece>,
}

impl Ready {
    fn new(gpu: &Gpu, cut: Cut) -> Option<Self> {
        if cut.indices.is_empty() {
            return None;
        }
        let filled = |label, bytes: &[u8], usage| {
            let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes.len() as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            gpu.queue.write_buffer(&buffer, 0, bytes);
            buffer
        };
        Some(Self {
            sector: cut.sector,
            points: filled(
                "lake points",
                bytemuck::cast_slice(&cut.points),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: filled(
                "lake indices",
                bytemuck::cast_slice(&cut.indices),
                wgpu::BufferUsages::INDEX,
            ),
            pieces: cut.pieces,
        })
    }
}

struct Known {
    name: Entity,
    body: Body,
    ready: Option<Ready>,
    /// A thread that works on it.
    coming: Option<JoinHandle<Cut>>,
}

/// A lake or a river in this picture.
pub struct Shown {
    pub name: Entity,
    is_river: bool,
    known: usize,
    pieces: Vec<Range<u32>>,
}

/// All lakes and rivers.
pub struct Lakes {
    known: Vec<Known>,
    /// What the meshes were made from: when bodies and the bed were last changed, and the
    /// level of the sea.
    made: Option<(Tick, Tick, f32)>,
    /// Those in the picture, lakes first. Rivers lie over the water that they flow into.
    pub shown: Vec<Shown>,
    middles: wgpu::Buffer,
}

impl Lakes {
    pub fn new(gpu: &Gpu) -> Self {
        Self {
            known: Vec::new(),
            made: None,
            shown: Vec::new(),
            middles: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lake middles"),
                size: (MOST * 12) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }

    /// Follows [`Bodies`], and finds out what the camera sees.
    pub fn prepare(&mut self, world: &World, gpu: &Gpu, view: &View) {
        let bodies = world.resource_ref::<Bodies>();
        let bed = world.resource_ref::<Bed>();
        let waves = world.resource::<Waves>();
        let now = (bodies.last_changed(), bed.last_changed(), waves.level());
        if self.made != Some(now) {
            self.made = Some(now);
            self.follow(gpu, waves, &bed, &bodies);
        }
        for known in &mut self.known {
            if known.coming.as_ref().is_some_and(JoinHandle::is_finished)
                && let Some(Ok(cut)) = known.coming.take().map(JoinHandle::join)
            {
                known.ready = Ready::new(gpu, cut);
            }
        }
        let eye = view.position();
        let high = waves.significant_height() * 2.0;
        self.shown.clear();
        for (i, known) in self.known.iter().enumerate() {
            let Some(ready) = &known.ready else { continue };
            let mut pieces: Vec<Range<u32>> = Vec::new();
            for piece in &ready.pieces {
                if !view.sees(ready.sector, piece.middle, piece.radius + high) {
                    continue;
                }
                match pieces.last_mut() {
                    Some(last) if last.end == piece.indices.start => last.end = piece.indices.end,
                    _ => pieces.push(piece.indices.clone()),
                }
            }
            if !pieces.is_empty() && self.shown.len() < MOST {
                self.shown.push(Shown {
                    name: known.name,
                    is_river: matches!(known.body, Body::River(_)),
                    known: i,
                    pieces,
                });
            }
        }
        self.shown.sort_by_key(|shown| shown.is_river);
        let middle = |shown: &Shown| {
            let ready = self.known[shown.known].ready.as_ref();
            let sector = ready.expect("only those are shown").sector;
            (Position::new(sector, Vec3::ZERO) - eye).to_array()
        };
        let middles: Vec<[f32; 3]> = self.shown.iter().map(middle).collect();
        if !middles.is_empty() {
            let bytes = bytemuck::cast_slice(&middles);
            gpu.queue.write_buffer(&self.middles, 0, bytes);
        }
    }

    fn follow(&mut self, gpu: &Gpu, waves: &Waves, bed: &Bed, bodies: &Bodies) {
        let mut before = std::mem::take(&mut self.known);
        for (name, body) in bodies.iter() {
            let old = before.iter().position(|known| known.name == name);
            let old = old.map(|i| before.swap_remove(i));
            let (ready, coming) = match body {
                // A lake is as it is. A river depends on what it flows into.
                Body::Lake(lake) => match old {
                    Some(old) if old.body == *body => (old.ready, old.coming),
                    _ if lake.area() > LARGE => {
                        let lake = lake.clone();
                        let work = move || cut(&lake.mesh(lake.detail()));
                        (None, Some(std::thread::spawn(work)))
                    }
                    _ => (Ready::new(gpu, cut(&lake.mesh(lake.detail()))), None),
                },
                Body::River(river) => {
                    let waters = Waters { waves, bed, bodies };
                    (Ready::new(gpu, cut(&waters.river_mesh(river))), None)
                }
            };
            self.known.push(Known {
                name,
                body: body.clone(),
                ready,
                coming,
            });
        }
    }

    /// Draws the lakes or the rivers in the picture. `set` gets the pass and the number of each before it is
    /// drawn.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        is_river: bool,
        mut set: impl FnMut(&mut wgpu::RenderPass<'_>, usize),
    ) {
        for (i, shown) in self.shown.iter().enumerate() {
            if shown.is_river != is_river {
                continue;
            }
            let Some(ready) = &self.known[shown.known].ready else {
                continue;
            };
            set(pass, i);
            pass.set_vertex_buffer(0, ready.points.slice(..));
            pass.set_vertex_buffer(1, self.middles.slice(..));
            pass.set_index_buffer(ready.indices.slice(..), wgpu::IndexFormat::Uint32);
            for piece in &shown.pieces {
                pass.draw_indexed(piece.clone(), 0, i as u32..i as u32 + 1);
            }
        }
    }
}

/// The lake or river that the camera is over or in: its name, how deep the camera is in it, and
/// which way is up from its surface.
pub fn around(world: &World, eye: Position, moment: Moment) -> Option<(Entity, f32, Vec3)> {
    let waters = Waters {
        waves: world.resource::<Waves>(),
        bed: world.resource::<Bed>(),
        bodies: world.resource::<Bodies>(),
    };
    let water = waters.at(eye, moment)?;
    match water.kind {
        Kind::Sea => None,
        Kind::Lake(name) | Kind::River(name) => {
            // Not from below its ground.
            let deep = water.height - eye.local.y;
            (deep < water.depth + 2.0).then_some((name, deep, water.normal))
        }
    }
}

#[cfg(test)]
mod tests {
    use ae_gem_water::{Lake, LakeShape};

    use super::*;

    #[test]
    fn pieces_have_all_triangles() {
        let corners = [[-700.0, -400.0], [650.0, -500.0], [800.0, 600.0]];
        let shape = LakeShape {
            outline: corners.map(Vec2::from).to_vec(),
            level: 40.0,
            ..LakeShape::default()
        };
        let lake = Lake::new(Sector::new(3, -7), shape).unwrap();
        let mesh = lake.mesh(lake.detail());
        let cut = cut(&mesh);
        assert!(cut.pieces.len() > 5);
        assert_eq!(cut.indices.len(), mesh.triangles.len() * 3);
        let mut end = 0;
        for piece in &cut.pieces {
            assert_eq!(piece.indices.start, end);
            end = piece.indices.end;
            for i in piece.indices.clone() {
                let [x, y, z, ..] = cut.points[cut.indices[i as usize] as usize];
                let away = Vec3::new(x, y, z).distance(piece.middle);
                assert!(away <= piece.radius + 0.01, "{away} {}", piece.radius);
            }
        }
        assert_eq!(end as usize, cut.indices.len());
        // It is level.
        assert!(cut.points.iter().all(|p| p[11] == 0.0 && p[12] == 0.0));
    }
}
