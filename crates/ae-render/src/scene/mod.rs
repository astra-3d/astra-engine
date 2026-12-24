//! What there is to draw: meshes, materials and instances.
//!
//! [`Scene`] is the description on the CPU. It exists before there is a device, and
//! remembers what has changed. `SceneBuffers` keeps the GPU's copy up to date.

mod buffers;
mod cells;
mod detail;
mod draw;
mod model;
mod pick;
mod pose;
mod regolith;
mod shapes;
mod smooth;
mod sync;
mod texture;

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use ae_ecs::prelude::*;
use ae_world::Sector;
use ae_world::glam::{Affine3A, Vec3};
use bytemuck::{Pod, Zeroable};

use cells::Cells;
use detail::Level;
use regolith::RegolithMeshes;

use ae_look::Smooth;
pub use buffers::SceneBuffers;
pub use detail::Detail;
pub use draw::{
    COLOR_FORMAT, COLOR_TEXTURE, CULL_PASS, DEPTH_TEXTURE, OPAQUE_PASS, SceneGem, SceneStartup,
};
pub use model::{Model, ModelError};
pub use pick::{Hit, Picker};
pub use pose::{Bone, Posed, Rig, Skin};
pub use regolith::{REGOLITH_PASS, RegolithStats, Shows};
pub use sync::{Instances, MeshInstance};
pub(crate) use texture::MAX_TEXTURES;
pub use texture::{Image, ImageError, ImageKind};

/// The structs `View` and `Instance`, and how to place a point of an instance, for shaders
/// that draw the scene. It needs [`SHADE_WGSL`](crate::SHADE_WGSL).
pub const SCENE_WGSL: crate::Wgsl = crate::wgsl!("scene.wgsl");

/// How surfaces look in the light of the sun: the function `reflect_sun`. `reflect_lamp` is the
/// same for many lamps.
pub const LIGHT_WGSL: crate::Wgsl = crate::wgsl!("light.wgsl");

/// A corner of a triangle.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    /// The place, in metres.
    pub position: [f32; 3],
    /// The direction the surface faces, of length 1.
    pub normal: [f32; 3],
    /// The place in textures.
    pub uv: [f32; 2],
}

/// The part of a mesh that has one material.
#[derive(Clone, Debug, PartialEq)]
pub struct Primitive {
    /// Three vertices per triangle, counter-clockwise seen from the front.
    pub indices: Vec<u32>,
    /// How it looks.
    pub material: MaterialId,
}

/// A shape made of triangles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// The corners, shared by all primitives.
    pub vertices: Vec<Vertex>,
    /// The parts.
    pub primitives: Vec<Primitive>,
}

impl Mesh {
    /// A box around the origin.
    pub fn cuboid(size: Vec3, material: MaterialId) -> Self {
        let mut mesh = Self::default();
        let mut indices = Vec::with_capacity(36);
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        for (i, axis) in axes.into_iter().enumerate() {
            for normal in [axis, -axis] {
                let u = axes[(i + 1) % 3];
                let v = normal.cross(u);
                let first = mesh.vertices.len() as u32;
                for (a, b) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                    mesh.vertices.push(Vertex {
                        position: ((normal * 0.5 + u * a + v * b) * size).into(),
                        normal: normal.into(),
                        uv: [a + 0.5, 0.5 - b],
                    });
                }
                indices.extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
            }
        }
        mesh.primitives.push(Primitive { indices, material });
        mesh
    }
}

/// How a surface looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    /// Linear red, green, blue and opacity. Opacity has no effect yet.
    pub base_color: [f32; 4],
    /// Multiplied with the base colour.
    pub base_color_texture: Option<TextureId>,
    /// From 0 for a mirror to 1 for a dull surface.
    pub roughness: f32,
    /// 1 for bare metal, 0 for everything else.
    pub metallic: f32,
    /// Its green is multiplied with the roughness and its blue with the metal, as in glTF.
    pub roughness_metallic_texture: Option<TextureId>,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            base_color: [1.0; 4],
            base_color_texture: None,
            roughness: 0.9,
            metallic: 0.0,
            roughness_metallic_texture: None,
        }
    }
}

/// A mesh of a [`Scene`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MeshId(u32);

/// A material of a [`Scene`]. The default one is white.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MaterialId(u32);

