//! Shapes that bones move.

use ae_ecs::prelude::*;
use ae_world::glam::{Affine3A, Vec3};
use bytemuck::{Pod, Zeroable};

/// How a corner hangs on bones: up to four of them, and how much each counts, in parts of 255.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct Skin {
    /// Places in [`Rig::bones`].
    pub bones: [u8; 4],
    /// Together 255.
    pub weights: [u8; 4],
}

/// A bone of a model, seen from its shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bone {
    /// The node of the glTF file that moves it.
    pub node: usize,
    /// From the shape as it is drawn without a pose to the node. None for a part that is simply
    /// fixed to the node, whose place in the file is the one to start from.
    pub bind: Option<Affine3A>,
    /// The corners that hang on it.
    pub bounds: [Vec3; 2],
}

/// The bones of a model that can move.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rig {
    /// At most [`Rig::MOST`].
    pub bones: Vec<Bone>,
    /// The names of the shapes that blend, such as a smile, in the order of their weights in
    /// [`SceneBuffers::set_faces`](super::SceneBuffers::set_faces).
    pub shapes: Vec<String>,
}

impl Rig {
    /// The most bones that one model can have.
    pub const MOST: usize = 256;
}

/// Where the bones of an entity are in [`SceneBuffers::poses`](super::SceneBuffers::poses), for
/// an entity whose mesh has a [`Rig`]. Without it, it is drawn as in its file.
///
/// It is the place of the first row. Each bone has three rows of a matrix that moves corners of
/// the shape. In front of the first, a gem that fills it writes [`Scene::skin_way`] of the mesh.
///
/// [`Scene::skin_way`]: super::Scene::skin_way
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Posed(pub u32);

/// Without the component it is drawn as in its file again.
pub(super) fn forget(gone: On<Remove<Posed>>, mut meshes: Query<&mut super::MeshInstance>) {
    if let Ok(mut mesh) = meshes.get_mut(gone.entity) {
        mesh.set_changed();
    }
}
