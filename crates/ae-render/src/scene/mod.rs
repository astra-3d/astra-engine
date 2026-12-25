//! What there is to draw: meshes, materials and instances.
//!
//! [`Scene`] is the description on the CPU. It exists before there is a device, and
//! remembers what has changed. `SceneBuffers` keeps the GPU's copy up to date.

mod buffers;
mod cells;
mod detail;
mod draw;
mod far;
mod grains;
mod kinds;
mod loose;
mod model;
mod others;
mod pack;
mod pick;
mod pose;
mod regolith;
mod shapes;
mod smooth;
mod stream;
mod sync;
mod texture;
mod veil;

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use ae_ecs::prelude::*;
use ae_world::Sector;
use ae_world::glam::{Affine3A, Vec3};
use bytemuck::{Pod, Zeroable};

use detail::Level;
use pack::Packed;
use regolith::RegolithMeshes;

use ae_look::Smooth;
pub use buffers::SceneBuffers;
pub use detail::Detail;
pub use draw::{
    COLOR_FORMAT, COLOR_TEXTURE, CULL_PASS, DEPTH_TEXTURE, OPAQUE_PASS, REST_PASS, SHADOW_PASS,
    SceneGem, SceneStartup, SceneTime, WaitsForKinds,
};
pub use kinds::{Extras, KIND_WGSL, Kind, KindId, Kinds, MAX_KINDS, SURFACE_WGSL};
pub use model::{Model, ModelError};
pub use others::{CastGround, Grounds, Unfinished};
pub use pick::{Hit, Picker};
pub use pose::{Bone, Posed, Rig, Skin};
pub use regolith::{REGOLITH_PASS, RegolithStats, Shows};
pub use sync::{Instances, MeshInstance};
pub(crate) use texture::MAX_TEXTURES;
pub use texture::{Image, ImageError, ImageKind};
pub use veil::{DECAL_PASS, SEE_THROUGH_PASS, VEILS_WGSL, Veils};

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

    /// Whether it can be drawn, if there are so many materials.
    fn check(&self, materials: usize) -> Result<(), MeshError> {
        if self.primitives.is_empty() {
            return Err(MeshError::Empty);
        }
        for primitive in &self.primitives {
            if !primitive.indices.len().is_multiple_of(3) {
                return Err(MeshError::IncompleteTriangle);
            }
            let count = self.vertices.len();
            if primitive.indices.iter().any(|&i| i as usize >= count) {
                return Err(MeshError::IndexOutOfRange);
            }
            if primitive.material.0 as usize >= materials {
                return Err(MeshError::UnknownMaterial);
            }
        }
        let mut places = self.vertices.iter().map(|v| Vec3::from(v.position));
        if !places.all(Vec3::is_finite) {
            return Err(MeshError::NotFinite);
        }
        Ok(())
    }
}

/// How a surface looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    /// Linear red, green, blue and opacity, which only counts for a kind with holes.
    pub base_color: [f32; 4],
    /// Multiplied with the base colour.
    pub base_color_texture: Option<TextureId>,
    /// From 0 for a mirror to 1 for a dull surface.
    pub roughness: f32,
    /// 1 for bare metal, 0 for everything else.
    pub metallic: f32,
    /// Its green is multiplied with the roughness and its blue with the metal, as in glTF.
    pub roughness_metallic_texture: Option<TextureId>,
    /// Bends the surface: red and green are the way to the right and up, as in glTF.
    pub normal_texture: Option<TextureId>,
    /// How much of that is seen.
    pub normal_strength: f32,
    /// What gives it its look. A kind of its own gets the other fields only as long as its shader
    /// is not ready; it has the values of [`Scene::set_words`].
    pub kind: KindId,
}

impl Material {
    fn has_texture(&self) -> bool {
        let textures = [
            self.base_color_texture,
            self.roughness_metallic_texture,
            self.normal_texture,
        ];
        textures.iter().any(Option::is_some)
    }
}

impl Default for Material {
    fn default() -> Self {
        Self {
            base_color: [1.0; 4],
            base_color_texture: None,
            roughness: 0.9,
            metallic: 0.0,
            roughness_metallic_texture: None,
            normal_texture: None,
            normal_strength: 1.0,
            kind: KindId::default(),
        }
    }
}

