//! Objects that are kept in a file of their own and stand in scenes many times.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::{Component as Step, Path, PathBuf};
use std::sync::Arc;

use ae_core::log;
use ae_ecs::prelude::*;

use crate::{Object, ObjectId, Part, SceneFile, Value};

/// The files of patterns that were read. They stay in memory, so that making thousands of
/// things from one reads it once.
#[derive(Resource, Clone, Debug, Default)]
pub struct Patterns {
    /// Nothing for those that cannot be used, so that this is said only once.
    read: HashMap<(PathBuf, String), Option<Arc<SceneFile>>>,
}

/// A scene in which every link to a pattern has become the objects of that pattern.
#[derive(Clone, Debug, Default)]
pub struct Filled {
    /// The objects. Those that were in the scene before have kept their numbers.
    pub file: SceneFile,
    /// For each object out of a pattern, the object of the scene that it belongs to.
    pub origins: HashMap<ObjectId, ObjectId>,
}

impl Patterns {
    /// The ending of files with a pattern.
    pub const EXTENSION: &'static str = "aobject";
    /// Patterns in patterns.
    const DEEPEST: usize = 16;
    /// Objects of a scene with everything from patterns, as patterns of patterns can multiply.
    const MOST: usize = 1 << 20;

    /// Reads all files again when they are needed next, as they may have changed.
    pub fn forget(&mut self) {
        self.read.clear();
    }

    /// A pattern, with those that are inside of it filled in. It has one object that is not
    /// inside of another one. Nothing if the file cannot be used, which the console explains.
    pub fn get(&mut self, folder: &Path, path: &str) -> Option<Arc<SceneFile>> {
        self.load(folder, path, &mut Vec::new())
    }

    fn load(
        &mut self,
        folder: &Path,
        path: &str,
        within: &mut Vec<String>,
    ) -> Option<Arc<SceneFile>> {
        let key = (folder.to_path_buf(), path.to_owned());
        if let Some(known) = self.read.get(&key) {
            return known.clone();
        }
        let found = if within.len() >= Self::DEEPEST || within.iter().any(|p| p == path) {
            Err("it is inside of itself".to_owned())
        } else if !Path::new(path)
            .components()
            .all(|s| matches!(s, Step::Normal(_) | Step::CurDir))
        {
            Err("it is not in the project".to_owned())
        } else {
            SceneFile::read(folder.join(path)).map_err(|e| e.to_string())
        };
        let found = found.and_then(|file| {
            let roots = file.objects().iter().filter(|o| o.parent.is_none());
            if roots.count() == 1 {
                Ok(file)
            } else {
                Err("it needs one object that has all others inside of it".to_owned())
            }
        });
        let found = match found {
            Ok(file) => {
                within.push(path.to_owned());
                let filled = self.fill_within(&file, folder, within);
                within.pop();
                Some(Arc::new(filled.map_or(file, |f| f.file)))
            }
            Err(error) => {
                log::warn!(file = path, "this object cannot be used: {error}");
                None
            }
        };
        self.read.insert(key, found.clone());
        found
    }

    /// Replaces links by what they lead to. Numbers of new objects depend only on the link and
    /// the pattern, so they are the same every time.
    pub fn fill(&mut self, file: &SceneFile, folder: &Path) -> Filled {
        let filled = self.fill_within(file, folder, &mut Vec::new());
        filled.unwrap_or_else(|| Filled {
            file: file.clone(),
            origins: HashMap::new(),
        })
    }

