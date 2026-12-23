//! Lines that show a collider in the editor.

use std::f32::consts::{PI, TAU};

use ae_gem_physics::Shape;
use astra_engine_client::prelude::*;

const ROUND: u8 = 48;

/// Part of a circle around a middle, from `a` over `b`.
fn arc(middle: Vec3, a: Vec3, b: Vec3, share: f32) -> Vec<Vec3> {
    let at = |i: u8| {
        let (sin, cos) = (f32::from(i) / f32::from(ROUND) * TAU * share).sin_cos();
        middle + a * cos + b * sin
    };
    (0..=ROUND).map(at).collect()
}

/// What an entity collides with. Nothing for triangles, as they are what is seen.
pub(crate) fn outline(world: &World, entity: Entity) -> Vec<Vec<Vec3>> {
    let scale = world
        .get::<Transform>(entity)
        .map_or(Vec3::ONE, |t| t.scale);
    let Some(collider) = crate::parts::seen(world, entity) else {
        return vec![];
    };
    let middle = collider.middle * scale;
    let scale = scale.abs();
    let around = scale.x.max(scale.z);
    let [x, y, z] = [Vec3::X, Vec3::Y, Vec3::Z];
    let ring = |y: f32, r: f32| arc(middle + Vec3::Y * y, x * r, z * r, 1.0);
    let sides = [x, z, -x, -z];
    match collider.shape {
        Shape::Box(size) => {
            let half = size * scale / 2.0;
            let corner = |a: f32, b: f32, c: f32| middle + half * Vec3::new(a, b, c);
            let face = |y| {
                let corners = [
                    (-1.0, -1.0),
                    (1.0, -1.0),
                    (1.0, 1.0),
                    (-1.0, 1.0),
                    (-1.0, -1.0),
                ];
                corners.map(|(x, z)| corner(x, y, z)).to_vec()
            };
            let edges = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
            let edges = edges.map(|(x, z)| vec![corner(x, -1.0, z), corner(x, 1.0, z)]);
            [face(-1.0), face(1.0)].into_iter().chain(edges).collect()
        }
        Shape::Ball(radius) => {
            let r = radius * scale.max_element();
            let rings = [(x, y), (y, z), (z, x)];
            rings.map(|(a, b)| arc(middle, a * r, b * r, 1.0)).to_vec()
        }
        Shape::Capsule { radius, height } => {
            let r = radius * around;
            let up = (height * scale.y / 2.0 - r).max(0.0);
            let side = |a: Vec3| {
                let mut line = arc(middle + y * up, a * r, y * r, PI / TAU);
                line.extend(arc(middle - y * up, -a * r, -y * r, PI / TAU));
                line.push(line[0]);
                line
            };
            vec![ring(up, r), ring(-up, r), side(x), side(z)]
        }
        Shape::Cylinder { radius, height } => {
            let (r, up) = (radius * around, height * scale.y / 2.0);
            let line = |a: Vec3| vec![middle + a * r - y * up, middle + a * r + y * up];
            let rings = [ring(-up, r), ring(up, r)];
            rings.into_iter().chain(sides.map(line)).collect()
        }
        Shape::Cone { radius, height } => {
            let (r, up) = (radius * around, height * scale.y / 2.0);
            let line = |a: Vec3| vec![middle + a * r - y * up, middle + y * up];
            [ring(-up, r)].into_iter().chain(sides.map(line)).collect()
        }
        Shape::Hull(_) | Shape::Mesh(_) | Shape::Ground(_) => vec![],
    }
}
