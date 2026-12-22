//! Models from glTF 2.0 files.
//!
//! Read: the triangles of all nodes, base colours, roughness and metal, with textures. Not
//! read yet: normal maps, light that surfaces give off, transparency, vertex colours, bones
//! and animations. The asset pipeline replaces this at run time later.

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use ae_world::glam::{Mat3, Mat4, Vec3};
use gltf::image::Format;
use gltf::mesh::Mode;

use super::{
    Image, ImageError, ImageKind, Material, MaterialId, Mesh, MeshError, MeshId, Primitive, Scene,
    TextureId, Vertex,
};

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
    images: Vec<Image>,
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
        };
        let scene = document
            .default_scene()
            .or_else(|| document.scenes().next())
            .ok_or(ModelError::Damaged("it has no scene"))?;
        let mut nodes: Vec<_> = scene.nodes().map(|node| (node, Mat4::IDENTITY)).collect();
        let mut left = document.nodes().len();
        while let Some((node, parent)) = nodes.pop() {
            // Each node has one parent at most, so more visits than nodes mean a circle.
            left = left
                .checked_sub(1)
                .ok_or(ModelError::Damaged("its nodes form a circle"))?;
            let matrix = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
            for primitive in node.mesh().iter().flat_map(gltf::Mesh::primitives) {
                reader.add(&primitive, matrix)?;
            }
            nodes.extend(node.children().map(|child| (child, matrix)));
        }
        Ok(reader.model)
    }

    /// The shape. Its materials belong to the model and not to a scene.
    pub fn mesh(&self) -> &Mesh {
        &self.mesh
    }
}

struct Reader {
    buffers: Vec<gltf::buffer::Data>,
    images: Vec<gltf::image::Data>,
    model: Model,
    /// The primitive for each material of the file; `None` is its default material.
    primitives: HashMap<Option<usize>, usize>,
    /// The place of each image of the file that is in use.
    textures: HashMap<(usize, ImageKind), TextureId>,
}

impl Reader {
    fn add(&mut self, primitive: &gltf::Primitive<'_>, matrix: Mat4) -> Result<(), ModelError> {
        if primitive.mode() != Mode::Triangles {
            return Err(ModelError::Unsupported("points, lines, strips or fans"));
        }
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
        if !indices.len().is_multiple_of(3) {
            return Err(ModelError::Mesh(MeshError::IncompleteTriangle));
        }
        if indices.iter().any(|&i| i as usize >= positions.len()) {
            return Err(ModelError::Mesh(MeshError::IndexOutOfRange));
        }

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
        if let Some(normals) = normals {
            let normal = |i: usize| normals.get(i).copied().unwrap_or(Vec3::Y);
            vertices.extend((0..positions.len()).map(|i| vertex(i, normal(i))));
        } else {
            // Without normals each triangle is flat, so none can share a corner.
            for triangle in indices.as_chunks::<3>().0 {
                let [a, b, c] = triangle.map(|i| positions[i as usize]);
                let normal = (b - a).cross(c - a).normalize_or(Vec3::Y);
                vertices.extend(triangle.map(|i| vertex(i as usize, normal)));
            }
            indices = (0..indices.len() as u32).collect();
        }
        if matrix.determinant() < 0.0 {
            // A mirror turns triangles inside out.
            for triangle in indices.as_chunks_mut::<3>().0 {
                triangle.swap(1, 2);
            }
        }
        let target = &mut self.model.mesh.primitives[place].indices;
        target.extend(indices.iter().map(|i| first + i));
        Ok(())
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
        };
        self.model.materials.push(material_here);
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
        self.model.images.push(Image {
            size: [data.width, data.height],
            pixels: pixels(data)?,
            kind,
        });
        self.textures.insert((index, kind), id);
        Ok(id)
    }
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

impl Scene {
    /// Adds the shape, the materials and the textures of a model.
    ///
    /// # Errors
    ///
    /// If the shape cannot be drawn, or there is no room for the textures. Textures and
    /// materials that were added before the error stay, unused.
    pub fn add_model(&mut self, model: Model) -> Result<MeshId, ModelError> {
        let textures = model
            .images
            .into_iter()
            .map(|image| self.add_texture(image))
            .collect::<Result<Vec<_>, _>>()
            .map_err(ModelError::Image)?;
        let here = |id: Option<TextureId>| id.map(|id| textures[id.0 as usize]);
        let materials: Vec<_> = model
            .materials
            .into_iter()
            .map(|material| {
                self.add_material(Material {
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
        self.add_mesh(&mesh).map_err(ModelError::Mesh)
    }
}
