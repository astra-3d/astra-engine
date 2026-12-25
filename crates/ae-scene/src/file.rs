//! What is in a scene file.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::path::Path;

use ae_world::glam::{Affine3A, EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};

/// Names an object within its file. It stays the same when the object is renamed or moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ObjectId(pub u32);

/// What a part can be set to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    /// On or off.
    Switch(bool),
    /// A number.
    Number(f32),
    /// Three numbers: a direction, or red, green and blue as people write colours.
    Vector([f32; 3]),
    /// The name of a choice, a text, or the path of a file in the project.
    Text(String),
    /// Another object of the scene.
    Object {
        /// Which one.
        object: ObjectId,
    },
    /// Any number of values of one kind.
    List {
        /// In their order.
        list: Vec<Value>,
    },
    /// Several values with names.
    Group {
        /// By their keys. What is missing has its default.
        group: BTreeMap<String, Value>,
    },
}

impl From<bool> for Value {
    fn from(on: bool) -> Self {
        Self::Switch(on)
    }
}

impl From<f32> for Value {
    fn from(number: f32) -> Self {
        Self::Number(number)
    }
}

impl From<i32> for Value {
    fn from(number: i32) -> Self {
        Self::Number(number as f32)
    }
}

impl From<Vec3> for Value {
    fn from(vector: Vec3) -> Self {
        Self::Vector(vector.into())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.into())
    }
}

impl Value {
    /// Whether all numbers in it are ordinary ones, which files can hold.
    pub fn is_finite(&self) -> bool {
        match self {
            Self::Number(v) => v.is_finite(),
            Self::Vector(v) => v.iter().all(|v| v.is_finite()),
            Self::Switch(_) | Self::Text(_) | Self::Object { .. } => true,
            Self::List { list } => list.iter().all(Self::is_finite),
            Self::Group { group } => group.values().all(Self::is_finite),
        }
    }

    /// Lets it point to other objects. False if it points to one that is gone.
    pub(crate) fn point(&mut self, to: &impl Fn(ObjectId) -> Option<ObjectId>) -> bool {
        match self {
            Self::Object { object } => match to(*object) {
                Some(new) => *object = new,
                None => return false,
            },
            Self::List { list } => list.retain_mut(|v| v.point(to)),
            Self::Group { group } => group.retain(|_, v| v.point(to)),
            _ => {}
        }
        true
    }
}

/// Something that an object is or does, such as a shape or a light.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Part {
    /// The key of its [`PartKind`](crate::PartKind).
    pub kind: String,
    /// Turned off, it is as if it were not there.
    #[serde(default, skip_serializing_if = "is_false")]
    pub off: bool,
    /// What is set to something else than its default.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: BTreeMap<String, Value>,
}

impl Part {
    /// A part of a kind, with nothing set.
    pub fn new(kind: &str) -> Self {
        Self {
            kind: kind.into(),
            ..Self::default()
        }
    }

    /// The same part with something set.
    #[must_use]
    pub fn with(mut self, key: &str, value: Value) -> Self {
        self.settings.insert(key.into(), value);
        self
    }
}

/// Where an object is, relative to its parent.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// In metres.
    pub position: [f32; 3],
    /// In degrees around x, y and z. It turns around z first and y last.
    pub rotation: [f32; 3],
    /// Along its own axes.
    pub scale: [f32; 3],
}

impl Default for Place {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            rotation: [0.0; 3],
            scale: [1.0; 3],
        }
    }
}

impl Place {
    /// At a position, not turned, at its own size.
    pub fn at(position: [f32; 3]) -> Self {
        Self {
            position,
            ..Self::default()
        }
    }

    /// The rotation.
    pub fn turn(&self) -> Quat {
        let [x, y, z] = self.rotation.map(f32::to_radians);
        Quat::from_euler(EulerRot::YXZ, y, x, z)
    }

    /// The place as a matrix.
    pub fn matrix(&self) -> Affine3A {
        let (scale, position) = (self.scale.into(), self.position.into());
        Affine3A::from_scale_rotation_translation(scale, self.turn(), position)
    }

