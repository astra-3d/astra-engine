//! Models from glTF 2.0 files.
//!
//! Read: the triangles of all nodes, base colours, roughness and metal, with textures, and
//! how bones and shapes that blend move it. Movements are read by the gem for animation. Not read
//! yet: light that surfaces give off and vertex colours. The asset
//! pipeline replaces this at run time later.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ae_world::glam::{Affine3A, Mat3, Mat4, Vec3};
use gltf::image::Format;
use gltf::material::AlphaMode;
use gltf::mesh::Mode;

use super::cells::{Cells, PARTS};
use super::detail::{self, Detail, Level};
use super::pack::Packed;
use super::shapes::{self, Shapes};
use super::texture::Sizes;
use super::{
    Bone, Image, ImageError, ImageKind, Kind, Material, MaterialId, Mesh, MeshError, MeshId,
    Primitive, Rig, Scene, Skin, TextureId, Vertex,
};

/// What the opacity of a material means.
#[derive(Clone, Copy, Debug)]
enum Clear {
    Solid {
        both_sides: bool,
    },
    /// There are holes where it is less than this.
    Holes(f32),
    Through {
        both_sides: bool,
    },
}

/// A shape with its materials and textures, not yet part of a [`Scene`].
///
/// All nodes of the file become one mesh, with one primitive for each material. A copy of
/// the model is then a single instance.
#[derive(Clone, Debug, Default)]
pub struct Model {
    /// Its materials are places in `materials`.
    mesh: Mesh,
    /// Their textures are places in `images`.
    materials: Vec<Material>,
    /// What its opacity means, for each material.
    clear: Vec<Clear>,
    images: Vec<Sizes>,
    /// One for each corner, or none if nothing in the file can move.
    skins: Vec<Skin>,
    rig: Rig,
    shapes: Shapes,
    own: Own,
    detail: Detail,
    kept: Option<PathBuf>,
    ready: Option<Result<Ready, MeshError>>,
}

/// What a model is drawn with, which takes a while to make.
#[derive(Clone, Debug)]
enum Ready {
    Cells(Arc<Packed>),
    Levels(Vec<Level>),
}

/// The versions with fewer triangles that come with a file.
#[derive(Clone, Debug, Default)]
struct Own {
    /// Corners that only they use. They come after those of the mesh.
    vertices: Vec<Vertex>,
    skins: Vec<Skin>,
    /// Materials that only they use, such as pictures of a tree on cards.
    materials: Vec<MaterialId>,
    /// The triangles, by level and material.
    levels: Vec<Vec<Vec<u32>>>,
}

/// Why a model could not be used.
#[derive(Debug)]
pub enum ModelError {
    /// The file cannot be read or breaks the rules of glTF.
    Read(gltf::Error),
    /// The file has something that is not supported.
    Unsupported(&'static str),
    /// The file is damaged.
    Damaged(&'static str),
    /// The shape cannot be drawn.
    Mesh(MeshError),
    /// A texture cannot be used.
    Image(ImageError),
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(e) => write!(f, "could not read the model: {e}"),
            Self::Unsupported(what) => write!(f, "models with {what} are not supported"),
            Self::Damaged(what) => write!(f, "the model is damaged: {what}"),
            Self::Mesh(e) => write!(f, "could not use the model: {e}"),
            Self::Image(e) => write!(f, "could not use a texture of the model: {e}"),
        }
    }
}

impl std::error::Error for ModelError {}