/// A texture of a [`Scene`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextureId(u32);

/// An instance of a [`Scene`]. It is reused after the instance is removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InstanceId(u32);

impl InstanceId {
    /// Its place in the GPU's list of instances.
    pub fn slot(self) -> u32 {
        self.0
    }
}

/// Why a mesh was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshError {
    /// It has no triangles.
    Empty,
    /// The number of indices is not a multiple of three.
    IncompleteTriangle,
    /// An index points past the last vertex.
    IndexOutOfRange,
    /// A place is not a finite number.
    NotFinite,
    /// It uses a material that the scene does not have.
    UnknownMaterial,
}

impl std::fmt::Display for MeshError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Empty => "the mesh has no triangles",
            Self::IncompleteTriangle => "the indices do not make whole triangles",
            Self::IndexOutOfRange => "an index points past the last vertex",
            Self::NotFinite => "a vertex is not at a finite place",
            Self::UnknownMaterial => "the mesh uses an unknown material",
        })
    }
}

impl std::error::Error for MeshError {}

/// An instance as the shaders read it. `scene.wgsl` has the same layout.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct InstanceRecord {
    /// The first three rows of the matrix.
    rows: [[f32; 4]; 3],
    mesh: u32,
    /// The place of its sector in the scene's list.
    sector: u32,
    flags: u32,
    /// The first row of its bones, or 0 without a pose.
    pose: u32,
}

impl InstanceRecord {
    /// The slot holds an instance.
    const LIVE: u32 = 1;
}

/// A mesh as the shaders read it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct MeshRecord {
    center: [f32; 3],
    radius: f32,
    first_bucket: u32,
    bucket_count: u32,
    /// How many meshes with fewer triangles there are. Their buckets come after its own.
    levels: u32,
    /// The cell of the whole mesh and 1, or 0 for one of another kind. Then `levels` is the
    /// number of its triangles.
    cells: u32,
    /// How far each of them is from the mesh, in metres.
    errors: [f32; detail::LEVELS],
}

/// A material as the shaders read it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct MaterialRecord {
    base_color: [f32; 4],
    /// The place in the table of textures. The first is white.
    texture: u32,
    roughness: f32,
    metallic: f32,
    roughness_metallic_texture: u32,
}

impl From<&Material> for MaterialRecord {
    fn from(material: &Material) -> Self {
        Self {
            base_color: material.base_color,
            texture: material.base_color_texture.map_or(0, |t| t.0),
            roughness: material.roughness.clamp(0.0, 1.0),
            metallic: material.metallic.clamp(0.0, 1.0),
            roughness_metallic_texture: material.roughness_metallic_texture.map_or(0, |t| t.0),
        }
    }
}

/// The draw of one primitive, for all instances of its mesh.
#[derive(Clone, Debug)]
struct Bucket {
    mesh: u32,
    indices: Range<u32>,
    material: u32,
}

/// Which parts of the GPU's copy are out of date.
#[derive(Debug, Default)]
struct Changes {
    geometry: bool,
    materials: bool,
    /// Instances were added or removed, so the draws need other ranges.
    counts: bool,
    /// Slots with changed records, each listed once.
    instances: Vec<u32>,
    is_listed: Vec<bool>,
}

/// What a mesh with bones has besides.
#[derive(Clone, Debug)]
struct Rigged {
    rig: Arc<Rig>,
    way: u32,
    shaped: Option<[u32; 2]>,
}

/// Everything there is to draw.
#[derive(Resource, Debug)]
pub struct Scene {
    vertices: Vec<Vertex>,
    /// Only of meshes with bones.
    skins: Vec<Skin>,
    /// How shapes that blend move corners, see `shapes.rs`.
    shapes: Vec<u32>,
    /// By the mesh.
    rigs: HashMap<u32, Rigged>,
    indices: Vec<u32>,
    materials: Vec<Material>,
    /// Taken out when they are sent, since they are large.
    new_images: Vec<Image>,
    texture_count: u32,
    meshes: Vec<MeshRecord>,
    buckets: Vec<Bucket>,
    regolith: RegolithMeshes,
    /// Live instances of each mesh.
    counts: Vec<u32>,
    instances: Vec<InstanceRecord>,
    free: Vec<u32>,
    sectors: Sectors,
    changes: Changes,
}

