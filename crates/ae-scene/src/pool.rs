//! The meshes of the shapes in a scene. Equal ones are shared, and those that nothing uses any
//! more are used again, because the renderer never gives a mesh back.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use ae_core::log;
use ae_ecs::entity::EntityHashMap;
use ae_ecs::prelude::*;
use ae_render::{Detail, Material, MaterialId, Mesh, MeshId, MeshInstance, Model, Scene};
use ae_world::glam::Vec3;

use crate::{Settings, linear, shapes};

/// A form that needs no file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Form {
    Box,
    Ball,
    Cylinder,
    Cone,
    Capsule,
    Plane,
}

impl Form {
    pub const NAMES: &[&str] = &[
        "Box", "Ball", "Cylinder", "Cone", "Capsule", "Plane", "Model",
    ];

    /// None for a model.
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "Box" => Self::Box,
            "Ball" => Self::Ball,
            "Cylinder" => Self::Cylinder,
            "Cone" => Self::Cone,
            "Capsule" => Self::Capsule,
            "Plane" => Self::Plane,
            _ => return None,
        })
    }

    fn mesh(self, material: MaterialId) -> Mesh {
        match self {
            Self::Box => Mesh::cuboid(Vec3::ONE, material),
            Self::Ball => shapes::ball(material),
            Self::Cylinder => shapes::cylinder(material),
            Self::Cone => shapes::cone(material),
            Self::Capsule => shapes::capsule(material),
            Self::Plane => shapes::plane(material),
        }
    }
}

struct Dress {
    form: Form,
    look: Material,
    material: MaterialId,
    mesh: MeshId,
    shape: Arc<Mesh>,
    users: u32,
}

/// A file, when it was changed, and its versions with fewer triangles.
type Source = (PathBuf, Option<SystemTime>, Detail);

/// What `lod` of a shape can be.
pub(crate) const LODS: &[&str] = &[
    "Automatic",
    "From the model",
    "Made by the engine",
    "Regolith",
    "Off",
];

fn detail(name: &str) -> Detail {
    match name {
        "From the model" => Detail::Own,
        "Made by the engine" => Detail::Made,
        "Regolith" => Detail::Regolith,
        "Off" => Detail::Full,
        _ => Detail::Auto,
    }
}

/// The meshes that the shapes of a scene use.
#[derive(Resource, Default)]
pub struct Meshes {
    dresses: Vec<Dress>,
    /// None for files that cannot be used, so that this is said once.
    models: HashMap<Source, Option<(MeshId, Arc<Mesh>)>>,
    of: EntityHashMap<(MeshId, Arc<Mesh>)>,
}

impl Meshes {
    /// The triangles that an entity shows, if it is a shape of a scene.
    pub fn shape(&self, entity: Entity) -> Option<&Arc<Mesh>> {
        self.of.get(&entity).map(|(_, shape)| shape)
    }

    /// The file of the model that an entity shows.
    pub fn file(&self, entity: Entity) -> Option<&Path> {
        let (mesh, _) = self.of.get(&entity)?;
        let is_it = |m: &Option<(MeshId, _)>| m.as_ref().is_some_and(|(id, _)| id == mesh);
        let mut models = self.models.iter();
        models
            .find(|(_, m)| is_it(m))
            .map(|((path, ..), _)| path.as_path())
    }

    /// The name of the form that an entity shows, such as `Box`. Nothing for a model.
    pub fn form(&self, entity: Entity) -> Option<&'static str> {
        let (mesh, _) = self.of.get(&entity)?;
        let dress = self.dresses.iter().find(|d| d.mesh == *mesh)?;
        let names = Form::NAMES.iter();
        names.copied().find(|n| Form::named(n) == Some(dress.form))
    }

    fn dress(&mut self, scene: &mut Scene, form: Form, look: Material) -> (MeshId, Arc<Mesh>) {
        let same = |d: &Dress| d.form == form && d.look == look;
        let dresses = &mut self.dresses;
        let found = dresses.iter().position(same);
        let found = found.or_else(|| dresses.iter().position(|d| d.form == form && d.users == 0));
        if let Some(i) = found {
            let dress = &mut dresses[i];
            dress.users += 1;
            dress.look = look;
            scene.set_material(dress.material, look);
            return (dress.mesh, Arc::clone(&dress.shape));
        }
        let material = scene.add_material(look);
        let shape = Arc::new(form.mesh(material));
        let mesh = scene.add_mesh(&shape).expect("our own shapes are sound");
        dresses.push(Dress {
            form,
            look,
            material,
            mesh,
            shape: Arc::clone(&shape),
            users: 1,
        });
        (mesh, shape)
    }

    fn model(
        &mut self,
        scene: &mut Scene,
        folder: &Path,
        name: &str,
        detail: Detail,
    ) -> Option<(MeshId, Arc<Mesh>)> {
        let path = folder.join(name);
        let changed = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let source = (path, changed, detail);
        if let Some(known) = self.models.get(&source) {
            return known.clone();
        }
        let read = Model::read(&source.0).and_then(|model| {
            let shape = Arc::new(model.mesh().clone());
            // Regolith ones take a while to get ready, so this is done once.
            let kept = name.replace(['/', '\\', ':'], "__") + ".mesh";
            let model = model.kept_in(folder.join(".astra/meshes").join(kept));
            Ok((scene.add_model(model.with_detail(detail))?, shape))
        });
        let read = read
            .inspect_err(|error| log::error!(file = %source.0.display(), "{error}"))
            .ok();
        self.models.insert(source, read.clone());
        read
    }
}

/// Gives an entity the shape that a part describes.
pub(crate) fn dress(world: &mut World, entity: Entity, set: &Settings<'_>, folder: &Path) {
    // First, so that a mesh that only this one used is used again.
    undress(world, entity);
    world.init_resource::<Meshes>();
    let found = world.resource_scope(|world, mut meshes: Mut<Meshes>| {
        let mut scene = world.get_resource_mut::<Scene>()?;
        let found = if let Some(form) = Form::named(set.choice("form")) {
            let [r, g, b] = linear(set.color("color"));
            let look = Material {
                base_color: [r, g, b, 1.0],
                roughness: set.number("roughness"),
                metallic: set.number("metal"),
                ..Material::default()
            };
            meshes.dress(&mut scene, form, look)
        } else {
            let path = set.text("model");
            if path.is_empty() {
                return None;
            }
            meshes.model(&mut scene, folder, path, detail(set.choice("lod")))?
        };
        meshes.of.insert(entity, found.clone());
        Some(found.0)
    });
    if let Some(mesh) = found {
        world.entity_mut(entity).insert(MeshInstance(mesh));
    }
}

/// Takes the shape away again.
pub(crate) fn undress(world: &mut World, entity: Entity) {
    world.entity_mut(entity).remove::<MeshInstance>();
    let Some(mut meshes) = world.get_resource_mut::<Meshes>() else {
        return;
    };
    if let Some((mesh, _)) = meshes.of.remove(&entity)
        && let Some(dress) = meshes.dresses.iter_mut().find(|d| d.mesh == mesh)
    {
        dress.users -= 1;
    }
}