    /// The place that a matrix stands for. What cannot be said by a scale along the axes, as
    /// after turning inside of a stretched parent, is left out.
    pub fn from_matrix(matrix: Affine3A) -> Self {
        let (scale, turn, position) = matrix.to_scale_rotation_translation();
        let (y, x, z) = turn.normalize().to_euler(EulerRot::YXZ);
        Self {
            position: position.into(),
            rotation: [x, y, z].map(|v| tidy(v.to_degrees())),
            scale: scale.to_array().map(tidy),
        }
    }
}

/// Without the last digits, which come from calculating and not from a person.
fn tidy(v: f32) -> f32 {
    let round = (v * 1e4).round() / 1e4;
    // Not -0.
    if (v - round).abs() < 5e-5 {
        round + 0.0
    } else {
        v
    }
}

/// A thing in a scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    /// Its name in the file, which nothing else has.
    pub id: ObjectId,
    /// Its name for people.
    pub name: String,
    /// What it belongs to and moves with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<ObjectId>,
    /// Turned off, it and its children are not in the world.
    #[serde(default, skip_serializing_if = "is_false")]
    pub off: bool,
    /// Where it is.
    #[serde(default)]
    pub place: Place,
    /// The file of the [pattern](crate::Patterns) that it is made from, as a path in the
    /// project. Its own parts then hold only what is different.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    /// What it is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
}

impl Object {
    /// Its part of a kind.
    pub fn part(&self, kind: &str) -> Option<&Part> {
        self.parts.iter().find(|p| p.kind == kind)
    }

    /// Lets its settings point to other objects, or to none.
    pub(crate) fn point(&mut self, to: impl Fn(ObjectId) -> Option<ObjectId>) {
        for part in &mut self.parts {
            part.settings.retain(|_, value| value.point(&to));
        }
    }
}

/// Why a scene cannot be used.
#[derive(Debug)]
pub enum SceneError {
    /// The file cannot be read or written.
    File(std::io::Error),
    /// It is larger than any scene.
    TooLarge,
    /// It is not a scene file.
    Format(serde_json::Error),
    /// It is from a newer version of the engine.
    Newer(u32),
    /// Something in it contradicts itself.
    Damaged(&'static str),
}

impl fmt::Display for SceneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(e) => write!(f, "the file cannot be used: {e}"),
            Self::TooLarge => f.write_str("the file is too large for a scene"),
            Self::Format(e) => write!(f, "this is not a scene: {e}"),
            Self::Newer(v) => write!(f, "the scene is from a newer version of the engine ({v})"),
            Self::Damaged(what) => write!(f, "the scene is damaged: {what}"),
        }
    }
}

impl std::error::Error for SceneError {}

/// A scene: objects, in the order in which people see them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneFile {
    /// The version of the format.
    version: u32,
    objects: Vec<Object>,
}

impl Default for SceneFile {
    fn default() -> Self {
        Self {
            version: Self::VERSION,
            objects: Vec::new(),
        }
    }
}

impl SceneFile {
    /// The ending of scene files.
    pub const EXTENSION: &'static str = "ascene";
    /// 2 has links to patterns.
    const VERSION: u32 = 2;
    /// The largest file that is read, in bytes.
    const LARGEST: u64 = 64 << 20;
    /// Parents of parents, so that nothing that follows them runs out of room.
    const DEEPEST: usize = 64;

    /// Reads a file and checks everything in it.
    ///
    /// # Errors
    ///
    /// If it cannot be read or makes no sense.
    pub fn read(path: impl AsRef<Path>) -> Result<Self, SceneError> {
        let path = path.as_ref();
        let size = std::fs::metadata(path).map_err(SceneError::File)?.len();
        if size > Self::LARGEST {
            return Err(SceneError::TooLarge);
        }
        Self::from_text(&std::fs::read_to_string(path).map_err(SceneError::File)?)
    }

    /// Writes a file. A crash in the middle leaves the old one as it was.
    ///
    /// # Errors
    ///
    /// If it cannot be written.
    pub fn write(&self, path: impl AsRef<Path>) -> Result<(), SceneError> {
        let path = path.as_ref();
        let beside = path.with_extension(format!("{}-new", Self::EXTENSION));
        std::fs::write(&beside, self.to_text())
            .and_then(|()| std::fs::rename(&beside, path))
            .map_err(SceneError::File)
    }