/// The sectors that instances are in, each with a stable place.
#[derive(Debug, Default)]
struct Sectors {
    list: Vec<Sector>,
    /// Instances in each.
    counts: Vec<u32>,
    places: HashMap<Sector, u32>,
    free: Vec<u32>,
}

impl Sectors {
    fn enter(&mut self, sector: Sector) -> u32 {
        let place = *self.places.entry(sector).or_insert_with(|| {
            self.free.pop().unwrap_or_else(|| {
                self.list.push(sector);
                self.counts.push(0);
                self.list.len() as u32 - 1
            })
        });
        self.list[place as usize] = sector;
        self.counts[place as usize] += 1;
        place
    }

    fn leave(&mut self, place: u32) {
        let count = &mut self.counts[place as usize];
        *count -= 1;
        if *count == 0 {
            self.places.remove(&self.list[place as usize]);
            self.free.push(place);
        }
    }
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            vertices: Vec::new(),
            skins: Vec::new(),
            shapes: Vec::new(),
            rigs: HashMap::new(),
            indices: Vec::new(),
            materials: vec![Material::default()],
            new_images: vec![Image::WHITE],
            texture_count: 1,
            meshes: Vec::new(),
            buckets: Vec::new(),
            regolith: RegolithMeshes::default(),
            counts: Vec::new(),
            instances: Vec::new(),
            free: Vec::new(),
            sectors: Sectors::default(),
            changes: Changes {
                materials: true,
                ..Changes::default()
            },
        }
    }
}

impl Scene {
    /// Adds a texture.
    ///
    /// # Errors
    ///
    /// Refuses an image of the wrong size, and more images than there is room for.
    pub fn add_texture(&mut self, image: Image) -> Result<TextureId, ImageError> {
        image.check()?;
        if self.texture_count == MAX_TEXTURES {
            return Err(ImageError::TooMany);
        }
        self.new_images.push(image);
        self.texture_count += 1;
        Ok(TextureId(self.texture_count - 1))
    }

    /// Adds a material.
    pub fn add_material(&mut self, material: Material) -> MaterialId {
        self.changes.materials = true;
        self.materials.push(material);
        MaterialId(self.materials.len() as u32 - 1)
    }

    /// Changes how everything with this material looks.
    ///
    /// # Panics
    ///
    /// If the material is from another scene.
    pub fn set_material(&mut self, id: MaterialId, material: Material) {
        let now = &mut self.materials[id.0 as usize];
        if *now != material {
            *now = material;
            self.changes.materials = true;
        }
    }

    /// Adds a mesh.
    ///
    /// # Errors
    ///
    /// Refuses a mesh that the GPU could not draw.
    pub fn add_mesh(&mut self, mesh: &Mesh) -> Result<MeshId, MeshError> {
        let levels = self.fewer(mesh, &[]);
        self.add_skinned(mesh, &[], &levels)
    }

    /// Versions of a mesh with fewer triangles. None for one that is not sound, which
    /// `add_mesh` refuses.
    fn fewer(&self, mesh: &Mesh, skins: &[Skin]) -> Vec<Level> {
        if self.check(mesh).is_err() {
            return Vec::new();
        }
        detail::levels(&mesh.vertices, skins, &self.parts(mesh))
    }