/// A mesh of a [`Scene`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MeshId(u32);

/// A material of a [`Scene`]. The default one is white.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MaterialId(u32);

impl MaterialId {
    /// Its number, with which a shader finds its words. So one material can have what others read.
    pub fn word(self) -> u32 {
        self.0
    }
}

/// A texture of a [`Scene`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextureId(u32);

impl TextureId {
    /// Its number for [`Scene::set_words`]. 0 is a white texture.
    pub fn word(self) -> u32 {
        self.0
    }
}

/// Instances that were added together, see [`Scene::add_many`]. It cannot be copied, as it is used
/// up when they are removed.
#[derive(Debug, PartialEq, Eq, Hash)]
#[must_use = "without it they cannot be removed again"]
pub struct ManyId(u32);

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
    /// It is one of very many that nobody asks for one by one.
    const MANY: u32 = 2;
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
    /// Where the head of a mesh with cells is and 1, see `pack.rs`, or 0 for one of another kind.
    /// For a head `levels` is the number of its triangles.
    cells: u32,
    /// How far each of them is from the mesh, in metres.
    errors: [f32; detail::LEVELS],
    /// The same for one with loose parts, or 0.
    grains: u32,
    /// The band from which on it is drawn as a whole, and the one that its pieces end with.
    bands: [f32; 2],
    /// It gets smaller on the way to this distance and is gone there. 0 for one that stays.
    reach: f32,
}

impl MeshRecord {
    fn is_regolith(&self) -> bool {
        self.cells > 0 || self.grains > 0
    }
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
    /// Where its values for its kind begin.
    words: u32,
    kind: u32,
    normal_texture: u32,
    normal_strength: f32,
}

impl MaterialRecord {
    fn new(material: &Material, words: u32) -> Self {
        Self {
            base_color: material.base_color,
            texture: material.base_color_texture.map_or(0, |t| t.0),
            roughness: material.roughness.clamp(0.0, 1.0),
            metallic: material.metallic.clamp(0.0, 1.0),
            roughness_metallic_texture: material.roughness_metallic_texture.map_or(0, |t| t.0),
            words,
            kind: material.kind.0,
            normal_texture: material.normal_texture.map_or(0, |t| t.0),
            normal_strength: material.normal_strength,
        }
    }
}

/// A kind of material, and how often it was changed.
#[derive(Debug)]
struct KindOf {
    kind: Kind,
    version: u32,
}

/// The part of a list that has changed.
#[derive(Clone, Debug, Default, PartialEq)]
struct Part(Range<usize>);

impl Part {
    fn add(&mut self, more: Range<usize>) {
        if self.0.is_empty() {
            self.0 = more;
        } else if !more.is_empty() {
            self.0 = self.0.start.min(more.start)..self.0.end.max(more.end);
        }
    }
}

/// Parts of a list that have changed, for when they are far from each other.
#[derive(Debug, Default)]
struct Parts(Vec<Range<usize>>);

impl Parts {
    /// Between parts, so many that did not change are sent too, as another part costs more.
    const GAP: usize = 256;
    /// No more than this, also if nobody ever takes them.
    const MOST: usize = 1 << 16;

    /// All of a list with so many entries.
    fn whole(count: usize) -> Self {
        Self(std::iter::once(0..count).collect())
    }

    fn add(&mut self, more: Range<usize>) {
        match self.0.last_mut() {
            Some(last) if (last.start..=last.end).contains(&more.start) => {
                last.end = last.end.max(more.end);
            }
            _ if more.is_empty() => {}
            _ => self.0.push(more),
        }
        if self.0.len() > Self::MOST {
            let parts = self.take();
            let all = parts[0].start..parts[parts.len() - 1].end;
            self.0 = if parts.len() * 2 > Self::MOST {
                vec![all]
            } else {
                parts
            };
        }
    }

