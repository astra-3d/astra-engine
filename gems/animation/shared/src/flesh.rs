//! What hangs on each joint of a model, found in its corners: where a bone ends, and how thick
//! the body is around it.

use astra_engine::math::Mat4;
use astra_engine::prelude::*;

use crate::Joint;
use crate::motion::stand;

/// The body around a joint, seen from it and in its own units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Flesh {
    /// Where the bone ends that begins in the joint.
    pub end: Vec3,
    /// How far the skin is from the bone, in the middle. 0 if nothing hangs on the joint.
    pub thick: f32,
}

/// More corners than this say nothing new.
const ENOUGH: usize = 400;

/// The corners of all joints, each seen from its own one.
fn corners(
    document: &gltf::Document,
    buffers: &[gltf::buffer::Data],
    places: &[usize],
    count: usize,
) -> Vec<Vec<Vec3>> {
    let mut all = vec![Vec::new(); count];
    for node in document.nodes() {
        let Some(mesh) = node.mesh() else { continue };
        let skin = node.skin().map(|skin| {
            let reader = skin.reader(|b| Some(&buffers.get(b.index())?.0));
            let binds = reader.read_inverse_bind_matrices().into_iter().flatten();
            let binds: Vec<Mat4> = binds.map(|b| Mat4::from_cols_array_2d(&b)).collect();
            let joints: Vec<usize> = skin.joints().map(|j| places[j.index()]).collect();
            (joints, binds)
        });
        for part in mesh.primitives() {
            let reader = part.reader(|b| Some(&buffers.get(b.index())?.0));
            let Some(corners) = reader.read_positions() else {
                continue;
            };
            let Some((joints, binds)) = &skin else {
                if let Some(own) = all.get_mut(places[node.index()]) {
                    own.extend(corners.map(Vec3::from));
                }
                continue;
            };
            let (Some(on), Some(much)) = (reader.read_joints(0), reader.read_weights(0)) else {
                continue;
            };
            let hangs = on.into_u16().zip(much.into_f32());
            for (corner, (on, much)) in corners.zip(hangs) {
                let most = (0..4).max_by(|a, b| much[*a].total_cmp(&much[*b]));
                let bone = usize::from(on[most.unwrap_or(0)]);
                let (Some(&joint), Some(bind)) = (joints.get(bone), binds.get(bone)) else {
                    continue;
                };
                if let Some(own) = all.get_mut(joint) {
                    own.push(bind.transform_point3(corner.into()));
                }
            }
        }
    }
    for own in &mut all {
        own.retain(|c| c.is_finite());
        let step = own.len().div_ceil(ENOUGH).max(1);
        *own = own.iter().copied().step_by(step).collect();
    }
    all
}

/// How far a place is from the line between the middle and another one.
fn aside(place: Vec3, end: Vec3) -> f32 {
    let part = place.dot(end) / end.length_squared().max(1e-12);
    place.distance(end * part.clamp(0.0, 1.0))
}

pub(crate) fn flesh(
    document: &gltf::Document,
    buffers: &[gltf::buffer::Data],
    joints: &[Joint],
    places: &[usize],
) -> Vec<Flesh> {
    let corners = corners(document, buffers, places, joints.len());
    let mut rest: Vec<_> = joints.iter().map(|j| j.rest).collect();
    stand(joints, &mut rest);
    let end = |joint: usize| {
        let below = joints.iter().skip(joint + 1);
        let below = below.take_while(|j| j.parent >= Some(joint));
        let below = below.filter(|j| j.parent == Some(joint));
        // The bone goes to the middle of what hangs on it.
        let (sum, count) = below.fold((Vec3::ZERO, 0.0), |(sum, count), j| {
            (sum + j.rest.translation, count + 1.0)
        });
        if count > 0.0 && sum.length() > 1e-6 {
            return sum / count;
        }
        let own = &corners[joint];
        let middle = own.iter().sum::<Vec3>() / own.len().max(1) as f32;
        if let Some(way) = middle.try_normalize() {
            let far = own.iter().map(|c| c.dot(way)).fold(0.0, f32::max);
            return way * far;
        }
        // Nothing hangs on it: as long as the one above, and in the same direction.
        let Some(parent) = joints[joint].parent else {
            return Vec3::ZERO;
        };
        let way = rest[joint].translation - rest[parent].translation;
        rest[joint].rotation.inverse() * way / rest[joint].scale.max(1e-6)
    };
    let of = |joint: usize| {
        let end = end(joint);
        let mut far: Vec<f32> = corners[joint].iter().map(|c| aside(*c, end)).collect();
        far.sort_unstable_by(f32::total_cmp);
        let thick = far.get(far.len() / 2).copied().unwrap_or(0.0);
        Flesh { end, thick }
    };
    (0..joints.len()).map(of).collect()
}