    fn parts<'a>(&self, mesh: &'a Mesh) -> Vec<detail::Part<'a>> {
        let parts = mesh.primitives.iter().map(|primitive| {
            let material = &self.materials[primitive.material.0 as usize];
            let textures = (
                material.base_color_texture,
                material.roughness_metallic_texture,
            );
            detail::Part {
                indices: &primitive.indices,
                has_texture: textures != (None, None),
            }
        });
        parts.collect()
    }

    fn check(&self, mesh: &Mesh) -> Result<(), MeshError> {
        if mesh.primitives.is_empty() {
            return Err(MeshError::Empty);
        }
        for primitive in &mesh.primitives {
            if !primitive.indices.len().is_multiple_of(3) {
                return Err(MeshError::IncompleteTriangle);
            }
            let count = mesh.vertices.len();
            if primitive.indices.iter().any(|&i| i as usize >= count) {
                return Err(MeshError::IndexOutOfRange);
            }
            if primitive.material.0 as usize >= self.materials.len() {
                return Err(MeshError::UnknownMaterial);
            }
        }
        let places = || mesh.vertices.iter().map(|v| Vec3::from(v.position));
        if !places().all(Vec3::is_finite) {
            return Err(MeshError::NotFinite);
        }
        Ok(())
    }

    /// `levels` have a list for each primitive of the mesh. A primitive without triangles is
    /// one that only they use.
    fn add_skinned(
        &mut self,
        mesh: &Mesh,
        skins: &[Skin],
        levels: &[Level],
    ) -> Result<MeshId, MeshError> {
        self.check(mesh)?;
        let is_empty = |i: usize| {
            mesh.primitives[i].indices.is_empty() && levels.iter().all(|l| l.indices[i].is_empty())
        };
        if (0..mesh.primitives.len()).any(is_empty) {
            return Err(MeshError::Empty);
        }
        debug_assert!(skins.is_empty() || skins.len() == mesh.vertices.len());
        let places = || mesh.vertices.iter().map(|v| Vec3::from(v.position));
        let low = places().fold(Vec3::INFINITY, Vec3::min);
        let high = places().fold(Vec3::NEG_INFINITY, Vec3::max);
        let center = low.midpoint(high);
        let radius = places().map(|p| p.distance(center)).fold(0.0, f32::max);

        let mut errors = [0.0; detail::LEVELS];
        for (error, level) in errors.iter_mut().zip(levels) {
            *error = level.error;
        }

        let id = self.meshes.len() as u32;
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&mesh.vertices);
        self.meshes.push(MeshRecord {
            center: center.into(),
            radius,
            first_bucket: self.buckets.len() as u32,
            bucket_count: mesh.primitives.len() as u32,
            levels: levels.len() as u32,
            cells: 0,
            errors,
        });
        let own = mesh.primitives.iter().map(|p| &p.indices);
        let fewer = levels.iter().flat_map(|level| &level.indices);
        let primitives = mesh.primitives.iter().cycle();
        for (indices, primitive) in own.chain(fewer).zip(primitives) {
            let start = self.indices.len() as u32;
            self.indices.extend(indices.iter().map(|i| base + i));
            self.buckets.push(Bucket {
                mesh: id,
                indices: start..self.indices.len() as u32,
                material: primitive.material.0,
            });
        }
        self.counts.push(0);
        self.changes.geometry = true;
        self.changes.counts = true;
        Ok(MeshId(id))
    }

    /// Adds a mesh that is drawn without levels, see [`Detail::Regolith`].
    fn add_cells(&mut self, mesh: &Mesh, cells: Cells) -> Result<MeshId, MeshError> {
        self.check(mesh)?;
        if cells.cells.is_empty() {
            return Err(MeshError::Empty);
        }
        let places = || mesh.vertices.iter().map(|v| Vec3::from(v.position));
        let low = places().fold(Vec3::INFINITY, Vec3::min);
        let high = places().fold(Vec3::NEG_INFINITY, Vec3::max);
        let center = low.midpoint(high);
        let radius = places().map(|p| p.distance(center)).fold(0.0, f32::max);
        let count: usize = mesh.primitives.iter().map(|p| p.indices.len() / 3).sum();
        let id = self.meshes.len() as u32;
        let materials = mesh.primitives.iter().map(|p| p.material.0);
        let root = self.regolith.add(id, cells, materials);
        self.meshes.push(MeshRecord {
            center: center.into(),
            radius,
            first_bucket: self.buckets.len() as u32,
            bucket_count: 0,
            levels: count as u32,
            cells: root + 1,
            errors: [0.0; detail::LEVELS],
        });
        self.counts.push(0);
        self.changes.geometry = true;
        self.changes.counts = true;
        Ok(MeshId(id))
    }

    /// Lets bones move a mesh. There is one skin for each of its corners.
    ///
    /// # Panics
    ///
    /// If the number of skins is not that of the corners. They have to be the last that were
    /// added.
    fn add_rig(&mut self, mesh: MeshId, skins: &[Skin], rig: Arc<Rig>) {
        let first = self.vertices.len().checked_sub(skins.len());
        let first = first.expect("one skin for each corner") as u32;
        let way = (self.skins.len() as u32).wrapping_sub(first);
        self.skins.extend_from_slice(skins);
        let shaped = None;
        self.rigs.insert(mesh.0, Rigged { rig, way, shaped });
    }

    /// Lets shapes blend on the mesh that was added last. It has so many corners, and a rig.
    fn add_shapes(&mut self, mesh: MeshId, shapes: &shapes::Shapes, corners: usize) {
        let Some(rigged) = self.rigs.get_mut(&mesh.0) else {
            return;
        };
        if shapes.names.is_empty() {
            return;
        }
        let base = self.shapes.len() as u32;
        let first = (self.vertices.len() - corners) as u32;
        let (words, most) = shapes.words(corners, base);
        self.shapes.extend(words);
        rigged.shaped = Some([base.wrapping_sub(first), most.to_bits()]);
    }

    /// The bones of a mesh, if its model has some.
    pub fn rig(&self, mesh: MeshId) -> Option<&Arc<Rig>> {
        self.rigs.get(&mesh.0).map(|r| &r.rig)
    }

    /// What has to be added to the number of a corner to find its [`Skin`], going round at the
    /// end of the numbers. [`Posed`] says where the shader looks for it.
    pub fn skin_way(&self, mesh: MeshId) -> Option<u32> {
        self.rigs.get(&mesh.0).map(|r| r.way)
    }

    /// The two words that stand in front of the weights of a face, for a mesh with shapes that
    /// blend. See [`SceneBuffers::set_faces`].
    pub fn shape_head(&self, mesh: MeshId) -> Option<[u32; 2]> {
        self.rigs.get(&mesh.0)?.shaped
    }

    /// The ball that holds a mesh. What is outside of the view is not drawn.
    pub fn bounds(&self, mesh: MeshId) -> (Vec3, f32) {
        let mesh = &self.meshes[mesh.0 as usize];
        (mesh.center.into(), mesh.radius)
    }

    /// Changes the ball that holds a mesh, for one whose bones reach further than its shape.
    pub fn set_bounds(&mut self, mesh: MeshId, center: Vec3, radius: f32) {
        let mesh = &mut self.meshes[mesh.0 as usize];
        (mesh.center, mesh.radius) = (center.into(), radius);
        self.changes.geometry = true;
    }

    /// Lets an instance have the bones at a place, as [`Posed`] says, or none.
    pub fn set_pose(&mut self, id: InstanceId, pose: Option<Posed>) {
        let mut record = self.instances[id.0 as usize];
        record.pose = pose.map_or(0, |p| p.0);
        self.write(id.0, record);
    }

    /// Places a mesh in the scene. The matrix is relative to the middle of the sector.
    ///
    /// Matrices that mirror are not supported yet: such an instance shows its back.
    pub fn add_instance(&mut self, mesh: MeshId, sector: Sector, matrix: Affine3A) -> InstanceId {
        let slot = self.free.pop().unwrap_or_else(|| {
            self.instances.push(InstanceRecord::default());
            self.changes.is_listed.push(false);
            self.instances.len() as u32 - 1
        });
        self.counts[mesh.0 as usize] += 1;
        self.changes.counts = true;
        let sector = self.sectors.enter(sector);
        self.write(
            slot,
            InstanceRecord {
                rows: rows(matrix),
                mesh: mesh.0,
                sector,
                flags: InstanceRecord::LIVE,
                ..InstanceRecord::default()
            },
        );
        InstanceId(slot)
    }

    /// Moves an instance. Setting the same place again costs the GPU nothing.
    pub fn move_instance(&mut self, id: InstanceId, sector: Sector, matrix: Affine3A) {
        let mut record = self.instances[id.0 as usize];
        record.rows = rows(matrix);
        if self.sectors.list[record.sector as usize] != sector {
            self.sectors.leave(record.sector);
            record.sector = self.sectors.enter(sector);
        }
        self.write(id.0, record);
    }

    /// Removes an instance.
    ///
    /// # Panics
    ///
    /// If it was removed before.
    pub fn remove_instance(&mut self, id: InstanceId) {
        let record = self.instances[id.0 as usize];
        assert_eq!(record.flags, InstanceRecord::LIVE, "removed twice");
        self.counts[record.mesh as usize] -= 1;
        self.sectors.leave(record.sector);
        self.changes.counts = true;
        self.free.push(id.0);
        self.write(id.0, InstanceRecord::default());
    }

    /// How many instances there are.
    pub fn instance_count(&self) -> usize {
        self.instances.len() - self.free.len()
    }

    /// How many draw calls the scene takes: one for each primitive of a mesh, no matter how
    /// many instances there are.
    pub fn draw_count(&self) -> usize {
        self.buckets.len()
    }

    fn write(&mut self, slot: u32, record: InstanceRecord) {
        let index = slot as usize;
        if self.instances[index] == record {
            return;
        }
        self.instances[index] = record;
        if !std::mem::replace(&mut self.changes.is_listed[index], true) {
            self.changes.instances.push(slot);
        }
    }
}

