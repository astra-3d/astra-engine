//! From a scene file to entities.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ae_app::{App, FixedUpdate, Gem, GemInfo, Startup, Update, gem_info};
use ae_core::log;
use ae_ecs::name::Name;
use ae_ecs::prelude::*;
use ae_look::Sun;
use ae_world::glam::{Affine3A, Vec3};
use ae_world::{Sector, Transform, WorldGem};

use crate::builtin::{self, SunPart};
use crate::coming;
use crate::family::{self, Child, Follow};
use crate::pattern::{self, Patterns};
use crate::{ObjectId, Part, PartKinds, SceneFile, Value};

/// The object of the scene file that an entity is.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FromScene(pub ObjectId);

/// Which place an entity has among all objects of its scene, from top to bottom as the editor
/// lists them. Copies have that of the object that they were made from.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Order(pub u32);

/// Which entities [`show`] has made, and from what.
#[derive(Resource, Default)]
pub struct Shown {
    entries: HashMap<ObjectId, Entry>,
    /// With everything from patterns.
    pub(crate) file: Arc<SceneFile>,
    /// As it was given, if that is something else.
    source: Option<SceneFile>,
    origins: HashMap<ObjectId, ObjectId>,
    pub(crate) folder: PathBuf,
}

/// The parts of an object that an entity has now.
#[derive(Component, Default)]
pub(crate) struct Parts(pub Vec<Part>);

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

    /// All objects that are on, and those that the game has taken away since then.
    pub(crate) fn all(&self) -> impl Iterator<Item = (ObjectId, Entity)> + '_ {
        self.entries.iter().map(|(id, entry)| (*id, entry.entity))
    }

    /// Where an object is in the scene, whatever the game has done with it.
    pub(crate) fn place(&self, id: ObjectId) -> Option<Affine3A> {
        self.entries.get(&id).map(|e| e.world)
    }

    /// The folder in which the paths of files begin.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The scene that is shown, with the objects of all [patterns](Patterns) in it.
    pub fn file(&self) -> &SceneFile {
        &self.file
    }

    /// The same as [`file`](Self::file), to keep it.
    pub fn shared(&self) -> Arc<SceneFile> {
        Arc::clone(&self.file)
    }

    /// The scene as it was given to [`show`], with links to patterns.
    pub fn source(&self) -> &SceneFile {
        self.source.as_ref().unwrap_or(&self.file)
    }

    /// The object of the [source](Self::source) that an object belongs to. That is itself,
    /// unless it comes from a pattern.
    pub fn origin(&self, id: ObjectId) -> ObjectId {
        self.origins.get(&id).copied().unwrap_or(id)
    }
}

/// The path of the scene that a game has opened last, as far as it is known.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct Opened(pub String);

