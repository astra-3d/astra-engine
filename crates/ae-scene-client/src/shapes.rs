//! The meshes of simple forms, each about one metre large.

use std::f32::consts::{PI, TAU};

use ae_render::{MaterialId, Mesh, Primitive, Vertex};
use ae_world::glam::Vec3;

/// Pieces around the upright axis.
const AROUND: u16 = 48;

/// A corner of an outline that is turned around the upright axis.
struct Ring {
    radius: f32,
    height: f32,
    /// How the surface faces: away from the axis, and up.
    normal: [f32; 2],
}

fn ring(radius: f32, height: f32, normal: [f32; 2]) -> Ring {
    Ring {
        radius,
        height,
        normal,
    }
}

/// Turns outlines around the upright axis. Each goes from the bottom to the top, and between
/// two of them the surface has an edge.
fn turned(outlines: &[Vec<Ring>], material: MaterialId) -> Mesh {
    let mut mesh = Mesh::default();
    let mut indices: Vec<u32> = Vec::new();
    for outline in outlines {
        let first = mesh.vertices.len() as u32;
        for (row, ring) in outline.iter().enumerate() {
            for i in 0..=AROUND {
                let share = f32::from(i) / f32::from(AROUND);
                let (sin, cos) = (share * TAU).sin_cos();
                let [out, up] = ring.normal;
                mesh.vertices.push(Vertex {
                    position: [sin * ring.radius, ring.height, cos * ring.radius],
                    normal: Vec3::new(sin * out, up, cos * out).normalize().into(),
                    uv: [share, 1.0 - row as f32 / (outline.len() - 1) as f32],
                });
            }
        }
        let wide = u32::from(AROUND) + 1;
        for (row, pair) in outline.windows(2).enumerate() {
            for i in 0..u32::from(AROUND) {
                let low = first + row as u32 * wide + i;
                let high = low + wide;
                // At the axis one of the two triangles has no area.
                if pair[0].radius > 0.0 {
                    indices.extend([low, low + 1, high + 1]);
                }
                if pair[1].radius > 0.0 {
                    indices.extend([low, high + 1, high]);
                }
            }
        }
    }
    mesh.primitives.push(Primitive { indices, material });
    mesh
}

/// Part of a ball, from one angle above the middle to another.
fn arc(radius: f32, middle: f32, from: f32, to: f32, pieces: u16) -> Vec<Ring> {
    (0..=pieces)
        .map(|i| {
            let angle = from + (to - from) * f32::from(i) / f32::from(pieces);
            let (sin, cos) = angle.sin_cos();
            // Exactly 0 at the poles.
            let out = if cos < 1e-6 { 0.0 } else { cos };
            ring(out * radius, middle + sin * radius, [out, sin])
        })
        .collect()
}

fn bottom(radius: f32, height: f32) -> Vec<Ring> {
    let down = [0.0, -1.0];
    vec![ring(0.0, height, down), ring(radius, height, down)]
}

pub fn ball(material: MaterialId) -> Mesh {
    turned(&[arc(0.5, 0.0, -PI / 2.0, PI / 2.0, 24)], material)
}

pub fn capsule(material: MaterialId) -> Mesh {
    let mut outline = arc(0.5, -0.5, -PI / 2.0, 0.0, 12);
    outline.extend(arc(0.5, 0.5, 0.0, PI / 2.0, 12));
    turned(&[outline], material)
}

pub fn cylinder(material: MaterialId) -> Mesh {
    let side = vec![ring(0.5, -0.5, [1.0, 0.0]), ring(0.5, 0.5, [1.0, 0.0])];
    let top = vec![ring(0.5, 0.5, [0.0, 1.0]), ring(0.0, 0.5, [0.0, 1.0])];
    turned(&[bottom(0.5, -0.5), side, top], material)
}

pub fn cone(material: MaterialId) -> Mesh {
    let side = vec![ring(0.5, -0.5, [1.0, 0.5]), ring(0.0, 0.5, [1.0, 0.5])];
    turned(&[bottom(0.5, -0.5), side], material)
}

/// A square that is seen from above.
pub fn plane(material: MaterialId) -> Mesh {
    let corner = |x: f32, z: f32| Vertex {
        position: [x, 0.0, z],
        normal: [0.0, 1.0, 0.0],
        uv: [x + 0.5, z + 0.5],
    };
    Mesh {
        vertices: vec![
            corner(-0.5, 0.5),
            corner(0.5, 0.5),
            corner(0.5, -0.5),
            corner(-0.5, -0.5),
        ],
        primitives: vec![Primitive {
            indices: vec![0, 1, 2, 0, 2, 3],
            material,
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every triangle is seen from the side to which its normals point, and none is empty.
    #[test]
    fn surfaces_face_away_from_the_middle() {
        for make in [ball, capsule, cylinder, cone, plane] {
            let mesh = make(MaterialId::default());
            let triangles = mesh.primitives[0].indices.as_chunks::<3>().0;
            for corners in triangles {
                let [a, b, c] = corners.map(|i| mesh.vertices[i as usize]);
                let at = [a, b, c].map(|v| Vec3::from(v.position));
                let facing = (at[1] - at[0]).cross(at[2] - at[0]);
                assert!(facing.length() > 1e-7, "{at:?}");
                let normal: Vec3 = [a, b, c].map(|v| Vec3::from(v.normal)).iter().sum();
                assert!(facing.dot(normal) > 0.0, "{at:?}");
            }
        }
    }
}
