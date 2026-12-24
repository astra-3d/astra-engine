//! The triangles of models, for servers as well, which do not draw.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::Path;

use astra_engine::math::{Mat4, Vec3};
use gltf::mesh::Mode;

use crate::Triangles;

/// Why the triangles of a model could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelError(String);

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "could not read the triangles of the model: {}", self.0)
    }
}

impl std::error::Error for ModelError {}

fn damaged(what: &str) -> ModelError {
    ModelError(what.into())
}

/// Splits `Tree_LOD1` into `tree` and 1, and `Tree_LOD1_Leaves` into `tree_leaves` and 1.
fn split(name: &str) -> Option<(String, usize)> {
    let name = name.to_ascii_lowercase();
    let is_gap = |c: char| !c.is_ascii_alphanumeric();
    name.match_indices("lod").find_map(|(at, word)| {
        let before = &name[..at];
        if !(before.is_empty() || before.ends_with(is_gap)) {
            return None;
        }
        let after = &name[at + word.len()..];
        let after = after.strip_prefix(['_', '-', ' ']).unwrap_or(after);
        let end = after.find(|c: char| !c.is_ascii_digit());
        let (rank, rest) = after.split_at(end.unwrap_or(after.len()));
        if !(rest.is_empty() || rest.starts_with(is_gap)) {
            return None;
        }
        let name = format!("{}{rest}", before.trim_end_matches(is_gap));
        Some((name, rank.parse().ok()?))
    })
}

/// The nodes that show the same as this one with fewer triangles.
fn lower(node: &gltf::Node<'_>) -> Vec<usize> {
    let ids = node.extension_value("MSFT_lod").and_then(|e| e.get("ids"));
    let ids = ids.and_then(|ids| ids.as_array()).into_iter().flatten();
    ids.filter_map(|id| usize::try_from(id.as_u64()?).ok())
        .collect()
}

/// A version of something: what it belongs to, and which one it is. 0 has the most triangles.
type Version = ((Option<usize>, String), usize);

impl Triangles {
    /// Reads those of a `.gltf` or `.glb` file, as the renderer draws them from near: of several
    /// versions it takes the one with the most. Bones do not move them.
    ///
    /// # Errors
    ///
    /// If the file cannot be read, is damaged or has something other than triangles.
    pub fn read(path: impl AsRef<Path>) -> Result<Self, ModelError> {
        let path = path.as_ref();
        let wrong = |error: gltf::Error| ModelError(error.to_string());
        // Without its pictures, which take the longest.
        let gltf::Gltf { document, blob } = gltf::Gltf::open(path).map_err(wrong)?;
        let buffers = gltf::import_buffers(&document, path.parent(), blob).map_err(wrong)?;
        let scene = document
            .default_scene()
            .or_else(|| document.scenes().next())
            .ok_or_else(|| damaged("it has no scene"))?;
        let lower: HashSet<usize> = document.nodes().flat_map(|n| lower(&n)).collect();
        let mut nodes: Vec<_> = scene.nodes().map(|n| (n, Mat4::IDENTITY, false)).collect();
        nodes.retain(|(node, ..)| !lower.contains(&node.index()));
        let mut left = document.nodes().len();
        let mut places = vec![Mat4::IDENTITY; left];
        let mut parents = HashMap::new();
        let mut shapes: Vec<(gltf::Node<'_>, Option<Version>)> = Vec::new();
        while let Some((node, parent, is_first)) = nodes.pop() {
            // Each node has one parent at most, so more visits than nodes mean a circle.
            left = left
                .checked_sub(1)
                .ok_or_else(|| damaged("its nodes form a circle"))?;
            let matrix = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
            places[node.index()] = matrix;
            let is_first = is_first || !self::lower(&node).is_empty();
            for child in node.children().filter(|c| !lower.contains(&c.index())) {
                parents.insert(child.index(), node.index());
                nodes.push((child, matrix, is_first));
            }
            let Some(mesh) = node.mesh() else { continue };
            let names = [node.name(), mesh.name()];
            let version = names.into_iter().flatten().find_map(|name| {
                let (name, rank) = split(name)?;
                // Without a name of its own it belongs to those beside it.
                let beside = parents.get(&node.index()).copied();
                Some(((beside.filter(|_| name.is_empty()), name), rank))
            });
            shapes.push((node, version.filter(|_| !is_first)));
        }
        let mut first: HashMap<(Option<usize>, String), usize> = HashMap::new();
        for (of, rank) in shapes.iter().filter_map(|(_, v)| v.as_ref()) {
            let least = first.entry(of.clone()).or_insert(*rank);
            *least = (*least).min(*rank);
        }
        let mut all = Self::default();
        for (node, version) in shapes {
            if version.is_none_or(|(of, rank)| first[&of] == rank) {
                all.add(&node, &places, &buffers)?;
            }
        }
        Ok(all)
    }

    fn add(
        &mut self,
        node: &gltf::Node<'_>,
        places: &[Mat4],
        buffers: &[gltf::buffer::Data],
    ) -> Result<(), ModelError> {
        for primitive in node.mesh().iter().flat_map(gltf::Mesh::primitives) {
            if primitive.mode() != Mode::Triangles {
                return Err(damaged("it has something other than triangles"));
            }
            let data = |buffer: gltf::Buffer<'_>| Some(&buffers.get(buffer.index())?.0[..]);
            let has_joints = primitive.get(&gltf::Semantic::Joints(0)).is_some();
            let matrix = match node.skin().filter(|_| has_joints) {
                // Such a shape is where its first bone is, wherever its own node is.
                Some(skin) => {
                    let joint = skin.joints().next();
                    let joint = joint.ok_or_else(|| damaged("a skin has no bones"))?;
                    let binds = skin.reader(data).read_inverse_bind_matrices();
                    let bind = binds.and_then(|mut all| all.next());
                    let bind = bind.map_or(Mat4::IDENTITY, |m| Mat4::from_cols_array_2d(&m));
                    places[joint.index()] * bind
                }
                None => places[node.index()],
            };
            let reader = primitive.reader(data);
            let points = reader
                .read_positions()
                .ok_or_else(|| damaged("a shape has no positions"))?;
            let first = self.points.len();
            let place = |p: [f32; 3]| matrix.transform_point3(Vec3::from(p));
            self.points.extend(points.map(place));
            let count = self.points.len() - first;
            let indices: Vec<u32> = match reader.read_indices() {
                Some(indices) => indices.into_u32().collect(),
                None => (0..count as u32).collect(),
            };
            let (corners, rest) = indices.as_chunks::<3>();
            if !rest.is_empty() || indices.iter().any(|&i| i as usize >= count) {
                return Err(damaged("a triangle has corners that are not there"));
            }
            // A mirror turns triangles inside out.
            let is_mirrored = matrix.determinant() < 0.0;
            self.corners.extend(corners.iter().map(|&[a, b, c]| {
                let [b, c] = if is_mirrored { [c, b] } else { [b, c] };
                [a, b, c].map(|i| i + first as u32)
            }));
        }
        Ok(())
    }
}