    /// All of them in their order, joined where they are close.
    fn take(&mut self) -> Vec<Range<usize>> {
        let mut parts = std::mem::take(&mut self.0);
        parts.sort_unstable_by_key(|part| part.start);
        parts.dedup_by(|next, last| {
            let is_close = next.start <= last.end + Self::GAP;
            if is_close {
                last.end = last.end.max(next.end);
            }
            is_close
        });
        parts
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
    /// What is known of a mesh, but not its corners.
    meshes: bool,
    /// The draws need another order: there are more, or a material has another kind.
    order: bool,
    materials: Part,
    words: Parts,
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
    /// The same as the shaders read them.
    records: Vec<MaterialRecord>,
    /// What the materials have for their kinds, and how many each has.
    words: Vec<u32>,
    word_counts: Vec<u32>,
    /// Words that nobody uses any more.
    lost_words: usize,
    kinds: Vec<KindOf>,
    /// Taken out when they are sent, since they are large.
    new_images: Vec<texture::Sizes>,
    texture_count: u32,
    meshes: Vec<MeshRecord>,
    buckets: Vec<Bucket>,
    regolith: RegolithMeshes,
    /// Live instances of each mesh.
    counts: Vec<u32>,
    instances: Vec<InstanceRecord>,
    free: Vec<u32>,
    /// The slots of those that were added together, by the [`ManyId`].
    many: Vec<Vec<u32>>,
    free_many: Vec<u32>,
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
    /// For so many instances. At least one.
    fn enter(&mut self, sector: Sector, count: u32) -> u32 {
        let place = *self.places.entry(sector).or_insert_with(|| {
            self.free.pop().unwrap_or_else(|| {
                self.list.push(sector);
                self.counts.push(0);
                self.list.len() as u32 - 1
            })
        });
        self.list[place as usize] = sector;
        self.counts[place as usize] += count;
        place
    }

    fn leave(&mut self, place: u32, count: u32) {
        let left = &mut self.counts[place as usize];
        *left -= count;
        if *left == 0 {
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
            records: vec![MaterialRecord::new(&Material::default(), 0)],
            words: vec![0],
            word_counts: vec![0],
            lost_words: 0,
            kinds: vec![KindOf {
                kind: Kind::plain(),
                version: 0,
            }],
            new_images: vec![Image::WHITE.into()],
            texture_count: 1,
            meshes: Vec::new(),
            buckets: Vec::new(),
            regolith: RegolithMeshes::default(),
            counts: Vec::new(),
            instances: Vec::new(),
            free: Vec::new(),
            many: Vec::new(),
            free_many: Vec::new(),
            sectors: Sectors::default(),
            changes: Changes {
                materials: Part(0..1),
                words: Parts::whole(1),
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
        self.add_sizes(image.into())
    }

    /// For a sound image, whose smaller versions may be there already.
    fn add_sizes(&mut self, sizes: texture::Sizes) -> Result<TextureId, ImageError> {
        if self.texture_count == MAX_TEXTURES {
            return Err(ImageError::TooMany);
        }
        self.new_images.push(sizes);
        self.texture_count += 1;
        Ok(TextureId(self.texture_count - 1))
    }

    /// Adds a kind of material, or nothing if there are [`MAX_KINDS`] already. Its shader is made
    /// beside the game.
    pub fn add_kind(&mut self, kind: Kind) -> Option<KindId> {
        if self.kinds.len() >= MAX_KINDS {
            return None;
        }
        self.kinds.push(KindOf { kind, version: 1 });
        Some(KindId(self.kinds.len() as u32 - 1))
    }

    /// The kind of a material, and what it is.
    ///
    /// # Panics
    ///
    /// If the material is from another scene.
    pub fn look_of(&self, material: MaterialId) -> (KindId, &Kind) {
        let kind = self.materials[material.0 as usize].kind;
        (kind, &self.kinds[kind.0 as usize].kind)
    }

    /// The plain kind with holes where the opacity is less than `cut`, seen from both sides, such
    /// as for leaves. None if there is no room for another kind.
    pub fn holes_kind(&mut self, cut: f32) -> Option<KindId> {
        self.known_kind(Kind::with_holes(cut))
    }

    /// The plain kind that things are seen through, as much as its opacity says. None if there is no
    /// room for another kind.
    pub fn see_through_kind(&mut self, both_sides: bool) -> Option<KindId> {
        self.known_kind(Kind::clear(both_sides))
    }

    fn known_kind(&mut self, kind: Kind) -> Option<KindId> {
        let known = self.kinds.iter().position(|k| k.kind == kind);
        known.map_or_else(|| self.add_kind(kind), |known| Some(KindId(known as u32)))
    }

    /// Changes how everything of a kind looks. Until the new shader is ready, the old one is
    /// drawn. Words that it needs have to be set before.
    ///
    /// # Panics
    ///
    /// If it is the plain kind, or from another scene.
    pub fn set_kind(&mut self, id: KindId, kind: Kind) {
        assert_ne!(id, KindId::default(), "the plain kind stays as it is");
        let now = &mut self.kinds[id.0 as usize];
        if now.kind != kind {
            // Those with holes are drawn last, and Regolith meshes have to know the rest.
            let what = |k: &Kind| (k.holes, k.both_sides, k.reach > 0.0);
            self.changes.order |= what(&now.kind) != what(&kind);
            now.kind = kind;
            now.version = now.version.wrapping_add(1).max(1);
        }
    }

    /// Adds a material.
    ///
    /// # Panics
    ///
    /// If its kind is from another scene.
    pub fn add_material(&mut self, material: Material) -> MaterialId {
        assert!(
            (material.kind.0 as usize) < self.kinds.len(),
            "unknown kind"
        );
        let id = self.materials.len();
        // The rest of the bits are for the kind and what is special about it.
        assert!(id < 1 << 22, "too many materials");
        self.changes.materials.add(id..id + 1);
        self.records.push(MaterialRecord::new(&material, 0));
        self.word_counts.push(0);
        self.materials.push(material);
        MaterialId(id as u32)
    }

    /// Changes how everything with this material looks.
    ///
    /// # Panics
    ///
    /// If the material or its kind is from another scene.
    pub fn set_material(&mut self, id: MaterialId, material: Material) {
        assert!(
            (material.kind.0 as usize) < self.kinds.len(),
            "unknown kind"
        );
        let at = id.0 as usize;
        let now = &mut self.materials[at];
        if *now != material {
            self.changes.order |= now.kind != material.kind;
            *now = material;
            let words = self.records[at].words;
            self.records[at] = MaterialRecord::new(&material, words);
            self.changes.materials.add(at..at + 1);
        }
    }

    /// Sets what a material has for its kind: decimal numbers as their bits, and textures as
    /// [`TextureId::word`].
    ///
    /// # Panics
    ///
    /// If the material is from another scene.
    pub fn set_words(&mut self, id: MaterialId, words: &[u32]) {
        let at = id.0 as usize;
        let (first, count) = (
            self.records[at].words as usize,
            self.word_counts[at] as usize,
        );
        if self.words[first..first + count] == *words {
            return;
        }
        if words.len() <= count {
            self.words[first..first + words.len()].copy_from_slice(words);
            self.changes.words.add(first..first + words.len());
            return;
        }
        self.lost_words += count;
        self.word_counts[at] = 0;
        if self.lost_words > 1024 && self.lost_words * 2 > self.words.len() {
            self.pack_words();
        }
        let first = self.words.len();
        self.words.extend_from_slice(words);
        self.word_counts[at] = words.len() as u32;
        self.records[at].words = first as u32;
        self.changes.words.add(first..self.words.len());
        self.changes.materials.add(at..at + 1);
    }

    /// Changes some of the words that a material has, from `at` on. Only those are sent.
    ///
    /// # Panics
    ///
    /// If the material is from another scene, or does not have so many words.
    pub fn change_words(&mut self, id: MaterialId, at: usize, words: &[u32]) {
        let count = self.word_counts[id.0 as usize] as usize;
        assert!(at + words.len() <= count, "words that are not there");
        let first = self.records[id.0 as usize].words as usize + at;
        self.words[first..first + words.len()].copy_from_slice(words);
        self.changes.words.add(first..first + words.len());
    }

    /// Leaves out the words that nobody uses.
    fn pack_words(&mut self) {
        let old = std::mem::replace(&mut self.words, vec![0]);
        for (record, count) in self.records.iter_mut().zip(&self.word_counts) {
            let own = &old[record.words as usize..][..*count as usize];
            record.words = if own.is_empty() {
                0
            } else {
                self.words.len() as u32
            };
            self.words.extend_from_slice(own);
        }
        self.lost_words = 0;
        self.changes.words = Parts::whole(self.words.len());
        self.changes.materials = Part(0..self.records.len());
    }

    /// The same mesh with other materials for its primitives, or the last of them for the rest.
    /// It shares all triangles, so it costs next to nothing.
    ///
    /// # Panics
    ///
    /// If there are no materials, or something is from another scene.
    pub fn dress(&mut self, mesh: MeshId, materials: &[MaterialId]) -> MeshId {
        let last = materials.last().expect("a mesh needs a material").0;
        assert!(
            materials
                .iter()
                .all(|m| (m.0 as usize) < self.materials.len())
        );
        let of = |part: usize| materials.get(part).map_or(last, |m| m.0);
        let id = self.meshes.len() as u32;
        let mut record = self.meshes[mesh.0 as usize];
        if record.is_regolith() {
            record.first_bucket = self.regolith.share(id, mesh.0, of);
        } else {
            let first = record.first_bucket as usize;
            let parts = record.bucket_count as usize;
            let all = first..first + parts * (record.levels as usize + 1);
            record.first_bucket = self.buckets.len() as u32;
            for (i, bucket) in all.enumerate() {
                let indices = self.buckets[bucket].indices.clone();
                self.buckets.push(Bucket {
                    mesh: id,
                    indices,
                    material: of(i % parts),
                });
            }
        }
        self.meshes.push(record);
        if let Some(rigged) = self.rigs.get(&mesh.0).cloned() {
            self.rigs.insert(id, rigged);
        }
        self.counts.push(0);
        self.changes.order = true;
        self.changes.counts = true;
        MeshId(id)
    }

    /// The materials of the primitives of a mesh, as [`dress`](Self::dress) takes them.
    pub fn materials(&self, mesh: MeshId) -> Vec<MaterialId> {
        let record = &self.meshes[mesh.0 as usize];
        if record.is_regolith() {
            let all = self.regolith.materials_of(mesh.0).iter();
            return all.map(|m| MaterialId(*m)).collect();
        }
        let first = record.first_bucket as usize;
        let all = &self.buckets[first..first + record.bucket_count as usize];
        all.iter().map(|b| MaterialId(b.material)).collect()
    }

    fn kind_of(&self, material: u32) -> usize {
        self.materials[material as usize].kind.0 as usize
    }

    /// Adds a mesh.
    ///
    /// # Errors
    ///
    /// Refuses a mesh that the GPU could not draw.
    pub fn add_mesh(&mut self, mesh: &Mesh) -> Result<MeshId, MeshError> {
        self.check(mesh)?;
        let levels = detail::levels(&mesh.vertices, &[], &self.parts(mesh));
        self.add_skinned(mesh, &[], &levels)
    }

    fn parts<'a>(&self, mesh: &'a Mesh) -> Vec<detail::Part<'a>> {
        let parts = mesh.primitives.iter().map(|primitive| {
            let material = &self.materials[primitive.material.0 as usize];
            detail::Part {
                indices: &primitive.indices,
                // Any kind may look at the coordinates.
                has_texture: material.has_texture() || material.kind != KindId::default(),
                both_sides: self.kinds[material.kind.0 as usize].kind.both_sides,
                opacity: None,
            }
        });
        parts.collect()
    }

    fn check(&self, mesh: &Mesh) -> Result<(), MeshError> {
        mesh.check(self.materials.len())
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
            grains: 0,
            bands: [0.0; 2],
            reach: 0.0,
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
        self.changes.order = true;
        self.changes.counts = true;
        Ok(MeshId(id))
    }

    /// Draws [`Detail::Regolith`] meshes also where something is in front of them, or leaves them
    /// out there, as at first. The picture is the same. For tests and measurements.
    pub fn draw_hidden(&mut self, all: bool) {
        self.regolith.hides = !all;
    }

    /// How many bytes of the GPU's memory [`Detail::Regolith`] meshes may use together, 256 MB at
    /// first. If more would be needed for what is seen, all of them are drawn a little coarser. A
    /// buffer that is larger already stays, and only what is in it gets less.
    pub fn set_regolith_budget(&mut self, bytes: u64) {
        self.regolith.budget = bytes;
    }

    /// Adds a sound mesh that is drawn without levels, see [`Detail::Regolith`].
    fn add_cells(&mut self, mesh: &Mesh, cells: Arc<Packed>) -> Result<MeshId, MeshError> {
        if cells.cells.is_empty() && !cells.has_leaves() {
            return Err(MeshError::Empty);
        }
        let bands = cells.bands();
        let is_there = [!cells.cells.is_empty(), cells.has_leaves()];
        let places = || mesh.vertices.iter().map(|v| Vec3::from(v.position));
        let low = places().fold(Vec3::INFINITY, Vec3::min);
        let high = places().fold(Vec3::NEG_INFINITY, Vec3::max);
        let center = low.midpoint(high);
        let radius = places().map(|p| p.distance(center)).fold(0.0, f32::max);
        let count: usize = mesh.primitives.iter().map(|p| p.indices.len() / 3).sum();
        let id = self.meshes.len() as u32;
        let materials = mesh.primitives.iter().map(|p| p.material.0);
        let materials = self.regolith.add_materials(materials);
        let first_bucket = materials.start as u32;
        self.regolith.add(id, cells, materials);
        // The GPU's copy tells later where they are.
        let [cells, grains] = is_there.map(u32::from);
        self.meshes.push(MeshRecord {
            center: center.into(),
            radius,
            // Its materials; it has no buckets.
            first_bucket,
            bucket_count: 0,
            levels: count as u32,
            cells,
            errors: [0.0; detail::LEVELS],
            grains,
            bands,
            reach: 0.0,
        });
        self.counts.push(0);
        self.changes.geometry = true;
        self.changes.order = true;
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

    /// Lets everything with this mesh get smaller on the way to a distance in metres, and be gone
    /// there, so that it can be added and removed behind it without anybody seeing it. It begins
    /// at four fifths of the way. None for a mesh that is drawn at any distance.
    pub fn set_reach(&mut self, mesh: MeshId, reach: Option<f32>) {
        let mesh = &mut self.meshes[mesh.0 as usize];
        let reach = reach.map_or(0.0, |reach| reach.max(1e-3));
        if mesh.reach != reach {
            mesh.reach = reach;
            self.changes.meshes = true;
        }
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
        let slot = self.free_slot();
        self.counts[mesh.0 as usize] += 1;
        self.changes.counts = true;
        let sector = self.sectors.enter(sector, 1);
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
            self.sectors.leave(record.sector, 1);
            record.sector = self.sectors.enter(sector, 1);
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
        self.sectors.leave(record.sector, 1);
        self.changes.counts = true;
        self.free.push(id.0);
        self.write(id.0, InstanceRecord::default());
    }

    fn free_slot(&mut self) -> u32 {
        self.free.pop().unwrap_or_else(|| {
            self.instances.push(InstanceRecord::default());
            self.changes.is_listed.push(false);
            self.instances.len() as u32 - 1
        })
    }

    /// Places very many things that stay where they are and are nobody's entity, such as the
    /// plants of a page of land. The matrices are relative to the middle of the sector, and may
    /// not mirror. Rays of [`cast`](Self::cast) and [`Picker`] go through them.
    ///
    /// ```
    /// # use ae_render::{Material, Mesh, Scene};
    /// # use ae_world::{Sector, glam::{Affine3A, Vec3}};
    /// # let mut scene = Scene::default();
    /// # let grass = Mesh::cuboid(Vec3::ONE, scene.add_material(Material::default()));
    /// # let grass = scene.add_mesh(&grass).unwrap();
    /// // It is gone at 80 m, so a page can come and go behind that without a jump.
    /// scene.set_reach(grass, Some(80.0));
    /// let places = (0..1000).map(|i| Vec3::new(i as f32, 0.0, 0.0));
    /// let all: Vec<_> = places.map(|p| (grass, Affine3A::from_translation(p))).collect();
    /// let page = scene.add_many(Sector::ORIGIN, &all);
    /// scene.remove_many(page);
    /// ```
    ///
    /// # Panics
    ///
    /// If a mesh is from another scene.
    pub fn add_many(&mut self, sector: Sector, all: &[(MeshId, Affine3A)]) -> ManyId {
        let mut slots = Vec::with_capacity(all.len());
        if !all.is_empty() {
            let place = self.sectors.enter(sector, all.len() as u32);
            self.changes.counts = true;
            for (mesh, matrix) in all {
                self.counts[mesh.0 as usize] += 1;
                let slot = self.free_slot();
                let record = InstanceRecord {
                    rows: rows(*matrix),
                    mesh: mesh.0,
                    sector: place,
                    flags: InstanceRecord::LIVE | InstanceRecord::MANY,
                    pose: 0,
                };
                self.write(slot, record);
                slots.push(slot);
            }
        }
        let id = self.free_many.pop().unwrap_or_else(|| {
            self.many.push(Vec::new());
            self.many.len() as u32 - 1
        });
        self.many[id as usize] = slots;
        ManyId(id)
    }

    /// Removes all that were added together.
    pub fn remove_many(&mut self, id: ManyId) {
        let slots = std::mem::take(&mut self.many[id.0 as usize]);
        if let Some(first) = slots.first() {
            let place = self.instances[*first as usize].sector;
            self.sectors.leave(place, slots.len() as u32);
            self.changes.counts = true;
        }
        for &slot in &slots {
            self.counts[self.instances[slot as usize].mesh as usize] -= 1;
            self.write(slot, InstanceRecord::default());
        }
        self.free.extend(slots.iter().rev());
        self.free_many.push(id.0);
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
    fn many_come_and_go_together() {
        let mut scene = Scene::default();
        let [one, two] = [0, 1].map(|_| scene.add_mesh(&triangle()).unwrap());
        let alone = scene.add_instance(one, Sector::ORIGIN, Affine3A::IDENTITY);
        let page = |count: u16| -> Vec<_> {
            let place = |i| Affine3A::from_translation(Vec3::X * f32::from(i));
            let mesh = |i| if i % 3 == 0 { two } else { one };
            (0..count).map(|i| (mesh(i), place(i))).collect()
        };
        let sector = Sector { x: 3, z: -4 };
        let first = scene.add_many(Sector::ORIGIN, &page(300));
        let second = scene.add_many(sector, &page(30));
        let none = scene.add_many(sector, &[]);
        assert_eq!(scene.instance_count(), 331);
        assert_eq!(scene.counts, [1 + 200 + 20, 100 + 10]);
        scene.remove_many(second);
        assert_eq!(scene.sectors.places.len(), 1, "nobody is there any more");
        // Its places are used again, and nothing grows.
        let second = scene.add_many(sector, &page(30));
        assert_eq!(scene.instances.len(), 331);
        for id in [first, none, second] {
            scene.remove_many(id);
        }
        assert_eq!(
            (scene.instance_count(), &scene.counts[..]),
            (1, &[1, 0][..])
        );
        assert_eq!(scene.sectors.counts[0], 1);
        scene.remove_instance(alone);
        assert_eq!(scene.instance_count(), 0);
        assert_eq!(scene.many.len(), 3);
    }

    #[test]
    fn far_changes_are_sent_one_by_one_and_close_ones_together() {
        let mut parts = Parts::default();
        for start in [9_000, 0, 8, 5_000, 100] {
            parts.add(start..start + 8);
        }
        parts.add(3..3);
        assert_eq!(parts.take(), [0..108, 5_000..5_008, 9_000..9_008]);
        assert!(parts.take().is_empty());
        for i in 0..Parts::MOST * 3 {
            parts.add(i * 1_000..i * 1_000 + 1);
        }
        assert!(parts.0.len() <= Parts::MOST);
        let all = parts.take();
        assert_eq!(all[0].start, 0);
        assert_eq!(all[all.len() - 1].end, (Parts::MOST * 3 - 1) * 1_000 + 1);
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