impl Model {
    /// Reads a `.gltf` or `.glb` file, and the files it names.
    ///
    /// Versions with fewer triangles are known by the extension `MSFT_lod`, or by names of nodes
    /// or meshes that end like `_LOD0` and `_LOD1`. The scene draws one of them at a time.
    ///
    /// # Errors
    ///
    /// If the file cannot be read, is damaged or needs something unsupported.
    pub fn read(path: impl AsRef<Path>) -> Result<Self, ModelError> {
        let (document, buffers, images) = gltf::import(path).map_err(ModelError::Read)?;
        let mut reader = Reader {
            buffers,
            images,
            model: Self::default(),
            primitives: HashMap::new(),
            textures: HashMap::new(),
            bones: HashMap::new(),
            moves: document.skins().len() > 0
                || document.animations().len() > 0
                || document.meshes().any(|m| has_shapes(&m)),
        };
        let scene = document
            .default_scene()
            .or_else(|| document.scenes().next())
            .ok_or(ModelError::Damaged("it has no scene"))?;
        let all: Vec<_> = document.nodes().collect();
        // They hang on the node that has all triangles, wherever else they are.
        let lower: HashSet<usize> = all.iter().flat_map(lower).collect();
        let mut nodes: Vec<_> = scene.nodes().map(|n| (n, Mat4::IDENTITY, None)).collect();
        nodes.retain(|(node, ..)| !lower.contains(&node.index()));
        let mut left = document.nodes().len();
        // Skins need the places of all nodes, so shapes come last.
        let mut places = vec![Mat4::IDENTITY; left];
        let mut shapes = Vec::new();
        let mut parents = HashMap::new();
        while let Some((node, parent, above)) = nodes.pop() {
            // Each node has one parent at most, so more visits than nodes mean a circle.
            left = left
                .checked_sub(1)
                .ok_or(ModelError::Damaged("its nodes form a circle"))?;
            let matrix = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
            places[node.index()] = matrix;
            let mut version: Option<Version> = above;
            if version.is_none() {
                for (rank, i) in (1..).zip(self::lower(&node)) {
                    let other = all.get(i).ok_or(ModelError::Damaged("a LOD is missing"))?;
                    let of = Version {
                        group: Group::Node(node.index()),
                        rank,
                    };
                    nodes.push((other.clone(), parent, Some(of)));
                    version = Some(Version {
                        group: Group::Node(node.index()),
                        rank: 0,
                    });
                }
            }
            let mesh = node.mesh();
            let version = version.or_else(|| {
                let names = [node.name(), mesh.as_ref().and_then(gltf::Mesh::name)];
                names.into_iter().flatten().find_map(|name| {
                    let (name, rank) = split(name)?;
                    // Without a name of its own it belongs to those beside it.
                    let beside = if name.is_empty() {
                        parents.get(&node.index()).copied()
                    } else {
                        None
                    };
                    let group = Group::Name(beside, name);
                    Some(Version { group, rank })
                })
            });
            for child in node.children().filter(|c| !lower.contains(&c.index())) {
                parents.insert(child.index(), node.index());
                nodes.push((child, matrix, version.clone()));
            }
            if mesh.is_some() {
                shapes.push((node, version));
            }
        }
        reader.shapes(shapes, &places)?;
        reader.model.reach();
        Ok(reader.model)
    }

    /// Bones hold their corners also when shapes move them.
    fn reach(&mut self) {
        self.rig.shapes.clone_from(&self.shapes.names);
        let (own, more) = (&self.mesh.vertices, &self.own.vertices);
        let vertices = || own.iter().chain(more);
        let skins: Vec<&Skin> = self.skins.iter().chain(&self.own.skins).collect();
        let places: Vec<Vec3> = vertices().map(|v| v.position.into()).collect();
        for (corner, way) in self.shapes.reach() {
            let (Some(place), Some(skin)) = (places.get(corner), skins.get(corner)) else {
                continue;
            };
            let place = *place + way;
            for (&bone, _) in skin.bones.iter().zip(skin.weights).filter(|(_, w)| *w > 0) {
                let [low, high] = &mut self.rig.bones[bone as usize].bounds;
                *low = low.min(place);
                *high = high.max(place);
            }
        }
    }

    /// Chooses the versions with fewer triangles that it is drawn with.
    #[must_use]
    pub fn with_detail(self, detail: Detail) -> Self {
        Self {
            detail,
            ready: None,
            ..self
        }
    }

    /// Keeps what [`Detail::Regolith`] has made ready in this file, and takes it from there the
    /// next time. It is written again if the model has changed.
    #[must_use]
    pub fn kept_in(self, file: impl Into<PathBuf>) -> Self {
        Self {
            kept: Some(file.into()),
            ready: None,
            ..self
        }
    }