/// Brings the entities of a world in step with a scene: it adds, changes and removes only what
/// is different from the last time. `folder` is where the paths of files begin.
pub fn show(world: &mut World, file: &SceneFile, folder: &Path) {
    world.init_resource::<PartKinds>();
    let mut shown = std::mem::take(&mut *world.get_resource_or_init::<Shown>());
    let kinds = world.resource::<PartKinds>().clone();
    let source = file;
    let mut patterns = world.get_resource_or_init::<Patterns>();
    let (file, origins) = pattern::filled(&mut patterns, source, folder);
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
    for (order, branch) in tree.iter().enumerate().filter(|(_, b)| b.is_on) {
        let object = branch.object;
        let order = Order(order as u32);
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
        if world.get::<Order>(entity) != Some(&order) {
            world.entity_mut(entity).insert(order);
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
    shown.source = source.has_links().then(|| source.clone());
    shown.origins = origins;
    shown.file = Arc::new(file.into_owned());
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

/// What a part of an entity is set to now. Nothing if it has no such part.
pub fn part<'w>(world: &'w World, entity: Entity, kind: &str) -> Option<&'w Part> {
    world
        .get::<Parts>(entity)?
        .0
        .iter()
        .find(|p| p.kind == kind)
}

/// Changes a setting of a part while a game runs, as if it had been set in the editor. The
/// scene itself stays as it is. False if the entity has no such part or setting.
pub fn set(world: &mut World, entity: Entity, kind: &str, key: &str, value: Value) -> bool {
    let kinds = world.get_resource::<PartKinds>();
    let Some(kind) = kinds.and_then(|k| k.get(kind)).cloned() else {
        return false;
    };
    if kind.property(key).is_none() || !value.is_finite() {
        return false;
    }
    let Some(mut parts) = world.get_mut::<Parts>(entity) else {
        return false;
    };
    let Some(part) = parts.0.iter_mut().find(|p| p.kind == kind.key) else {
        return false;
    };
    if part.settings.get(key) == Some(&value) {
        return true;
    }
    part.settings.insert(key.into(), value);
    let part = part.clone();
    let folder = world.get_resource::<Shown>().map(|s| s.folder.clone());
    kind.build(world, entity, &part, &folder.unwrap_or_default());
    true
}

/// Gives an entity a part, or changes the one that it has.
pub fn add_part(world: &mut World, entity: Entity, part: Part) {
    let kinds = world.get_resource::<PartKinds>().cloned();
    if world.get_entity(entity).is_err() {
        return;
    }
    let mut parts = world.get::<Parts>(entity).map_or(vec![], |p| p.0.clone());
    match parts.iter_mut().find(|p| p.kind == part.kind) {
        Some(old) => *old = part,
        None => parts.push(part),
    }
    let folder = world.get_resource::<Shown>().map(|s| s.folder.clone());
    let name = world
        .get::<Name>(entity)
        .map_or(String::new(), |n| n.as_str().into());
    let (kinds, folder) = (kinds.unwrap_or_default(), folder.unwrap_or_default());
    dress(world, &kinds, entity, parts, &name, &folder);
}

/// Takes a part away from an entity, and gives back what it was set to.
pub fn take_part(world: &mut World, entity: Entity, kind: &str) -> Option<Part> {
    let mut parts = world.get_mut::<Parts>(entity)?;
    let at = parts.0.iter().position(|p| p.kind == kind)?;
    let part = parts.0.remove(at);
    let kinds = world.get_resource::<PartKinds>();
    if let Some(kind) = kinds.and_then(|k| k.get(kind)).cloned() {
        kind.remove(world, entity);
    }
    Some(part)
}

/// Takes everything of the scene that is shown out of the world, also copies that a game has
/// made, and shows another one, or the same one from its beginning. Entities that do not come
/// from a scene stay, and so do those that are [kept](crate::keep).
pub fn open(world: &mut World, file: &SceneFile) {
    let folder = world.get_resource_or_init::<Shown>().folder.clone();
    let mut old = world.query_filtered::<Entity, Or<(With<FromScene>, With<family::Copied>)>>();
    for entity in old.iter(world).collect::<Vec<_>>() {
        if family::is_kept(world, entity) {
            family::part_from_scene(world, entity);
        } else if world.get_entity(entity).is_ok() {
            family::despawn(world, entity);
        }
    }
    world.insert_resource(Shown::default());
    show(world, file, &folder);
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
        if let Some(own) = own {
            app.world_mut().resource_mut::<PartKinds>().add_all(own);
        }
        app.init_resource::<Shown>().init_resource::<Opened>();
        WorldGem.build(app);
        let follow = || family::follow.run_if(family::is_needed).in_set(Follow);
        app.add_systems(FixedUpdate, follow())
            .add_systems(Update, follow())
            .add_systems(FixedUpdate, coming::go_on.run_if(coming::is_coming))
            .add_systems(Update, coming::go_on.run_if(coming::is_coming));
        let Some(scene) = &self.scene else { return };
        let (path, folder) = (self.folder.join(scene), self.folder.clone());
        app.insert_resource(Opened(scene.to_string_lossy().replace('\\', "/")));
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
    use crate::{CAMERA, Form, LIGHT, Place, SHAPE, SUN, Value};
    use ae_look::{Camera, PointLight, SpotLight};

    fn app() -> App {
        let mut app = App::new();
        app.add_gem(SceneFileGem::default()).init_resource::<Sun>();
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
        assert_eq!(world.get::<Form>(h), Some(&Form::Box));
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
    fn a_game_changes_parts_and_opens_scenes() {
        let mut app = app();
        let world = app.world_mut();
        let mut file = SceneFile::default();
        let id = file.add("Lamp", None, vec![Part::new(LIGHT)]);
        show(world, &file, Path::new(""));
        let lamp = world.resource::<Shown>().entity(id).unwrap();
        let strength = |world: &World| world.get::<PointLight>(lamp).map(|l| l.strength);
        assert!(set(world, lamp, LIGHT, "strength", Value::Number(9.0)));
        assert_eq!(strength(world), Some(9.0));
        for (kind, key) in [(LIGHT, "nothing"), (SHAPE, "color"), ("other", "")] {
            assert!(!set(world, lamp, kind, key, Value::Number(1.0)));
        }
        let light = take_part(world, lamp, LIGHT).unwrap();
        assert_eq!(strength(world), None);
        add_part(world, lamp, light);
        assert_eq!(strength(world), Some(9.0));
        let copy = crate::spawn(world, id, None).unwrap();
        let own = world.spawn(Transform::IDENTITY).id();
        open(world, &file);
        assert!(world.get_entity(lamp).is_err() && world.get_entity(copy).is_err());
        assert!(world.get_entity(own).is_ok());
        assert_eq!(world.query::<&PointLight>().iter(world).count(), 1);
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
