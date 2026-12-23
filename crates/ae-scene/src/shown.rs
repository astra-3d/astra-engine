//! From a scene file to entities.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use ae_app::{App, FixedUpdate, Gem, GemInfo, Startup, Update, gem_info};
use ae_core::log;
use ae_ecs::name::Name;
use ae_ecs::prelude::*;
use ae_render::Sun;
use ae_world::glam::{Affine3A, Vec3};
use ae_world::{Sector, Transform, WorldGem};

use crate::builtin::{self, SunPart};
use crate::family::{self, Child, Follow};
use crate::{ObjectId, Part, PartKinds, SceneFile};

/// The object of the scene file that an entity is.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FromScene(pub ObjectId);

/// Which entities [`show`] has made, and from what.
#[derive(Resource, Default)]
pub struct Shown {
    entries: HashMap<ObjectId, Entry>,
    pub(crate) file: SceneFile,
    pub(crate) folder: PathBuf,
}

/// The parts of an object that an entity has now.
#[derive(Component, Default)]
struct Parts(Vec<Part>);

struct Entry {
    entity: Entity,
    name: String,
    world: Affine3A,
    parent: Option<ObjectId>,
}

impl Shown {
    /// The entity of an object, if the object is on.
    pub fn entity(&self, id: ObjectId) -> Option<Entity> {
        self.entries.get(&id).map(|e| e.entity)
    }

    /// The scene that is shown.
    pub fn file(&self) -> &SceneFile {
        &self.file
    }
}

/// Brings the entities of a world in step with a scene: it adds, changes and removes only what
/// is different from the last time. `folder` is where the paths of files begin.
pub fn show(world: &mut World, file: &SceneFile, folder: &Path) {
    world.init_resource::<PartKinds>();
    let mut shown = std::mem::take(&mut *world.get_resource_or_init::<Shown>());
    let kinds = world.resource::<PartKinds>().clone();
    let tree = file.tree();
    let there: HashSet<ObjectId> = (tree.iter())
        .filter(|b| b.is_on)
        .map(|b| b.object.id)
        .collect();
    shown.entries.retain(|id, entry| {
        let stays = there.contains(id);
        if !stays && world.get_entity(entry.entity).is_ok() {
            strip(world, Some(&kinds), entry.entity);
            world.despawn(entry.entity);
        }
        stays
    });
    for branch in tree.iter().filter(|b| b.is_on) {
        let object = branch.object;
        let entry = shown.entries.entry(object.id).or_insert_with(|| Entry {
            entity: world.spawn(FromScene(object.id)).id(),
            name: String::new(),
            // Not a place, so that the first one is new.
            world: Affine3A::ZERO,
            parent: None,
        });
        let entity = entry.entity;
        // What the game has taken away stays away, until it is turned off and on again.
        if world.get_entity(entity).is_err() {
            continue;
        }
        if entry.name != object.name {
            entry.name.clone_from(&object.name);
            world
                .entity_mut(entity)
                .insert(Name::new(object.name.clone()));
        }
        let mut is_moved = false;
        if entry.world != branch.world {
            entry.world = branch.world;
            let place = family::place(branch.world, Sector::ORIGIN);
            world.entity_mut(entity).insert(place);
            is_moved = true;
        }
        if is_moved || entry.parent != object.parent {
            entry.parent = object.parent;
            let above = object.parent.and_then(|p| shown.entity(p));
            match above {
                Some(above) => {
                    let local = object.place.matrix();
                    let child = Child::of(above, branch.depth, local);
                    world.entity_mut(entity).insert(child);
                }
                None => {
                    world.entity_mut(entity).remove::<Child>();
                }
            }
        }
        let is_on = |p: &&Part| !p.off;
        let new = object.parts.iter().filter(is_on);
        let now = world.get::<Parts>(entity);
        if now.map_or(&[][..], |p| &p.0).iter().eq(new.clone()) {
            continue;
        }
        let new = new.cloned().collect();
        dress(world, &kinds, entity, new, &object.name, folder);
    }
    let suns = tree.iter().filter_map(|b| shown.entity(b.object.id));
    set_sun(world, suns.collect());
    shown.file = file.clone();
    shown.folder = folder.into();
    world.insert_resource(shown);
}