    /// The text of a file.
    pub fn to_text(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("everything has a text");
        text.push('\n');
        text
    }

    /// The scene in the text of a file.
    ///
    /// # Errors
    ///
    /// If the text is not a scene or makes no sense.
    pub fn from_text(text: &str) -> Result<Self, SceneError> {
        let mut file: Self = serde_json::from_str(text).map_err(SceneError::Format)?;
        if file.version > Self::VERSION {
            return Err(SceneError::Newer(file.version));
        }
        file.version = Self::VERSION;
        file.check()?;
        Ok(file)
    }

    pub(crate) fn check(&self) -> Result<(), SceneError> {
        let mut parents = HashMap::new();
        for object in &self.objects {
            if parents.insert(object.id, object.parent).is_some() {
                return Err(SceneError::Damaged("two objects have the same number"));
            }
            let Place {
                position,
                rotation,
                scale,
            } = object.place;
            let mut settings = object.parts.iter().flat_map(|p| p.settings.values());
            if ![position, rotation, scale]
                .as_flattened()
                .iter()
                .all(|v| v.is_finite())
                || !settings.all(Value::is_finite)
            {
                return Err(SceneError::Damaged("a number is not finite"));
            }
        }
        for object in &self.objects {
            let mut next = object.parent;
            for depth in 0.. {
                let Some(id) = next else { break };
                if depth == Self::DEEPEST {
                    return Err(SceneError::Damaged("objects are in each other"));
                }
                let parent = parents.get(&id);
                next = *parent.ok_or(SceneError::Damaged("a parent is missing"))?;
            }
        }
        Ok(())
    }

    pub(crate) fn of(objects: Vec<Object>) -> Self {
        Self {
            objects,
            ..Self::default()
        }
    }

    pub(crate) fn objects_mut(&mut self) -> &mut Vec<Object> {
        &mut self.objects
    }

    pub(crate) fn unlink_all(&mut self) {
        for object in &mut self.objects {
            object.pattern = None;
        }
    }

    /// All objects, in their order.
    pub fn objects(&self) -> &[Object] {
        &self.objects
    }