fn rows(matrix: Affine3A) -> [[f32; 4]; 3] {
    let m = matrix.matrix3;
    let t = matrix.translation;
    [
        [m.x_axis.x, m.y_axis.x, m.z_axis.x, t.x],
        [m.x_axis.y, m.y_axis.y, m.z_axis.y, t.y],
        [m.x_axis.z, m.y_axis.z, m.z_axis.z, t.z],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle() -> Mesh {
        let corner = |x, y| Vertex {
            position: [x, y, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0; 2],
        };
        Mesh {
            vertices: vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0)],
            primitives: vec![Primitive {
                indices: vec![0, 1, 2],
                material: MaterialId::default(),
            }],
        }
    }

    #[test]
    fn meshes_that_would_break_the_gpu_are_refused() {
        let mut scene = Scene::default();
        let mut mesh = triangle();
        mesh.primitives[0].indices[2] = 3;
        assert_eq!(scene.add_mesh(&mesh), Err(MeshError::IndexOutOfRange));
        mesh.primitives[0].indices.pop();
        assert_eq!(scene.add_mesh(&mesh), Err(MeshError::IncompleteTriangle));
        mesh.primitives.clear();
        assert_eq!(scene.add_mesh(&mesh), Err(MeshError::Empty));
        let mut mesh = triangle();
        mesh.vertices[0].position[1] = f32::NAN;
        assert_eq!(scene.add_mesh(&mesh), Err(MeshError::NotFinite));
        let mut mesh = triangle();
        mesh.primitives[0].material = MaterialId(7);
        assert_eq!(scene.add_mesh(&mesh), Err(MeshError::UnknownMaterial));
        assert_eq!(scene.draw_count(), 0);
    }

    #[test]
    fn slots_are_reused_and_changes_listed_once() {
        let mut scene = Scene::default();
        let mesh = scene.add_mesh(&triangle()).unwrap();
        let one = scene.add_instance(mesh, Sector::ORIGIN, Affine3A::IDENTITY);
        let two = scene.add_instance(mesh, Sector::ORIGIN, Affine3A::IDENTITY);
        scene.move_instance(two, Sector::ORIGIN, Affine3A::from_translation(Vec3::X));
        assert_eq!(scene.changes.instances, [0, 1]);
        scene.remove_instance(one);
        assert_eq!(scene.instance_count(), 1);
        assert_eq!(
            scene.add_instance(mesh, Sector::ORIGIN, Affine3A::IDENTITY),
            one
        );
        assert_eq!((scene.instance_count(), scene.counts[0]), (2, 2));
        assert_eq!(scene.changes.instances, [0, 1]);
    }

    #[test]
    fn sectors_without_instances_give_up_their_place() {
        let mut scene = Scene::default();
        let mesh = scene.add_mesh(&triangle()).unwrap();
        let [a, b, c] = [1, 2, 3].map(|x| Sector::new(x, 0));
        let one = scene.add_instance(mesh, a, Affine3A::IDENTITY);
        let two = scene.add_instance(mesh, b, Affine3A::IDENTITY);
        scene.move_instance(one, b, Affine3A::IDENTITY);
        assert_eq!(scene.sectors.counts, [0, 2]);
        scene.add_instance(mesh, c, Affine3A::IDENTITY);
        assert_eq!(scene.sectors.list, [c, b]);
        scene.remove_instance(one);
        scene.remove_instance(two);
        assert_eq!(scene.sectors.counts, [1, 0]);
        assert_eq!(scene.sectors.places.len(), 1);
    }
}