    /// Nothing if there are no links.
    fn fill_within(
        &mut self,
        file: &SceneFile,
        folder: &Path,
        within: &mut Vec<String>,
    ) -> Option<Filled> {
        if file.objects().iter().all(|o| o.pattern.is_none()) {
            return None;
        }
        let mut taken: HashSet<ObjectId> = file.objects().iter().map(|o| o.id).collect();
        let mut origins = HashMap::new();
        let mut objects = Vec::with_capacity(file.objects().len());
        for link in file.objects() {
            let Some(path) = &link.pattern else {
                objects.push(link.clone());
                continue;
            };
            let mut link = link.clone();
            let pattern = self.load(folder, path, within);
            link.pattern = None;
            let Some(pattern) = pattern else {
                objects.push(link);
                continue;
            };
            if objects.len() + pattern.objects().len() > Self::MOST {
                log::warn!(object = link.name, "the scene has too many objects");
                objects.push(link);
                continue;
            }
            let mut new = HashMap::with_capacity(pattern.objects().len());
            for object in pattern.objects() {
                let id = if object.parent.is_none() {
                    link.id
                } else {
                    number(link.id, object.id, &mut taken)
                };
                new.insert(object.id, id);
            }
            for object in pattern.objects() {
                let mut object = object.clone();
                object.id = new[&object.id];
                object.point(|id| new.get(&id).copied());
                match object.parent {
                    Some(parent) => {
                        object.parent = Some(new[&parent]);
                        origins.insert(object.id, link.id);
                        objects.push(object);
                    }
                    None => objects.push(link.over(&object)),
                }
            }
        }
        let filled = SceneFile::of(objects);
        if let Err(error) = filled.check() {
            log::warn!("the objects from files are left out: {error}");
            let mut file = file.clone();
            file.unlink_all();
            return Some(Filled {
                file,
                origins: HashMap::new(),
            });
        }
        Some(Filled {
            file: filled,
            origins,
        })
    }
}

