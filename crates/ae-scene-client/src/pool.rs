//! The meshes of the shapes in a scene. Equal ones are shared, and those that nothing uses any
//! more are used again, because the renderer never gives a mesh back.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use ae_core::log;
use ae_ecs::entity::EntityHashMap;
use ae_ecs::prelude::*;
use ae_render::{
    Detail, Material, MaterialId, Mesh, MeshId, MeshInstance, Model, ModelError, Scene,
};
use ae_scene::{Ahead, Arrive, Form, Settings, linear};
use ae_world::glam::Vec3;

use crate::shapes;

/// Nothing for a model.
fn mesh(form: &Form, material: MaterialId) -> Option<Mesh> {
    Some(match form {
        Form::Box => Mesh::cuboid(Vec3::ONE, material),
        Form::Ball => shapes::ball(material),
        Form::Cylinder => shapes::cylinder(material),
        Form::Cone => shapes::cone(material),
        Form::Capsule => shapes::capsule(material),
        Form::Plane => shapes::plane(material),
        Form::Model(_) => return None,
    })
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

    #[cfg(test)]
    pub(crate) fn has(&self, file: &Path) -> bool {
        self.models.keys().any(|(path, ..)| path == file)
    }

    fn dress(
        &mut self,
        scene: &mut Scene,
        form: &Form,
        look: Material,
    ) -> Option<(MeshId, Arc<Mesh>)> {
        let same = |d: &Dress| d.form == *form && d.look == look;
        let dresses = &mut self.dresses;
        let found = dresses.iter().position(same);
        let found = found.or_else(|| dresses.iter().position(|d| d.form == *form && d.users == 0));
        if let Some(i) = found {
            let dress = &mut dresses[i];
            dress.users += 1;
            dress.look = look;
            scene.set_material(dress.material, look);
            return Some((dress.mesh, Arc::clone(&dress.shape)));
        }
        let material = scene.add_material(look);
        let shape = Arc::new(mesh(form, material)?);
        let mesh = scene.add_mesh(&shape).expect("our own shapes are sound");
        dresses.push(Dress {
            form: form.clone(),
            look,
            material,
            mesh,
            shape: Arc::clone(&shape),
            users: 1,
        });
        Some((mesh, shape))
    }

    fn model(
        &mut self,
        scene: &mut Scene,
        folder: &Path,
        name: &str,
        detail: Detail,
    ) -> Option<(MeshId, Arc<Mesh>)> {
        let source = source(folder, name, detail);
        if let Some(known) = self.models.get(&source) {
            return known.clone();
        }
        let read = read(folder, name, detail);
        self.add(scene, source, read)
    }

    fn add(
        &mut self,
        scene: &mut Scene,
        source: Source,
        read: Result<Read, ModelError>,
    ) -> Option<(MeshId, Arc<Mesh>)> {
        let read = read.and_then(|(model, shape)| Ok((scene.add_model(model)?, shape)));
        let read = read
            .inspect_err(|error| log::error!(file = %source.0.display(), "{error}"))
            .ok();
        self.models.insert(source, read.clone());
        read
    }
}

type Read = (Model, Arc<Mesh>);

fn source(folder: &Path, name: &str, detail: Detail) -> Source {
    let path = folder.join(name);
    let changed = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    (path, changed, detail)
}

fn read(folder: &Path, name: &str, detail: Detail) -> Result<Read, ModelError> {
    let model = Model::read(folder.join(name))?;
    let shape = Arc::new(model.mesh().clone());
    // Regolith ones take a while to get ready, so this is done once.
    let kept = name.replace(['/', '\\', ':'], "__") + ".mesh";
    let model = model.kept_in(folder.join(".astra/meshes").join(kept));
    // All that takes long is done here, and not while the picture waits.
    Ok((model.with_detail(detail).ready(), shape))
}

/// Reads the file of a model in another thread, for scenes that are read ahead.
pub(crate) fn needs(world: &World, set: &Settings<'_>, folder: &Path) -> Option<Ahead> {
    if !Form::read(set, folder)?.is_model() || !world.contains_resource::<Scene>() {
        return None;
    }
    let (name, detail) = (set.text("model").to_owned(), detail(set.choice("lod")));
    let source = source(folder, &name, detail);
    let known = world.get_resource::<Meshes>();
    if known.is_some_and(|m| m.models.contains_key(&source)) {
        return None;
    }
    let key = format!("model {name} {detail:?}");
    let folder = folder.to_owned();
    let read = move || -> Arrive {
        let read = read(&folder, &name, detail);
        Box::new(move |world| {
            world.init_resource::<Meshes>();
            world.resource_scope(|world, mut meshes: Mut<Meshes>| {
                if let Some(mut scene) = world.get_resource_mut::<Scene>()
                    && !meshes.models.contains_key(&source)
                {
                    meshes.add(&mut scene, source, read);
                }
            });
        })
    };
    Some(Ahead {
        key,
        read: Box::new(read),
    })
}

/// Gives an entity the shape that a part describes.
pub(crate) fn dress(world: &mut World, entity: Entity, set: &Settings<'_>, folder: &Path) {
    // First, so that a mesh that only this one used is used again.
    undress(world, entity);
    world.init_resource::<Meshes>();
    let found = world.resource_scope(|world, mut meshes: Mut<Meshes>| {
        let mut scene = world.get_resource_mut::<Scene>()?;
        let form = Form::read(set, folder)?;
        let found = if form.is_model() {
            meshes.model(
                &mut scene,
                folder,
                set.text("model"),
                detail(set.choice("lod")),
            )?
        } else {
            let [r, g, b] = linear(set.color("color"));
            let look = Material {
                base_color: [r, g, b, 1.0],
                roughness: set.number("roughness"),
                metallic: set.number("metal"),
                ..Material::default()
            };
            meshes.dress(&mut scene, &form, look)?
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