    /// An object.
    pub fn get(&self, id: ObjectId) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }

    /// An object, to change it. Its parent is changed with [`put`](Self::put).
    pub fn get_mut(&mut self, id: ObjectId) -> Option<&mut Object> {
        self.objects.iter_mut().find(|o| o.id == id)
    }

    fn free_id(&self) -> ObjectId {
        let last = self.objects.iter().map(|o| o.id.0).max();
        ObjectId(last.map_or(1, |id| id.saturating_add(1)))
    }

    /// Adds an object after all others, or as the last child of a parent.
    pub fn add(&mut self, name: &str, parent: Option<ObjectId>, parts: Vec<Part>) -> ObjectId {
        let id = self.free_id();
        self.objects.push(Object {
            id,
            name: name.into(),
            parent: parent.filter(|&p| self.get(p).is_some()),
            off: false,
            place: Place::default(),
            pattern: None,
            parts,
        });
        id
    }

    /// A name like this one that no child of `parent` has yet, by a number at its end.
    pub fn free_name(&self, name: &str, parent: Option<ObjectId>) -> String {
        let taken: HashSet<&str> = (self.objects.iter())
            .filter(|o| o.parent == parent)
            .map(|o| o.name.as_str())
            .collect();
        if !taken.contains(name) {
            return name.into();
        }
        let digits = name.trim_end_matches(|c: char| c.is_ascii_digit());
        let stem = digits.trim_end();
        let stem = if stem.is_empty() { name } else { stem };
        (2..)
            .map(|i: u32| format!("{stem} {i}"))
            .find(|name| !taken.contains(name.as_str()))
            .expect("there are more numbers than objects")
    }

    /// Whether an object is `other` or somewhere inside of it.
    pub fn is_in(&self, id: ObjectId, other: ObjectId) -> bool {
        let mut next = Some(id);
        while let Some(id) = next {
            if id == other {
                return true;
            }
            next = self.get(id).and_then(|o| o.parent);
        }
        false
    }

    /// These objects and everything inside of them.
    pub fn with_children(&self, ids: &[ObjectId]) -> HashSet<ObjectId> {
        let mut all: HashSet<ObjectId> = ids.iter().copied().collect();
        // As deep as the tree is, and usually twice.
        loop {
            let before = all.len();
            for object in &self.objects {
                if object.parent.is_some_and(|p| all.contains(&p)) {
                    all.insert(object.id);
                }
            }
            if all.len() == before {
                return all;
            }
        }
    }

    /// Those of these objects that are not inside of another one of them, in their order.
    pub fn roots_of(&self, ids: &[ObjectId]) -> Vec<ObjectId> {
        let within = |o: &Object| {
            o.parent
                .is_some_and(|p| ids.iter().any(|&other| self.is_in(p, other)))
        };
        let objects = self.objects.iter();
        let roots = objects.filter(|o| ids.contains(&o.id) && !within(o));
        roots.map(|o| o.id).collect()
    }

    /// Removes objects and everything inside of them.
    pub fn remove(&mut self, ids: &[ObjectId]) {
        let all = self.with_children(ids);
        self.objects.retain(|o| !all.contains(&o.id));
        // Or they would point to whatever gets the number next.
        for object in &mut self.objects {
            object.point(|id| Some(id).filter(|id| !all.contains(id)));
        }
    }

    /// These objects with everything inside of them, as a scene of their own.
    pub fn part_of(&self, ids: &[ObjectId]) -> Self {
        let all = self.with_children(ids);
        let mut objects: Vec<Object> = (self.objects.iter())
            .filter(|o| all.contains(&o.id))
            .cloned()
            .collect();
        for object in &mut objects {
            if object.parent.is_some_and(|p| !all.contains(&p)) {
                // Where it is in the world stays the same.
                object.place = Place::from_matrix(self.in_world(object.id));
                object.parent = None;
            }
        }
        Self {
            objects,
            ..Self::default()
        }
    }

    /// Adds everything of another scene, and says which objects are new and not inside of
    /// another new one.
    pub fn add_all(&mut self, other: &Self, parent: Option<ObjectId>) -> Vec<ObjectId> {
        let first = self.free_id().0;
        let new: HashMap<ObjectId, ObjectId> = (other.objects.iter())
            .zip(first..)
            .map(|(o, id)| (o.id, ObjectId(id)))
            .collect();
        let mut roots = Vec::new();
        for object in &other.objects {
            let mut object = object.clone();
            object.id = new[&object.id];
            // To the new one, or to one that is here already.
            object.point(|id| {
                let copy = new.get(&id).copied();
                copy.or(Some(id).filter(|id| id.0 < first && self.get(*id).is_some()))
            });
            match object.parent {
                Some(p) => object.parent = Some(new[&p]),
                None => {
                    object.parent = parent;
                    object.name = self.free_name(&object.name, parent);
                    roots.push(object.id);
                }
            }
            self.objects.push(object);
        }
        roots
    }

    /// Gives objects another parent, before one of its children or at the end. They stay where
    /// they are in the world. Returns whether that was possible: nothing can be inside of
    /// itself.
    pub fn put(
        &mut self,
        ids: &[ObjectId],
        parent: Option<ObjectId>,
        before: Option<ObjectId>,
    ) -> bool {
        let ids = self.roots_of(ids);
        if parent.is_some_and(|p| self.get(p).is_none() || ids.iter().any(|&i| self.is_in(p, i))) {
            return false;
        }
        let old = self.clone();
        let into = parent.map_or(Affine3A::IDENTITY, |p| self.in_world(p));
        // It stands before one that does not move along.
        let before = before.filter(|b| !ids.contains(b));
        let mut moved = Vec::new();
        for &id in &ids {
            let world = self.in_world(id);
            let at = self.objects.iter().position(|o| o.id == id);
            let mut object = self.objects.remove(at.expect("it was found above"));
            if object.parent != parent {
                object.parent = parent;
                object.place = Place::from_matrix(into.inverse() * world);
            }
            moved.push(object);
        }
        let at = before.and_then(|b| self.objects.iter().position(|o| o.id == b));
        let at = at.unwrap_or(self.objects.len());
        self.objects.splice(at..at, moved);
        if self.check().is_err() {
            *self = old;
            return false;
        }
        true
    }

    /// Where an object is in the world.
    pub fn in_world(&self, id: ObjectId) -> Affine3A {
        let mut matrix = Affine3A::IDENTITY;
        let mut next = Some(id);
        while let Some(object) = next.and_then(|id| self.get(id)) {
            matrix = object.place.matrix() * matrix;
            next = object.parent;
        }
        matrix
    }

    /// Puts an object at a place in the world, whatever its parent is.
    pub fn place_in_world(&mut self, id: ObjectId, world: Affine3A) {
        let parent = self.get(id).and_then(|o| o.parent);
        let into = parent.map_or(Affine3A::IDENTITY, |p| self.in_world(p));
        let place = Place::from_matrix(into.inverse() * world);
        if let Some(object) = self.get_mut(id)
            && Vec3::from(place.position).is_finite()
            && Vec3::from(place.scale).is_finite()
        {
            object.place = place;
        }
    }

    /// Every object with its depth, where it is in the world, and whether it is on, parents
    /// before their children and children in their order.
    pub fn tree(&self) -> Vec<Branch<'_>> {
        let mut children: HashMap<Option<ObjectId>, Vec<&Object>> = HashMap::new();
        for object in &self.objects {
            children.entry(object.parent).or_default().push(object);
        }
        let mut tree = Vec::with_capacity(self.objects.len());
        let mut waiting: Vec<(&Object, usize, Affine3A, bool)> = Vec::new();
        let roots = children.get(&None).into_iter().flatten().rev();
        waiting.extend(roots.map(|&o| (o, 0, Affine3A::IDENTITY, true)));
        while let Some((object, depth, parent, is_on)) = waiting.pop() {
            let world = parent * object.place.matrix();
            let is_on = is_on && !object.off;
            let inside = children.get(&Some(object.id));
            tree.push(Branch {
                object,
                depth,
                world,
                is_on,
                has_children: inside.is_some(),
            });
            let inside = inside.into_iter().flatten().rev();
            waiting.extend(inside.map(|&o| (o, depth + 1, world, is_on)));
        }
        tree
    }
}