/// A number for an object out of a pattern, in the upper half, where no scene counts to.
fn number(link: ObjectId, inside: ObjectId, taken: &mut HashSet<ObjectId>) -> ObjectId {
    // The mixing step of SplitMix64.
    let mut mixed =
        (u64::from(link.0) << 32 | u64::from(inside.0)).wrapping_add(0x9E37_79B9_7F4A_7C15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    let mut id = (mixed ^ (mixed >> 31)) as u32 | 1 << 31;
    while !taken.insert(ObjectId(id)) {
        id = id.wrapping_add(1) | 1 << 31;
    }
    ObjectId(id)
}

impl Object {
    /// This link with everything that it has not set itself from the first object of its
    /// pattern. Its name and its place are its own.
    #[must_use]
    pub fn over(&self, pattern: &Object) -> Self {
        let mut parts = pattern.parts.clone();
        for own in &self.parts {
            match parts.iter_mut().find(|p| p.kind == own.kind) {
                Some(part) => {
                    part.off = own.off;
                    let settings = own.settings.iter();
                    part.settings
                        .extend(settings.map(|(k, v)| (k.clone(), v.clone())));
                }
                None => parts.push(own.clone()),
            }
        }
        Self {
            parts,
            off: self.off || pattern.off,
            ..self.clone()
        }
    }

    /// Its part of a kind, to change it. A link gets one of its own to begin with, if only its
    /// `pattern` has it: what is set there goes over that of the pattern.
    pub fn own_part(&mut self, kind: &str, pattern: Option<&Object>) -> Option<&mut Part> {
        if self.part(kind).is_none() {
            let off = pattern.filter(|_| self.pattern.is_some())?.part(kind)?.off;
            self.parts.push(Part {
                off,
                ..Part::new(kind)
            });
        }
        self.parts.iter_mut().find(|p| p.kind == kind)
    }
}

impl SceneFile {
    /// Whether links to patterns are in it.
    pub fn has_links(&self) -> bool {
        self.objects().iter().any(|o| o.pattern.is_some())
    }

    /// Takes an object with everything inside of it out, as a pattern that begins in the middle
    /// of its own world. Links to things outside of it are left out.
    pub fn to_pattern(&self, id: ObjectId) -> Option<Self> {
        let mut file = self.part_of(&[id]);
        let all: HashSet<ObjectId> = file.objects().iter().map(|o| o.id).collect();
        for object in &mut file.objects_mut()[..] {
            object.point(|id| Some(id).filter(|id| all.contains(id)));
        }
        let root = file.get_mut(id)?;
        root.place.position = [0.0; 3];
        root.place.rotation = [0.0; 3];
        root.place.scale = [1.0; 3];
        root.off = false;
        Some(file)
    }

    /// Lets an object be a link to a pattern. What was inside of it and its parts go.
    pub fn link(&mut self, id: ObjectId, path: &str) {
        let inside: Vec<ObjectId> = (self.objects().iter())
            .filter(|o| o.parent == Some(id))
            .map(|o| o.id)
            .collect();
        self.remove(&inside);
        if let Some(object) = self.get_mut(id) {
            object.parts.clear();
            object.pattern = Some(path.into());
        }
    }

    /// Makes a link into ordinary objects, which no longer follow the pattern.
    pub fn unlink(&mut self, id: ObjectId, pattern: &Self) {
        let Some(root) = pattern.objects().iter().find(|o| o.parent.is_none()) else {
            return;
        };
        let mut inside = pattern.part_of(&[root.id]);
        // Places of the inner ones stay relative to the first one.
        let first = root.id;
        if let Some(object) = self.get_mut(id) {
            *object = object.over(root);
            object.pattern = None;
            // Its settings may point into the pattern, whose numbers mean nothing here.
        }
        let base = self.objects().iter().map(|o| o.id.0).max().unwrap_or(0);
        let new: HashMap<ObjectId, ObjectId> = (inside.objects().iter())
            .filter(|o| o.id != first)
            .zip(base.saturating_add(1)..)
            .map(|(o, new)| (o.id, ObjectId(new)))
            .chain([(first, id)])
            .collect();
        let from_pattern: HashMap<(String, String), ObjectId> = (root.parts.iter())
            .flat_map(|p| {
                p.settings.iter().filter_map(|(key, value)| match value {
                    Value::Object { object } => {
                        Some(((p.kind.clone(), key.clone()), *new.get(object)?))
                    }
                    _ => None,
                })
            })
            .collect();
        if let Some(object) = self.get_mut(id) {
            for part in &mut object.parts {
                for (key, value) in &mut part.settings {
                    let known = from_pattern.get(&(part.kind.clone(), key.clone()));
                    let same = root.part(&part.kind).and_then(|p| p.settings.get(key));
                    if let Some(known) = known
                        && same == Some(value)
                    {
                        *value = Value::Object { object: *known };
                    }
                }
            }
        }
        for mut object in inside.objects_mut().drain(..) {
            if object.id == first {
                continue;
            }
            object.id = new[&object.id];
            object.parent = object.parent.map(|p| new[&p]);
            object.point(|id| new.get(&id).copied());
            self.objects_mut().push(object);
        }
    }
}

/// The first object of the pattern of a link, if both can be used.
pub(crate) fn first(pattern: &SceneFile) -> Option<ObjectId> {
    let first = pattern.objects().iter().find(|o| o.parent.is_none())?;
    Some(first.id)
}

/// The scene itself if nothing has to be filled in.
pub(crate) fn filled<'a>(
    patterns: &mut Patterns,
    file: &'a SceneFile,
    folder: &Path,
) -> (Cow<'a, SceneFile>, HashMap<ObjectId, ObjectId>) {
    match patterns.fill_within(file, folder, &mut Vec::new()) {
        Some(filled) => (Cow::Owned(filled.file), filled.origins),
        None => (Cow::Borrowed(file), HashMap::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FromScene, LIGHT, Place, SHAPE, SceneFileGem, Shown, entity_of, show};
    use ae_app::App;
    use ae_render::{PointLight, SceneGem};
    use ae_world::glam::Vec3;
    use ae_world::{Sector, Transform};

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("ae-pattern-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A post with a lamp 3 m above, which points to the post.
    fn lantern(strength: f32) -> SceneFile {
        let mut file = SceneFile::default();
        let post = file.add("Post", None, vec![Part::new(LIGHT)]);
        let lamp = Part::new(LIGHT)
            .with("strength", Value::Number(strength))
            .with("friend", Value::Object { object: post });
        let lamp = file.add("Lamp", Some(post), vec![lamp]);
        file.get_mut(lamp).unwrap().place = Place::at([0.0, 3.0, 0.0]);
        file
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_gem(SceneFileGem::default()).add_gem(SceneGem);
        app.build().unwrap();
        app
    }

    fn strengths(world: &mut World) -> Vec<f32> {
        let mut all: Vec<f32> = (world.query::<&PointLight>().iter(world))
            .map(|l| l.strength)
            .collect();
        all.sort_by(f32::total_cmp);
        all
    }

    #[test]
    fn copies_follow_their_file_and_keep_what_is_their_own() {
        let folder = folder("follow");
        lantern(5.0).write(folder.join("lantern.aobject")).unwrap();
        let mut app = app();
        let world = app.world_mut();
        let mut scene = SceneFile::default();
        let ids = [0.0, 10.0].map(|x| {
            let id = scene.add("Lantern", None, vec![]);
            let object = scene.get_mut(id).unwrap();
            object.pattern = Some("lantern.aobject".into());
            object.place = Place::at([x, 0.0, 0.0]);
            id
        });
        let own = Part::new(LIGHT).with("strength", Value::Number(1.0));
        scene.get_mut(ids[1]).unwrap().parts.push(own);
        show(world, &scene, &folder);
        let shown = world.resource::<Shown>();
        assert_eq!(shown.file().objects().len(), 4);
        assert_eq!(*shown.source(), scene);
        let inner: Vec<ObjectId> = (shown.file().objects().iter())
            .map(|o| o.id)
            .filter(|id| !ids.contains(id))
            .collect();
        assert_eq!(
            inner.iter().map(|i| shown.origin(*i)).collect::<Vec<_>>(),
            ids
        );
        let lamp = shown.entity(inner[1]).unwrap();
        let at = world.get::<Transform>(lamp).unwrap().translation;
        assert_eq!(at.to_array(), [10.0, 3.0, 0.0]);
        let before = strengths(world);
        assert_eq!(before.iter().filter(|s| **s == 5.0).count(), 2);
        assert_eq!(before[0], 1.0);

        lantern(8.0).write(folder.join("lantern.aobject")).unwrap();
        world.resource_mut::<Patterns>().forget();
        show(world, &scene, &folder);
        assert_eq!(strengths(world).iter().filter(|s| **s == 8.0).count(), 2);
        // It is the same entity as before.
        assert_eq!(world.get::<FromScene>(lamp).unwrap().0, inner[1]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_game_makes_many_and_each_finds_its_own() {
        let folder = folder("many");
        lantern(5.0).write(folder.join("lantern.aobject")).unwrap();
        let mut app = app();
        let world = app.world_mut();
        // These have the same numbers as the objects of the pattern.
        let mut scene = SceneFile::default();
        let other = scene.add("Other", None, vec![]);
        scene.add("Another", None, vec![]);
        show(world, &scene, &folder);
        let at = |x| (Sector::ORIGIN, Transform::at(Vec3::new(x, 0.0, 0.0)));
        let made =
            [1.0, 2.0].map(|x| crate::spawn_pattern(world, "lantern.aobject", at(x)).unwrap());
        for post in made {
            assert_eq!(entity_of(world, post, ObjectId(1)), Some(post));
            // It never takes something of the scene for its own.
            assert_eq!(entity_of(world, post, ObjectId(99)), None);
        }
        assert_ne!(world.resource::<Shown>().entity(other), Some(made[0]));
        crate::despawn(world, made[0]);
        assert_eq!(strengths(world).len(), 2);
        assert!(crate::spawn_pattern(world, "../lantern.aobject", at(0.0)).is_none());
        assert!(crate::spawn_pattern(world, "none.aobject", at(0.0)).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn patterns_can_be_in_each_other_but_not_in_themselves() {
        let folder = folder("nested");
        lantern(5.0).write(folder.join("lantern.aobject")).unwrap();
        let link = |inside: &str| {
            let mut file = SceneFile::default();
            let root = file.add("Root", None, vec![Part::new(SHAPE)]);
            for _ in 0..2 {
                let id = file.add("Inside", Some(root), vec![]);
                file.get_mut(id).unwrap().pattern = Some(inside.into());
            }
            file
        };
        link("lantern.aobject")
            .write(folder.join("street.aobject"))
            .unwrap();
        link("circle.aobject")
            .write(folder.join("circle.aobject"))
            .unwrap();
        let mut patterns = Patterns::default();
        assert_eq!(
            patterns
                .get(&folder, "street.aobject")
                .unwrap()
                .objects()
                .len(),
            5
        );
        let first = patterns.fill(&link("street.aobject"), &folder);
        assert_eq!(first.file.objects().len(), 11);
        patterns.forget();
        assert_eq!(
            patterns.fill(&link("street.aobject"), &folder).file,
            first.file
        );
        assert_eq!(
            patterns
                .get(&folder, "circle.aobject")
                .unwrap()
                .objects()
                .len(),
            3
        );
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn an_object_becomes_a_pattern_and_back() {
        let mut scene = lantern(5.0);
        let post = scene.objects()[0].id;
        scene.get_mut(post).unwrap().place = Place::at([7.0, 0.0, 0.0]);
        let before = scene.clone();
        let pattern = scene.to_pattern(post).unwrap();
        assert_eq!(pattern.get(post).unwrap().place, Place::default());
        scene.link(post, "post.aobject");
        assert_eq!(scene.objects().len(), 1);
        assert_eq!(SceneFile::from_text(&scene.to_text()).unwrap(), scene);
        scene.unlink(post, &pattern);
        assert_eq!(scene, before);
    }
}