/// Gives an entity these parts instead of those that it has.
pub(crate) fn dress(
    world: &mut World,
    kinds: &PartKinds,
    entity: Entity,
    new: Vec<Part>,
    name: &str,
    folder: &Path,
) {
    let old = world
        .entity_mut(entity)
        .take::<Parts>()
        .unwrap_or_default()
        .0;
    for part in &old {
        if !new.iter().any(|p| p.kind == part.kind)
            && let Some(kind) = kinds.get(&part.kind)
        {
            kind.remove(world, entity);
        }
    }
    for part in new.iter().filter(|p| !old.contains(p)) {
        match kinds.get(&part.kind) {
            Some(kind) => kind.build(world, entity, part, folder),
            None => log::warn!(
                object = name,
                part = part.kind,
                "the project has no such part"
            ),
        }
    }
    if let Ok(mut entity) = world.get_entity_mut(entity) {
        entity.insert(Parts(new));
    }
}

/// Takes all parts of an entity away.
pub(crate) fn strip(world: &mut World, kinds: Option<&PartKinds>, entity: Entity) {
    let parts = world.get_entity_mut(entity).ok();
    let parts = parts
        .and_then(|mut e| e.take::<Parts>())
        .unwrap_or_default();
    for part in parts.0 {
        if let Some(kind) = kinds.and_then(|k| k.get(&part.kind))
            && world.get_entity(entity).is_ok()
        {
            kind.remove(world, entity);
        }
    }
}

/// The first sun of a scene is the sun of the world. Without one there is only a little light.
fn set_sun(world: &mut World, objects: Vec<Entity>) {
    if !world.contains_resource::<Sun>() {
        return;
    }
    let sun = objects.into_iter().find_map(|entity| {
        let part = world.get::<SunPart>(entity)?;
        let turn = world.get::<Transform>(entity)?.rotation;
        Some(Sun {
            direction: turn * Vec3::Z,
            color: part.color,
            ambient: part.sky,
        })
    });
    let sun = sun.unwrap_or(Sun {
        color: [0.0; 3],
        ambient: [0.02, 0.025, 0.03],
        ..Sun::default()
    });
    // A change is something that others react to.
    if *world.resource::<Sun>() != sun {
        world.insert_resource(sun);
    }
}

/// Lets an application use scene files, and shows one when it starts.
#[derive(Clone, Debug, Default)]
pub struct SceneFileGem {
    scene: Option<PathBuf>,
    folder: PathBuf,
}

impl SceneFileGem {
    /// Shows a scene when the application starts. Files that it names are looked for in the
    /// folder in which the application runs.
    pub fn open(path: impl Into<PathBuf>) -> Self {
        Self {
            scene: Some(path.into()),
            ..Self::default()
        }
    }

    /// Looks for files in a folder.
    #[must_use]
    pub fn in_folder(mut self, folder: impl Into<PathBuf>) -> Self {
        self.folder = folder.into();
        self
    }
}