/// An object of [`SceneFile::tree`].
#[derive(Clone, Copy, Debug)]
pub struct Branch<'a> {
    /// The object.
    pub object: &'a Object,
    /// How many parents it is inside of.
    pub depth: usize,
    /// Where it is in the world.
    pub world: Affine3A,
    /// Whether it and all its parents are turned on.
    pub is_on: bool,
    /// Whether something is inside of it.
    pub has_children: bool,
}

fn is_false(v: &bool) -> bool {
    !v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn family() -> (SceneFile, [ObjectId; 3]) {
        let mut file = SceneFile::default();
        let house = file.add("House", None, vec![]);
        let door = file.add("Door", Some(house), vec![Part::new("shape")]);
        let tree = file.add("Tree", None, vec![]);
        file.get_mut(house).unwrap().place = Place {
            position: [10.0, 0.0, 0.0],
            rotation: [0.0, 90.0, 0.0],
            scale: [2.0; 3],
        };
        file.get_mut(door).unwrap().place = Place::at([1.0, 0.0, 0.0]);
        (file, [house, door, tree])
    }

    #[test]
    fn a_file_comes_back_as_it_was() {
        let (mut file, [_, door, _]) = family();
        let part = &mut file.get_mut(door).unwrap().parts[0];
        let settings = [
            ("form", Value::Text("Ball".into())),
            ("color", Value::Vector([0.1, 0.5, 1.0])),
            ("size", Value::Number(2.0)),
            ("on", Value::Switch(false)),
        ];
        part.settings = settings.map(|(k, v)| (k.to_owned(), v)).into();
        assert_eq!(SceneFile::from_text(&file.to_text()).unwrap(), file);
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.ascene");
        file.write(&path).unwrap();
        assert_eq!(SceneFile::read(&path).unwrap(), file);
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn damaged_files_are_refused() {
        let object = |more: &str| {
            let text = format!(r#"{{"version":1,"objects":[{{"id":1,"name":"a"{more}}}]}}"#);
            SceneFile::from_text(&text)
        };
        assert!(object("").is_ok());
        assert!(object(r#","parent":1"#).is_err(), "its own parent");
        assert!(object(r#","parent":7"#).is_err(), "no such parent");
        assert!(object(r#"},{"id":1,"name":"b""#).is_err(), "twice");
        let place = r#","place":{"position":[1e99,0,0],"rotation":[0,0,0],"scale":[1,1,1]}"#;
        assert!(object(place).is_err(), "infinite");
        let newer = SceneFile::from_text(r#"{"version":9,"objects":[]}"#);
        assert!(matches!(newer, Err(SceneError::Newer(9))));
    }

    #[test]
    fn a_new_parent_leaves_things_where_they_are() {
        let (mut file, [house, door, tree]) = family();
        let before = file.in_world(door);
        assert!(
            before
                .translation
                .distance(Vec3::new(10.0, 0.0, -2.0).into())
                < 1e-4
        );
        assert!(file.put(&[door], Some(tree), None));
        assert!(file.in_world(door).abs_diff_eq(before, 1e-4));
        assert!(file.put(&[door], Some(house), None));
        assert!(file.in_world(door).abs_diff_eq(before, 1e-4));
        // Nothing can be inside of itself.
        assert!(!file.put(&[house], Some(door), None));
        // Only the order.
        assert!(file.put(&[tree], None, Some(house)));
        let names: Vec<_> = file.tree().iter().map(|b| b.object.name.clone()).collect();
        assert_eq!(names, ["Tree", "House", "Door"]);
    }

    #[test]
    fn children_go_and_are_copied_with_their_parents() {
        let (mut file, [house, door, _]) = family();
        assert_eq!(file.roots_of(&[door, house]), [house]);
        let copy = file.part_of(&[house]);
        let new = file.add_all(&copy, None);
        assert_eq!((file.objects().len(), new.len()), (5, 1));
        assert_eq!(file.get(new[0]).unwrap().name, "House 2");
        file.remove(&[house]);
        assert_eq!(file.objects().len(), 3);
        // A child alone keeps its place in the world.
        let (file, [_, door, _]) = family();
        let alone = file.part_of(&[door]);
        let id = alone.objects()[0].id;
        assert!(alone.in_world(id).abs_diff_eq(file.in_world(door), 1e-4));
    }

    #[test]
    fn what_is_off_turns_its_children_off() {
        let (mut file, [house, door, tree]) = family();
        file.get_mut(house).unwrap().off = true;
        let on = |id| file.tree().iter().any(|b| b.object.id == id && b.is_on);
        assert!(!on(house) && !on(door) && on(tree));
    }

    #[test]
    fn settings_point_to_the_copy_and_never_to_a_stranger() {
        let mut scene = SceneFile::default();
        let points = |object| Part::new("joint").with("to", Value::Object { object });
        let post = scene.add("Post", None, vec![]);
        let group = scene.add("Group", None, vec![]);
        let door = scene.add("Door", Some(group), vec![]);
        scene.add("Handle", Some(group), vec![points(door), points(post)]);
        let again = SceneFile::from_text(&scene.to_text()).unwrap();
        assert_eq!(again, scene);
        let target = |scene: &SceneFile, name: &str, part: usize| {
            let all = scene.objects().iter().rev();
            let object = all.clone().find(|o| o.name == name).unwrap();
            match object.parts[part].settings.get("to") {
                Some(Value::Object { object }) => Some(*object),
                _ => None,
            }
        };
        let copy = scene.part_of(&[group]);
        scene.add_all(&copy, None);
        let new_door = scene.objects().iter().rfind(|o| o.name == "Door");
        let new_door = new_door.unwrap().id;
        assert_ne!(new_door, door);
        assert_eq!(target(&scene, "Handle", 0), Some(new_door));
        assert_eq!(target(&scene, "Handle", 1), Some(post));
        // In another scene there is no post.
        let mut other = SceneFile::default();
        other.add_all(&copy, None);
        assert!(target(&other, "Handle", 0).is_some());
        assert_eq!(target(&other, "Handle", 1), None);
        scene.remove(&[post]);
        assert_eq!(target(&scene, "Handle", 1), None);
    }
}
