//! An open boat that floats, leaves a wake, and carries a lantern.

use ae_gem_water_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{MaterialId, Primitive, Vertex};

/// Width, height and length in metres.
pub const SIZE: Vec3 = Vec3::new(2.4, 1.3, 7.0);
/// How deep it lies in the water.
const DRAUGHT: f32 = 0.45;

/// Half the width at a part of the length: 0 is the bow, 1 the stern.
fn half(along: f32) -> f32 {
    SIZE.x / 2.0 * (1.0 - (1.0 - along).powf(3.0)).powf(0.6) * (1.0 - 0.25 * along * along)
}

/// The rim goes up towards the bow.
fn rim(along: f32) -> f32 {
    SIZE.y - DRAUGHT + 0.35 * (1.0 - along).powi(2)
}

fn quad(mesh: &mut Mesh, corners: [Vec3; 4]) {
    let [a, b, c, d] = corners;
    let normal = (c - a).cross(d - b).normalize_or(Vec3::Y);
    let first = mesh.vertices.len() as u32;
    let vertices = corners.map(|corner| Vertex {
        position: corner.into(),
        normal: normal.into(),
        uv: [0.0; 2],
    });
    mesh.vertices.extend(vertices);
    let indices = [0, 1, 2, 0, 2, 3].map(|corner| first + corner);
    mesh.primitives[0].indices.extend(indices);
}

fn shape(material: MaterialId) -> Mesh {
    const PARTS: usize = 14;
    let mut mesh = Mesh {
        primitives: vec![Primitive {
            indices: Vec::new(),
            material,
        }],
        ..Mesh::default()
    };
    // From the keel up one side: how far out, and how high. The inside is a little smaller.
    let row = |i: usize, inner: f32| -> [Vec3; 4] {
        let along = i as f32 / PARTS as f32;
        let z = (along - 0.5) * (SIZE.z - inner);
        let wide = (half(along) - inner).max(0.0);
        let keel = -DRAUGHT + inner + 0.45 * (1.0 - along).powi(4);
        [
            Vec3::new(0.0, keel, z),
            Vec3::new(wide * 0.62, keel + 0.12, z),
            Vec3::new(wide * 0.93, 0.15, z),
            Vec3::new(wide, rim(along), z),
        ]
    };
    let mirror = |p: Vec3| p * Vec3::new(-1.0, 1.0, 1.0);
    let mut both = |[a, b, c, d]: [Vec3; 4]| {
        quad(&mut mesh, [a, b, c, d]);
        quad(&mut mesh, [d, c, b, a].map(mirror));
    };
    for i in 0..PARTS {
        let (outer, outer_next) = (row(i, 0.0), row(i + 1, 0.0));
        let (inner, inner_next) = (row(i, 0.09), row(i + 1, 0.09));
        for k in 0..3 {
            both([outer[k], outer[k + 1], outer_next[k + 1], outer_next[k]]);
            both([inner[k], inner_next[k], inner_next[k + 1], inner[k + 1]]);
        }
        both([outer[3], inner[3], inner_next[3], outer_next[3]]);
    }
    // The stern, from outside and inside, and two benches.
    for (inner, is_out) in [(0.0, true), (0.09, false)] {
        let end = row(PARTS, inner);
        for k in 0..3 {
            let mut corners = [end[k], end[k + 1], end[k + 1], end[k]];
            for corner in &mut corners[2..] {
                corner.x = -corner.x;
            }
            if !is_out {
                corners.reverse();
            }
            quad(&mut mesh, corners);
        }
    }
    for z in [-0.4, 1.7] {
        let wide = half(z / SIZE.z + 0.5) - 0.1;
        let at = |x: f32, z_off: f32| Vec3::new(x * wide, 0.42, z + z_off);
        let [a, b, c, d] = [
            at(-1.0, 0.18),
            at(1.0, 0.18),
            at(1.0, -0.18),
            at(-1.0, -0.18),
        ];
        quad(&mut mesh, [a, b, c, d]);
        quad(&mut mesh, [d, c, b, a].map(|p| p - Vec3::Y * 0.05));
        let down = Vec3::Y * 0.05;
        quad(&mut mesh, [a - down, b - down, b, a]);
        quad(&mut mesh, [c - down, d - down, d, c]);
    }
    mesh
}

/// Puts a boat on the water, with its bow turned by `heading` radians.
pub fn launch(world: &mut World, place: Position, heading: f32, color: [f32; 3]) -> Entity {
    let mut scene = world.resource_mut::<Scene>();
    let [r, g, b] = color;
    let material = scene.add_material(Material {
        base_color: [r, g, b, 1.0],
        ..Material::default()
    });
    let mesh = scene.add_mesh(&shape(material)).expect("a small mesh");
    let outline = |side: f32| {
        (1..=8).map(move |i| {
            let along = i as f32 / 8.0;
            let z = (along - 0.5) * SIZE.z;
            Vec3::new(side * (half(along) - 0.03), rim(along) - 0.02, z)
        })
    };
    let bow = Vec3::new(0.0, rim(0.0) - 0.02, -SIZE.z / 2.0 + 0.05);
    let outline = std::iter::once(bow)
        .chain(outline(1.0))
        .chain(outline(-1.0).rev());
    let mut hull = Hull::block(SIZE, DRAUGHT).expect("it floats");
    // It glides forwards, and hardly to the side.
    hull.drag = Vec3::new(1.2, 1.2, 0.12);
    hull.damping = 0.12;
    world
        .spawn((
            place.sector,
            Transform {
                rotation: Quat::from_rotation_y(heading),
                ..Transform::at(place.local)
            },
            Smooth::default(),
            MeshInstance(mesh),
            hull,
            Wake {
                size: [SIZE.z, SIZE.x],
                bow: SIZE.z / 2.0,
                strength: 1.0,
            },
            KeepsWaterOut {
                outline: outline.collect(),
            },
        ))
        .id()
}