    /// Does all that takes long in [`Scene::add_model`], such as the versions with fewer triangles
    /// and smaller textures. This may be in any thread, so that a game does not stop for it. Comes
    /// after [`with_detail`](Self::with_detail) and [`kept_in`](Self::kept_in).
    #[must_use]
    pub fn ready(mut self) -> Self {
        if self.ready.is_none() {
            self.ready = Some(self.make_ready());
        }
        for sizes in &mut self.images {
            sizes.make();
        }
        self
    }

    fn make_ready(&self) -> Result<Ready, MeshError> {
        let mesh = &self.mesh;
        mesh.check(self.materials.len())?;
        let own = &self.own;
        let has_own = !own.levels.is_empty();
        let is_regolith = self.detail == Detail::Regolith
            && self.rig.bones.is_empty()
            && mesh.primitives.len() <= PARTS;
        let levels = match self.detail {
            Detail::Regolith if is_regolith => {
                let parts = self.parts();
                let cells = match &self.kept {
                    Some(file) => {
                        let source = Cells::source(&mesh.vertices, &parts);
                        Packed::kept(file, source, || Cells::new(&mesh.vertices, &parts))
                    }
                    None => Packed::new(Cells::new(&mesh.vertices, &parts)),
                };
                return Ok(Ready::Cells(Arc::new(cells)));
            }
            Detail::Auto | Detail::Own if has_own => {
                let vertices = [&*mesh.vertices, &*own.vertices].concat();
                levels(&vertices, mesh, &own.levels)
            }
            Detail::Auto | Detail::Made | Detail::Regolith => {
                detail::levels(&mesh.vertices, &self.skins, &self.parts())
            }
            Detail::Own | Detail::Full => Vec::new(),
        };
        Ok(Ready::Levels(levels))
    }

    fn parts(&self) -> Vec<detail::Part<'_>> {
        let parts = self.mesh.primitives.iter().map(|primitive| {
            let place = primitive.material.0 as usize;
            let (material, clear) = (&self.materials[place], self.clear[place]);
            let texture = material.base_color_texture;
            let image = texture.map(|t| self.images[t.0 as usize].full());
            let is_plain = matches!(clear, Clear::Solid { both_sides: false });
            detail::Part {
                indices: &primitive.indices,
                // Any kind may look at the coordinates.
                has_texture: material.has_texture() || !is_plain,
                both_sides: match clear {
                    Clear::Solid { both_sides } | Clear::Through { both_sides } => both_sides,
                    Clear::Holes(_) => true,
                },
                opacity: match clear {
                    Clear::Holes(cut) => image
                        .filter(|image| image.check().is_ok())
                        .map(|image| (image, cut / material.base_color[3].max(0.01))),
                    _ => None,
                },
            }
        });
        parts.collect()
    }

    /// How many versions with fewer triangles came with the file.
    pub fn own_levels(&self) -> usize {
        self.own.levels.len()
    }

    /// The bones, if something in the file can move.
    pub fn rig(&self) -> Option<&Rig> {
        (!self.rig.bones.is_empty()).then_some(&self.rig)
    }

    /// The shape. Its materials belong to the model and not to a scene.
    pub fn mesh(&self) -> &Mesh {
        &self.mesh
    }
}