impl Gem for SceneFileGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        // What the project has added stays, also if it uses the same key.
        let own = app.world_mut().remove_resource::<PartKinds>();
        builtin::add(app);
        for kind in own.iter().flat_map(PartKinds::iter) {
            app.world_mut()
                .resource_mut::<PartKinds>()
                .add(kind.clone());
        }
        app.init_resource::<Shown>();
        WorldGem.build(app);
        let follow = || family::follow.run_if(family::is_needed).in_set(Follow);
        app.add_systems(FixedUpdate, follow())
            .add_systems(Update, follow());
        let Some(scene) = &self.scene else { return };
        let (path, folder) = (self.folder.join(scene), self.folder.clone());
        app.add_systems(Startup, move |world: &mut World| {
            match SceneFile::read(&path) {
                Ok(file) => show(world, &file, &folder),
                Err(error) => log::error!(file = %path.display(), "{error}"),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CAMERA, LIGHT, Meshes, Place, SHAPE, SUN, Value};
    use ae_render::{Camera, MeshInstance, PointLight, Scene, SceneGem, SpotLight};

    fn app() -> App {
        let mut app = App::new();
        app.add_gem(SceneFileGem::default()).add_gem(SceneGem);
        app.build().unwrap();
        app
    }

    #[test]
    fn a_world_follows_its_file() {
        let mut app = app();
        let world = app.world_mut();
        let mut file = SceneFile::default();
        let house = file.add("House", None, vec![Part::new(SHAPE)]);
        let lamp = file.add("Lamp", Some(house), vec![Part::new(LIGHT)]);
        file.get_mut(house).unwrap().place = Place::at([2000.0, 0.0, 0.0]);
        file.get_mut(lamp).unwrap().place = Place::at([0.0, 3.0, 0.0]);
        show(world, &file, Path::new(""));
        let entity = |world: &World, id| world.resource::<Shown>().entity(id);
        let (h, l) = (entity(world, house).unwrap(), entity(world, lamp).unwrap());
        assert!(world.get::<MeshInstance>(h).is_some());
        assert_eq!(*world.get::<Sector>(l).unwrap(), Sector::new(2, 0));
        assert_eq!(world.get::<Transform>(l).unwrap().translation.y, 3.0);

        // A change keeps the entity, and the other kind of light replaces the first.
        file.get_mut(lamp).unwrap().parts[0] =
            Part::new(LIGHT).with("shines", Value::Text("In a cone".into()));
        show(world, &file, Path::new(""));
        assert_eq!(entity(world, lamp), Some(l));
        assert!(world.get::<SpotLight>(l).is_some() && world.get::<PointLight>(l).is_none());

        file.get_mut(house).unwrap().off = true;
        show(world, &file, Path::new(""));
        assert!(entity(world, lamp).is_none() && world.get_entity(h).is_err());
    }

    #[test]
    fn changing_a_colour_does_not_make_meshes_without_end() {
        let mut app = app();
        let world = app.world_mut();
        let mut file = SceneFile::default();
        let id = file.add("Box", None, vec![Part::new(SHAPE)]);
        file.add("Other", None, vec![Part::new(SHAPE)]);
        for i in 0..50 {
            let color = Value::Vector([i as f32 / 50.0, 0.0, 0.0]);
            file.get_mut(id).unwrap().parts[0] = Part::new(SHAPE).with("color", color);
            show(world, &file, Path::new(""));
        }
        assert_eq!(world.resource::<Scene>().draw_count(), 2);
        let entity = world.resource::<Shown>().entity(id).unwrap();
        assert!(world.resource::<Meshes>().shape(entity).is_some());
    }

    #[test]
    fn the_sun_and_the_camera_come_from_the_file() {
        let mut app = app();
        let world = app.world_mut();
        let mut file = SceneFile::default();
        let sun = file.add("Sun", None, vec![Part::new(SUN)]);
        let camera = file.add("Camera", None, vec![Part::new(CAMERA)]);
        // Straight down.
        file.get_mut(sun).unwrap().place.rotation = [-90.0, 0.0, 0.0];
        show(world, &file, Path::new(""));
        assert!(world.resource::<Sun>().direction.dot(Vec3::Y) > 0.999);
        let entity = world.resource::<Shown>().entity(camera).unwrap();
        assert_eq!(*world.get::<Camera>(entity).unwrap(), Camera::default());
        file.remove(&[sun]);
        show(world, &file, Path::new(""));
        assert_eq!(world.resource::<Sun>().color, [0.0; 3]);
    }
}