/// Which version of what a shape is.
#[derive(Clone)]
struct Version {
    group: Group,
    /// 0 has the most triangles. There may be gaps.
    rank: usize,
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Group {
    Node(usize),
    /// The node above, for those without a name, and the name.
    Name(Option<usize>, String),
}

/// The nodes that show the same as this one with fewer and fewer triangles.
fn lower(node: &gltf::Node<'_>) -> Vec<usize> {
    let ids = node.extension_value("MSFT_lod").and_then(|e| e.get("ids"));
    let ids = ids.and_then(|ids| ids.as_array()).into_iter().flatten();
    ids.filter_map(|id| usize::try_from(id.as_u64()?).ok())
        .collect()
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

fn has_shapes(mesh: &gltf::Mesh<'_>) -> bool {
    mesh.primitives().any(|p| p.morph_targets().len() > 0)
}

struct Reader {
    buffers: Vec<gltf::buffer::Data>,
    images: Vec<gltf::image::Data>,
    model: Model,
    /// The primitive for each material of the file; `None` is its default material.
    primitives: HashMap<Option<usize>, usize>,
    /// The place of each image of the file that is in use.
    textures: HashMap<(usize, ImageKind), TextureId>,
    /// By the node and the skin that uses it, if any.
    bones: HashMap<(usize, Option<usize>), u8>,
    moves: bool,
}

/// The bones of a skin, and from the shape in the file to the one that is drawn.
struct Hanging {
    bones: Vec<u8>,
    matrix: Mat4,
}

impl Reader {
    /// Reads all shapes and sorts them into levels.
    fn shapes(
        &mut self,
        shapes: Vec<(gltf::Node<'_>, Option<Version>)>,
        places: &[Mat4],
    ) -> Result<(), ModelError> {
        let mut ranks: HashMap<Group, Vec<usize>> = HashMap::new();
        for version in shapes.iter().filter_map(|(_, version)| version.as_ref()) {
            let ranks = ranks.entry(version.group.clone()).or_default();
            if let Err(at) = ranks.binary_search(&version.rank) {
                ranks.insert(at, version.rank);
            }
        }
        // The renderer has room for so many. Of more, the last is worth most.
        for ranks in ranks.values_mut() {
            if ranks.len() > detail::LEVELS + 1 {
                ranks.drain(detail::LEVELS..ranks.len() - 1);
            }
        }
        let count = ranks.values().map(Vec::len).max().unwrap_or(1);
        // Where each one is seen: from one level to another. What has no versions is in all, and
        // the last version stays for the levels that something else still has.
        let mut seen = Vec::with_capacity(shapes.len());
        for (node, version) in shapes {
            let mut levels = 0..count;
            let mut bone = node.index();
            if let Some(Version { group, rank }) = version {
                let ranks = &ranks[&group];
                let Ok(at) = ranks.binary_search(&rank) else {
                    continue;
                };
                levels.start = at;
                if at + 1 < ranks.len() {
                    levels.end = at + 1;
                }
                if let Group::Node(first) = group
                    && rank > 0
                {
                    // It is not among the nodes that move.
                    bone = first;
                }
            }
            seen.push((node, bone, levels));
        }
        // So that the mesh itself comes first.
        seen.sort_by_key(|(_, _, levels)| levels.start);
        let mut own = vec![Vec::<Vec<u32>>::new(); count - 1];
        let mut split = None;
        for (node, bone, levels) in seen {
            if levels.start > 0 && split.is_none() {
                let mesh = &self.model.mesh;
                split = Some((mesh.vertices.len(), mesh.primitives.len()));
            }
            for primitive in node.mesh().iter().flat_map(gltf::Mesh::primitives) {
                let (place, indices) = self.add(&primitive, &node, bone, places)?;
                for level in levels.clone() {
                    let list = if let Some(level) = level.checked_sub(1) {
                        let parts = &mut own[level];
                        parts.resize(parts.len().max(place + 1), Vec::new());
                        &mut parts[place]
                    } else {
                        &mut self.model.mesh.primitives[place].indices
                    };
                    list.extend(&indices);
                }
            }
        }
        let Some((corners, parts)) = split else {
            return Ok(());
        };
        let Model {
            mesh,
            skins,
            own: all,
            ..
        } = &mut self.model;
        for level in &mut own {
            level.resize(mesh.primitives.len(), Vec::new());
        }
        let materials = mesh.primitives.drain(parts..).map(|p| p.material);
        *all = Own {
            materials: materials.collect(),
            vertices: mesh.vertices.split_off(corners),
            skins: skins.split_off(corners.min(skins.len())),
            levels: own,
        };
        Ok(())
    }

    fn bone(
        &mut self,
        node: usize,
        skin: Option<usize>,
        bind: Option<Mat4>,
    ) -> Result<u8, ModelError> {
        if let Some(&bone) = self.bones.get(&(node, skin)) {
            return Ok(bone);
        }
        let bones = &mut self.model.rig.bones;
        let bone = u8::try_from(bones.len())
            .map_err(|_| ModelError::Unsupported("more than 256 bones"))?;
        bones.push(Bone {
            node,
            bind: bind.map(Affine3A::from_mat4),
            bounds: [Vec3::INFINITY, Vec3::NEG_INFINITY],
        });
        self.bones.insert((node, skin), bone);
        Ok(bone)
    }

    fn hang(&mut self, skin: &gltf::Skin<'_>, places: &[Mat4]) -> Result<Hanging, ModelError> {
        let reader = skin.reader(|buffer| Some(&self.buffers.get(buffer.index())?.0));
        let joints: Vec<usize> = skin.joints().map(|j| j.index()).collect();
        let mut binds: Vec<Mat4> = reader
            .read_inverse_bind_matrices()
            .map_or_else(Vec::new, |all| {
                all.map(|m| Mat4::from_cols_array_2d(&m)).collect()
            });
        binds.resize(joints.len(), Mat4::IDENTITY);
        // The shape may have been made at any size and lie on its back. The first bone tells how
        // it stands in the file.
        let first = joints.first().zip(binds.first());
        let (&joint, &bind) = first.ok_or(ModelError::Damaged("a skin has no bones"))?;
        let matrix = places[joint] * bind;
        let back = matrix.inverse();
        if !back.is_finite() || binds.iter().any(|b| !b.is_finite()) {
            return Err(ModelError::Damaged("a bone has no size"));
        }
        let mut bones = Vec::with_capacity(joints.len());
        for (joint, bind) in joints.into_iter().zip(binds) {
            bones.push(self.bone(joint, Some(skin.index()), Some(bind * back))?);
        }
        Ok(Hanging { bones, matrix })
    }

    /// Adds the corners. Returns the place of the primitive and its triangles. `bone` is the
    /// node that moves it if it has no skin.
    fn add(
        &mut self,
        primitive: &gltf::Primitive<'_>,
        node: &gltf::Node<'_>,
        bone: usize,
        places: &[Mat4],
    ) -> Result<(usize, Vec<u32>), ModelError> {
        if primitive.mode() != Mode::Triangles {
            return Err(ModelError::Unsupported("points, lines, strips or fans"));
        }
        let has_joints = primitive.get(&gltf::Semantic::Joints(0)).is_some();
        let hanging = match node.skin().filter(|_| has_joints) {
            Some(skin) => Some(self.hang(&skin, places)?),
            None => None,
        };
        let matrix = hanging.as_ref().map_or(places[node.index()], |h| h.matrix);
        let fixed = match hanging {
            None if self.moves => Some(self.bone(bone, None, None)?),
            _ => None,
        };
        let place = self.primitive(&primitive.material())?;

        let reader = primitive.reader(|buffer| Some(&self.buffers.get(buffer.index())?.0));
        let positions: Vec<Vec3> = reader
            .read_positions()
            .ok_or(ModelError::Damaged("a shape has no positions"))?
            .map(Vec3::from)
            .collect();
        let normals: Option<Vec<Vec3>> = reader.read_normals().map(|n| n.map(Vec3::from).collect());
        let set = primitive
            .material()
            .pbr_metallic_roughness()
            .base_color_texture()
            .map_or(0, |texture| texture.tex_coord());
        let uvs: Option<Vec<[f32; 2]>> = reader
            .read_tex_coords(set)
            .map(|uvs| uvs.into_f32().collect());
        let mut indices: Vec<u32> = match reader.read_indices() {
            Some(indices) => indices.into_u32().collect(),
            None => (0..positions.len() as u32).collect(),
        };
        let skins: Vec<Skin> = if let Some(hanging) = &hanging {
            let (Some(joints), Some(weights)) = (reader.read_joints(0), reader.read_weights(0))
            else {
                return Err(ModelError::Damaged("a shape hangs on no bones"));
            };
            let skins = joints.into_u16().zip(weights.into_f32());
            let skins: Option<Vec<Skin>> = skins.map(|(j, w)| skin(&hanging.bones, j, w)).collect();
            skins.ok_or(ModelError::Damaged(
                "a shape hangs on a bone that is not there",
            ))?
        } else {
            fixed.map_or_else(Vec::new, |bone| {
                let bones = [bone, 0, 0, 0];
                vec![
                    Skin {
                        bones,
                        weights: [255, 0, 0, 0]
                    };
                    positions.len()
                ]
            })
        };
        if self.moves && skins.len() != positions.len() {
            return Err(ModelError::Damaged("some corners hang on no bones"));
        }
        if !indices.len().is_multiple_of(3) {
            return Err(ModelError::Mesh(MeshError::IncompleteTriangle));
        }
        if indices.iter().any(|&i| i as usize >= positions.len()) {
            return Err(ModelError::Mesh(MeshError::IndexOutOfRange));
        }

        let targets: Vec<_> = reader
            .read_morph_targets()
            .map(|(ways, bends, _)| {
                let ways = ways.map(|all| all.map(Vec3::from).collect());
                [ways, bends.map(|all| all.map(Vec3::from).collect())]
            })
            .collect();

        let normal_matrix = Mat3::from_mat4(matrix).inverse().transpose();
        let vertex = |i: usize, normal: Vec3| Vertex {
            position: matrix.transform_point3(positions[i]).into(),
            normal: (normal_matrix * normal).normalize_or(Vec3::Y).into(),
            uv: uvs
                .as_ref()
                .and_then(|uvs| uvs.get(i))
                .copied()
                .unwrap_or_default(),
        };
        let vertices = &mut self.model.mesh.vertices;
        let first = vertices.len() as u32;
        let mut from = None;
        if let Some(normals) = normals {
            let normal = |i: usize| normals.get(i).copied().unwrap_or(Vec3::Y);
            vertices.extend((0..positions.len()).map(|i| vertex(i, normal(i))));
            self.model.skins.extend(&skins);
        } else {
            // Without normals each triangle is flat, so none can share a corner.
            for triangle in indices.as_chunks::<3>().0 {
                let [a, b, c] = triangle.map(|i| positions[i as usize]);
                let normal = (b - a).cross(c - a).normalize_or(Vec3::Y);
                vertices.extend(triangle.map(|i| vertex(i as usize, normal)));
            }
            if self.moves {
                let skins = indices.iter().map(|&i| skins[i as usize]);
                self.model.skins.extend(skins);
            }
            let flat = (0..indices.len() as u32).collect();
            from = Some(std::mem::replace(&mut indices, flat));
        }
        let new = vertices.iter().zip(&self.model.skins).skip(first as usize);
        for (vertex, skin) in new {
            for (&bone, _) in skin.bones.iter().zip(skin.weights).filter(|(_, w)| *w > 0) {
                let [low, high] = &mut self.model.rig.bones[bone as usize].bounds;
                *low = low.min(vertex.position.into());
                *high = high.max(vertex.position.into());
            }
        }
        if matrix.determinant() < 0.0 {
            // A mirror turns triangles inside out.
            for triangle in indices.as_chunks_mut::<3>().0 {
                triangle.swap(1, 2);
            }
        }
        if let Some(mesh) = node.mesh().filter(|_| !targets.is_empty()) {
            let Model {
                mesh: whole,
                shapes,
                ..
            } = &mut self.model;
            let part = shapes::Part {
                mesh: &mesh,
                targets,
                vertices: &whole.vertices,
                first: first as usize,
                from: from.as_deref(),
                indices: &indices,
                matrix: Mat3::from_mat4(matrix),
            };
            let too_many = ModelError::Unsupported("more than 65536 shapes");
            shapes.add(&part).ok_or(too_many)?;
        }
        for corner in &mut indices {
            *corner += first;
        }
        Ok((place, indices))
    }

    /// The primitive that collects the triangles with this material.
    fn primitive(&mut self, material: &gltf::Material<'_>) -> Result<usize, ModelError> {
        if let Some(&place) = self.primitives.get(&material.index()) {
            return Ok(place);
        }
        let surface = material.pbr_metallic_roughness();
        let base_color = surface.base_color_texture();
        let roughness = surface.metallic_roughness_texture();
        if let (Some(a), Some(b)) = (&base_color, &roughness)
            && a.tex_coord() != b.tex_coord()
        {
            return Err(ModelError::Unsupported("different places for each texture"));
        }
        // There is only one place for all, so bumps with another one are left out.
        let place = base_color.as_ref().or(roughness.as_ref());
        let place = place.map(gltf::texture::Info::tex_coord);
        let normal = material.normal_texture();
        let normal = normal.filter(|n| place.is_none_or(|place| place == n.tex_coord()));
        let mut texture = |info: Option<gltf::texture::Info<'_>>, kind| {
            info.map(|info| self.texture(info.texture().source().index(), kind))
                .transpose()
        };
        let material_here = Material {
            base_color: surface.base_color_factor(),
            base_color_texture: texture(base_color, ImageKind::Color)?,
            roughness: surface.roughness_factor(),
            metallic: surface.metallic_factor(),
            roughness_metallic_texture: texture(roughness, ImageKind::Data)?,
            normal_texture: normal
                .as_ref()
                .map(|n| self.texture(n.texture().source().index(), ImageKind::Data))
                .transpose()?,
            normal_strength: normal.map_or(1.0, |n| n.scale()),
            ..Material::default()
        };
        let both_sides = material.double_sided();
        // Many files say that leaves are see-through although nothing of them is, or only the
        // holes around them.
        let texture = material_here.base_color_texture;
        let pixels = texture.and_then(|t| self.model.images.get(t.0 as usize));
        let pixels = pixels.map_or(&[][..], |sizes| &sizes.full().pixels);
        let is_full = material_here.base_color[3] >= 1.0;
        let is_solid = is_full && pixels.iter().all(|p| p[3] == 255);
        let halves = pixels.iter().filter(|p| (30..225).contains(&p[3])).count();
        let is_cut = is_full && halves * 10 < pixels.len();
        self.model.materials.push(material_here);
        self.model.clear.push(match material.alpha_mode() {
            AlphaMode::Opaque => Clear::Solid { both_sides },
            AlphaMode::Blend if is_solid => Clear::Solid { both_sides },
            AlphaMode::Mask => Clear::Holes(material.alpha_cutoff().unwrap_or(0.5)),
            AlphaMode::Blend if is_cut => Clear::Holes(0.5),
            AlphaMode::Blend => Clear::Through { both_sides },
        });
        let place = self.model.mesh.primitives.len();
        self.model.mesh.primitives.push(Primitive {
            indices: Vec::new(),
            material: MaterialId(place as u32),
        });
        self.primitives.insert(material.index(), place);
        Ok(place)
    }

    fn texture(&mut self, index: usize, kind: ImageKind) -> Result<TextureId, ModelError> {
        if let Some(&id) = self.textures.get(&(index, kind)) {
            return Ok(id);
        }
        let data = self
            .images
            .get(index)
            .ok_or(ModelError::Damaged("an image is missing"))?;
        let id = TextureId(self.model.images.len() as u32);
        let image = Image {
            size: [data.width, data.height],
            pixels: pixels(data)?,
            kind,
        };
        self.model.images.push(image.into());
        self.textures.insert((index, kind), id);
        Ok(id)
    }
}

/// None if one of the bones is not there.
fn skin(all: &[u8], joints: [u16; 4], weights: [f32; 4]) -> Option<Skin> {
    let weights = weights.map(|w| if w.is_finite() { w.max(0.0) } else { 0.0 });
    let sum: f32 = weights.iter().sum();
    let mut skin = Skin::default();
    if sum <= 0.0 {
        // Some programs leave corners out. They go with the first bone.
        skin.weights[0] = 255;
        skin.bones[0] = *all.first()?;
        return Some(skin);
    }
    for i in 0..4 {
        skin.weights[i] = (weights[i] / sum * 255.0).round() as u8;
        if skin.weights[i] > 0 {
            skin.bones[i] = *all.get(joints[i] as usize)?;
        }
    }
    // Together they have to be whole, or the shape would shrink.
    let most = (0..4).max_by_key(|&i| skin.weights[i])?;
    let rest: u16 = (0..4)
        .filter(|&i| i != most)
        .map(|i| u16::from(skin.weights[i]))
        .sum();
    skin.weights[most] = (255 - rest.min(255)) as u8;
    Some(skin)
}

/// Any whole-number format as four channels of 8 bits.
fn pixels(data: &gltf::image::Data) -> Result<Vec<[u8; 4]>, ModelError> {
    let (channels, bytes) = match data.format {
        Format::R8 => (1, 1),
        Format::R8G8 => (2, 1),
        Format::R8G8B8 => (3, 1),
        Format::R8G8B8A8 => (4, 1),
        Format::R16 => (1, 2),
        Format::R16G16 => (2, 2),
        Format::R16G16B16 => (3, 2),
        Format::R16G16B16A16 => (4, 2),
        Format::R32G32B32FLOAT | Format::R32G32B32A32FLOAT => {
            return Err(ModelError::Unsupported("textures of decimal numbers"));
        }
    };
    let pixels = data.pixels.chunks_exact(channels * bytes).map(|pixel| {
        // The last byte of a number is its largest part.
        let channel = |i: usize| pixel[i * bytes + bytes - 1];
        match channels {
            1 => [channel(0), channel(0), channel(0), 255],
            // Grey and opacity.
            2 => [channel(0), channel(0), channel(0), channel(1)],
            3 => [channel(0), channel(1), channel(2), 255],
            _ => [channel(0), channel(1), channel(2), channel(3)],
        }
    });
    Ok(pixels.collect())
}

/// Finds out from where on each level of a file is used.
fn levels(vertices: &[Vertex], mesh: &Mesh, own: &[Vec<Vec<u32>>]) -> Vec<Level> {
    let mut full: Vec<&[u32]> = mesh.primitives.iter().map(|p| &*p.indices).collect();
    let parts = own.iter().map(Vec::len).max().unwrap_or(0);
    // Some materials may be of those with fewer triangles only.
    full.resize(parts.max(full.len()), &[]);
    let mut least = 0.0;
    let levels = own.iter().map(|indices| {
        // Each has to come after the one before.
        least = detail::error(vertices, &full, indices).max(least);
        Level {
            indices: indices.clone(),
            error: least,
        }
    });
    levels.collect()
}

impl Scene {
    /// Adds the shape, the materials and the textures of a model.
    ///
    /// # Errors
    ///
    /// If the shape cannot be drawn, or there is no room for the textures. Textures and
    /// materials that were added before the error stay, unused.
    pub fn add_model(&mut self, model: Model) -> Result<MeshId, ModelError> {
        let ready = match model.ready {
            Some(ready) => ready,
            None => model.make_ready(),
        };
        let ready = ready.map_err(ModelError::Mesh)?;
        let textures = model
            .images
            .into_iter()
            .map(|sizes| {
                sizes.full().check()?;
                self.add_sizes(sizes)
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(ModelError::Image)?;
        let here = |id: Option<TextureId>| id.map(|id| textures[id.0 as usize]);
        let materials: Vec<_> = model
            .materials
            .into_iter()
            .zip(model.clear)
            .map(|(material, clear)| {
                let kind = match clear {
                    Clear::Solid { both_sides: false } => None,
                    Clear::Solid { both_sides: true } => self.known_kind(Kind::thin()),
                    Clear::Holes(cut) => self.holes_kind(cut),
                    Clear::Through { both_sides } => self.see_through_kind(both_sides),
                };
                self.add_material(Material {
                    kind: kind.unwrap_or(material.kind),
                    normal_texture: here(material.normal_texture),
                    base_color_texture: here(material.base_color_texture),
                    roughness_metallic_texture: here(material.roughness_metallic_texture),
                    ..material
                })
            })
            .collect();
        let mut mesh = model.mesh;
        for primitive in &mut mesh.primitives {
            primitive.material = materials[primitive.material.0 as usize];
        }
        let (mut skins, own) = (model.skins, model.own);
        let levels = match ready {
            Ready::Cells(cells) => {
                return self.add_cells(&mesh, cells).map_err(ModelError::Mesh);
            }
            Ready::Levels(levels) => levels,
        };
        if matches!(model.detail, Detail::Auto | Detail::Own) && !own.levels.is_empty() {
            mesh.vertices.extend(own.vertices);
            skins.extend(own.skins);
            let more = own.materials.into_iter().map(|material| Primitive {
                indices: Vec::new(),
                material: materials[material.0 as usize],
            });
            mesh.primitives.extend(more);
        }
        let id = self
            .add_skinned(&mesh, &skins, &levels)
            .map_err(ModelError::Mesh)?;
        if !model.rig.bones.is_empty() {
            self.add_rig(id, &skins, Arc::new(model.rig));
            self.add_shapes(id, &model.shapes, skins.len());
        }
        Ok(id)
    }
}
