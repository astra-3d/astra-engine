//! What parts there are, what they can be set to, and what they become.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use ae_app::App;
use ae_ecs::prelude::*;
use ae_world::glam::Vec3;

use crate::{Ahead, Object, ObjectId, Part, Value};

/// What a property holds, with its default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Holds {
    /// On or off.
    Switch(bool),
    /// A number within a range.
    Number {
        /// What it is if nothing is set.
        default: f32,
        /// The least and the greatest.
        range: (f32, f32),
        /// Such as `m`, or nothing.
        unit: &'static str,
    },
    /// A number without digits after the point. Exact up to 16 million.
    Whole {
        /// What it is if nothing is set.
        default: i32,
        /// The least and the greatest.
        range: (i32, i32),
    },
    /// Three numbers, such as a direction or a size.
    Vector([f32; 3]),
    /// Red, green and blue from 0 to 1, as people write colours.
    Color([f32; 3]),
    /// One of several names. The first is the default.
    Choice(&'static [&'static str]),
    /// The path of a file in the project, with one of these endings.
    File(&'static [&'static str]),
    /// Another object of the scene, or none.
    Object,
    /// Any text, with its default.
    Text(&'static str),
    /// Any number of the same.
    List {
        /// What each of them is: one property with the key [`Settings::ITEM`].
        of: &'static [Property],
        /// Those that are there if nothing is set.
        default: &'static [Value],
    },
    /// Several properties together.
    Group(&'static [Property]),
}

impl Holds {
    /// What it is if nothing is set, as a value.
    pub fn default_value(&self) -> Value {
        match *self {
            Self::Switch(on) => Value::Switch(on),
            Self::Number { default, .. } => Value::Number(default),
            Self::Whole { default, .. } => Value::Number(default as f32),
            Self::Vector(v) | Self::Color(v) => Value::Vector(v),
            Self::Choice(names) => Value::Text(names.first().copied().unwrap_or_default().into()),
            Self::Text(text) => Value::Text(text.into()),
            // An empty text is no file and no object.
            Self::File(_) | Self::Object => Value::Text(String::new()),
            Self::List { default, .. } => Value::List {
                list: default.to_vec(),
            },
            Self::Group(all) => Value::Group {
                group: (all.iter())
                    .map(|p| (p.key.into(), p.holds.default_value()))
                    .collect(),
            },
        }
    }
}

/// Something that a part can be set to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Property {
    /// Its name in files. Changing it breaks them.
    pub key: &'static str,
    /// Its name for people.
    pub label: &'static str,
    /// What it does, in a sentence.
    pub about: &'static str,
    /// What it holds.
    pub holds: Holds,
    /// Only of use while a choice, named by its key, is one of these.
    pub only: Option<(&'static str, &'static [&'static str])>,
}

impl Property {
    /// A property that is always of use.
    pub const fn new(
        key: &'static str,
        label: &'static str,
        about: &'static str,
        holds: Holds,
    ) -> Self {
        Self {
            key,
            label,
            about,
            holds,
            only: None,
        }
    }

    /// Only of use while the choice `key` is one of `names`.
    #[must_use]
    pub const fn only(mut self, key: &'static str, names: &'static [&'static str]) -> Self {
        self.only = Some((key, names));
        self
    }

    /// A number.
    pub const fn number(
        key: &'static str,
        label: &'static str,
        about: &'static str,
        default: f32,
        range: (f32, f32),
        unit: &'static str,
    ) -> Self {
        let holds = Holds::Number {
            default,
            range,
            unit,
        };
        Self::new(key, label, about, holds)
    }
}

type Build = dyn Fn(&mut World, Entity, &Settings<'_>, &Path) + Send + Sync;
type Edit = dyn Fn(&mut Draft) + Send + Sync;
type Outline = dyn Fn(&World, Entity) -> Vec<Vec<Vec3>> + Send + Sync;
type Needs = dyn Fn(&World, &Settings<'_>, &Path) -> Option<Ahead> + Send + Sync;
type Remove = dyn Fn(&mut World, Entity) + Send + Sync;

/// A kind of part: what it is called, what it can be set to and what it becomes.
#[derive(Clone)]
pub struct PartKind {
    /// Its name in files. Changing it breaks them.
    pub key: &'static str,
    /// Its name for people.
    pub name: &'static str,
    /// What it does, in a sentence.
    pub about: &'static str,
    /// What it can be set to.
    pub properties: &'static [Property],
    /// The file in which it is written, if it is a script.
    pub source: Option<&'static str>,
    /// Objects that get a part with one of these keys get this one too.
    pub goes_with: &'static [&'static str],
    outline: Option<Arc<Outline>>,
    build: Arc<Build>,
    remove: Arc<Remove>,
    edit: Option<Arc<Edit>>,
    needs: Option<Arc<Needs>>,
}

impl fmt::Debug for PartKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("PartKind").field(&self.key).finish()
    }
}

impl PartKind {
    /// A part that becomes one component, or a bundle of them.
    ///
    /// ```
    /// use ae_ecs::prelude::*;
    /// use ae_scene::{PartKind, Property};
    ///
    /// #[derive(Component)]
    /// struct Spin(f32);
    ///
    /// const SPIN: &[Property] =
    ///     &[Property::number("speed", "Speed", "Turns in a second.", 0.5, (-10.0, 10.0), "/s")];
    ///
    /// let kind = PartKind::new("spin", "Spin", "Turns around the upright axis.", SPIN, |set| {
    ///     Spin(set.number("speed"))
    /// });
    /// assert_eq!(kind.key, "spin");
    /// ```
    pub fn new<B: Bundle>(
        key: &'static str,
        name: &'static str,
        about: &'static str,
        properties: &'static [Property],
        make: impl Fn(&Settings<'_>) -> B + Send + Sync + 'static,
    ) -> Self {
        Self::with(
            key,
            name,
            about,
            properties,
            move |world, entity, settings, _| {
                world.entity_mut(entity).insert(make(settings));
            },
            |world, entity| {
                world.entity_mut(entity).remove::<B>();
            },
        )
    }

    /// A part that does more than adding a component. `build` also gets the folder of the
    /// project, and `remove` undoes what it did.
    pub fn with(
        key: &'static str,
        name: &'static str,
        about: &'static str,
        properties: &'static [Property],
        build: impl Fn(&mut World, Entity, &Settings<'_>, &Path) + Send + Sync + 'static,
        remove: impl Fn(&mut World, Entity) + Send + Sync + 'static,
    ) -> Self {
        Self {
            key,
            name,
            about,
            properties,
            source: None,
            goes_with: &[],
            outline: None,
            build: Arc::new(build),
            remove: Arc::new(remove),
            edit: None,
            needs: None,
        }
    }

    /// Says that it is a script, and in which file it is written.
    #[must_use]
    pub fn written_in(mut self, file: &'static str) -> Self {
        self.source = Some(file);
        self
    }

    /// Runs when somebody changes its settings in the editor, and may change more of the object.
    #[must_use]
    pub fn looked_after(mut self, edit: impl Fn(&mut Draft) + Send + Sync + 'static) -> Self {
        self.edit = Some(Arc::new(edit));
        self
    }

    /// Says what has to be read before it can be built, such as a file, so that scenes can be
    /// [read ahead](crate::load) in another thread. Nothing if it is there already.
    #[must_use]
    pub fn read_ahead(
        mut self,
        needs: impl Fn(&World, &Settings<'_>, &Path) -> Option<Ahead> + Send + Sync + 'static,
    ) -> Self {
        self.needs = Some(Arc::new(needs));
        self
    }

    /// Lets the editor add it together with any of these other parts. A new shape has a
    /// collider in this way, and people can take it off again.
    #[must_use]
    pub fn along_with(mut self, keys: &'static [&'static str]) -> Self {
        self.goes_with = keys;
        self
    }

    /// Shows in the editor what cannot be seen: lines from point to point around a selected
    /// object. They are in metres from its place and turn with it, but its scale does not
    /// change them.
    #[must_use]
    pub fn outlined(
        mut self,
        lines: impl Fn(&World, Entity) -> Vec<Vec<Vec3>> + Send + Sync + 'static,
    ) -> Self {
        self.outline = Some(Arc::new(lines));
        self
    }

    /// The lines around an entity with this part.
    pub fn outline(&self, world: &World, entity: Entity) -> Vec<Vec<Vec3>> {
        let lines = self.outline.as_ref();
        lines.map(|lines| lines(world, entity)).unwrap_or_default()
    }

    /// The property with a key.
    pub fn property(&self, key: &str) -> Option<&'static Property> {
        self.properties.iter().find(|p| p.key == key)
    }

    /// What a part of this kind is set to.
    pub fn read<'a>(&self, part: &'a Part) -> Settings<'a> {
        Settings {
            properties: self.properties,
            values: Values::Named(&part.settings),
        }
    }

    pub(crate) fn build(&self, world: &mut World, entity: Entity, part: &Part, folder: &Path) {
        (self.build)(world, entity, &self.read(part), folder);
    }

    pub(crate) fn needs(&self, world: &World, part: &Part, folder: &Path) -> Option<Ahead> {
        self.needs.as_ref()?(world, &self.read(part), folder)
    }

    pub(crate) fn remove(&self, world: &mut World, entity: Entity) {
        (self.remove)(world, entity);
    }
}

/// What a part is set to. Values that are missing, of the wrong kind or out of range become the
/// default or the nearest that is allowed, so a damaged file cannot do harm.
#[derive(Clone, Copy, Debug)]
pub struct Settings<'a> {
    properties: &'static [Property],
    values: Values<'a>,
}

#[derive(Clone, Copy, Debug)]
enum Values<'a> {
    Named(&'a BTreeMap<String, Value>),
    /// The one of an item of a list.
    One(&'a Value),
}

static NOTHING: BTreeMap<String, Value> = BTreeMap::new();

impl<'a> Settings<'a> {
    /// The key under which each of [`list`](Self::list) has its value.
    pub const ITEM: &'static str = "item";

    /// One value with what it can be, under the key [`ITEM`](Self::ITEM).
    pub fn of(item: &'static [Property; 1], value: &'a Value) -> Self {
        Self {
            properties: item,
            values: Values::One(value),
        }
    }

    fn set_to(&self, key: &str) -> Option<&'a Value> {
        match self.values {
            Values::Named(all) => all.get(key),
            Values::One(value) => Some(value),
        }
    }

    /// What a property holds.
    pub fn holds(&self, key: &str) -> Option<Holds> {
        self.find(key).map(|(holds, _)| holds)
    }

    /// What something is set to, or its default. Nothing if there is no such property.
    pub fn value(&self, key: &str) -> Option<Value> {
        let (holds, value) = self.find(key)?;
        Some(value.cloned().unwrap_or_else(|| holds.default_value()))
    }

    /// The items of a list. Each of them has its value under [`ITEM`](Self::ITEM). Empty if
    /// there is no such property.
    pub fn list(&self, key: &str) -> impl Iterator<Item = Settings<'a>> + use<'a> {
        let (properties, items): (&'static [Property], &'a [Value]) = match self.find(key) {
            Some((Holds::List { of, .. }, Some(Value::List { list }))) => (of, list),
            Some((Holds::List { of, default }, _)) => (of, default),
            _ => (&[], &[]),
        };
        items.iter().map(move |value| Settings {
            properties,
            values: Values::One(value),
        })
    }

    /// What is in a group. Empty if there is no such property.
    pub fn group(&self, key: &str) -> Settings<'a> {
        let (properties, values): (&'static [Property], _) = match self.find(key) {
            Some((Holds::Group(all), Some(Value::Group { group }))) => (all, group),
            Some((Holds::Group(all), _)) => (all, &NOTHING),
            _ => (&[], &NOTHING),
        };
        Settings {
            properties,
            values: Values::Named(values),
        }
    }

    fn find(&self, key: &str) -> Option<(Holds, Option<&'a Value>)> {
        let property = self.properties.iter().find(|p| p.key == key)?;
        Some((property.holds, self.set_to(key)))
    }

    /// Whether something is on. False if there is no such property.
    pub fn switch(&self, key: &str) -> bool {
        match self.find(key) {
            Some((Holds::Switch(_), Some(Value::Switch(on)))) => *on,
            Some((Holds::Switch(default), _)) => default,
            _ => false,
        }
    }

    /// A number. 0 if there is no such property.
    pub fn number(&self, key: &str) -> f32 {
        match self.find(key) {
            Some((Holds::Number { range, .. }, Some(Value::Number(v)))) => {
                v.clamp(range.0, range.1)
            }
            Some((Holds::Number { default, .. }, _)) => default,
            _ => 0.0,
        }
    }

    /// A number without digits after the point. 0 if there is no such property.
    pub fn whole(&self, key: &str) -> i32 {
        match self.find(key) {
            Some((Holds::Whole { range, .. }, Some(Value::Number(v)))) => {
                (v.round() as i32).clamp(range.0, range.1)
            }
            Some((Holds::Whole { default, .. }, _)) => default,
            _ => 0,
        }
    }

    /// Three numbers. 0 if there is no such property.
    pub fn vector(&self, key: &str) -> [f32; 3] {
        match self.find(key) {
            Some((Holds::Vector(_), Some(Value::Vector(v)))) => *v,
            Some((Holds::Vector(default), _)) => default,
            _ => [0.0; 3],
        }
    }

    /// A colour as people write it; see [`linear`](crate::linear). Black if there is no such
    /// property.
    pub fn color(&self, key: &str) -> [f32; 3] {
        match self.find(key) {
            Some((Holds::Color(_), Some(Value::Vector(v)))) => v.map(|v| v.clamp(0.0, 1.0)),
            Some((Holds::Color(default), _)) => default,
            _ => [0.0; 3],
        }
    }

    /// The chosen name. Empty if there is no such property.
    pub fn choice(&self, key: &str) -> &'static str {
        let Some((Holds::Choice(names), value)) = self.find(key) else {
            return "";
        };
        let chosen = match value {
            Some(Value::Text(text)) => names.iter().find(|n| *n == text),
            _ => None,
        };
        chosen.or(names.first()).copied().unwrap_or_default()
    }

    /// A text or the path of a file. The default, or empty, if nothing is set.
    pub fn text(&self, key: &str) -> &'a str {
        match self.set_to(key) {
            Some(Value::Text(text)) => text,
            _ => match self.find(key) {
                Some((Holds::Text(default), _)) => default,
                _ => "",
            },
        }
    }

    /// Another object of the scene. [`Objects`](crate::Objects) says which entity it is.
    pub fn object(&self, key: &str) -> Option<ObjectId> {
        match self.find(key) {
            Some((Holds::Object, Some(Value::Object { object }))) => Some(*object),
            _ => None,
        }
    }

    /// Whether a property is of use with the other settings.
    pub fn is_used(&self, property: &Property) -> bool {
        property
            .only
            .is_none_or(|(key, names)| names.contains(&self.choice(key)))
    }
}

/// Something that is set by itself, because of what somebody has changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// The part.
    pub part: String,
    /// The property.
    pub key: String,
    /// What it is now.
    pub value: Value,
}

/// An object that somebody edits, for [`PartKind::looked_after`].
#[derive(Debug)]
pub struct Draft {
    object: Object,
    kinds: PartKinds,
    changes: Vec<Change>,
}

impl Draft {
    /// The object as it is now.
    pub fn object(&self) -> &Object {
        &self.object
    }

    /// What one of its parts is set to.
    pub fn read(&self, part: &str) -> Option<Settings<'_>> {
        Some(self.kinds.get(part)?.read(self.object.part(part)?))
    }

    /// Sets one of its parts. Says whether there is such a setting.
    pub fn set(&mut self, part: &str, key: &str, value: Value) -> bool {
        let known = self.kinds.get(part).and_then(|k| k.property(key));
        let own = self.object.parts.iter_mut().find(|p| p.kind == part);
        let (Some(_), Some(own), true) = (known, own, value.is_finite()) else {
            return false;
        };
        if own.settings.get(key) != Some(&value) {
            own.settings.insert(key.into(), value.clone());
            self.changes.push(Change {
                part: part.into(),
                key: key.into(),
                value,
            });
        }
        true
    }
}

/// All kinds of parts that a project has.
#[derive(Resource, Clone, Debug, Default)]
pub struct PartKinds(Vec<PartKind>, Vec<Offer>);

/// Something that the editor offers to add, ready to use: an object with some parts.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    /// The menu in which it is.
    pub menu: &'static str,
    /// What the object is called.
    pub name: &'static str,
    /// What it is made of.
    pub parts: Vec<Part>,
}

impl PartKinds {
    /// Adds a kind, or puts it in the place of the one with the same key.
    pub fn add(&mut self, kind: PartKind) {
        match self.0.iter_mut().find(|k| k.key == kind.key) {
            Some(old) => *old = kind,
            None => self.0.push(kind),
        }
    }

    /// Adds everything of others.
    pub(crate) fn add_all(&mut self, others: Self) {
        for kind in others.0 {
            self.add(kind);
        }
        self.1.extend(others.1);
    }

    /// What the editor offers besides the objects that it knows itself.
    pub fn offers(&self) -> &[Offer] {
        &self.1
    }

    /// What else to set after somebody has changed some parts of an object, as those parts
    /// [wish](PartKind::looked_after). A link has to be [over](Object::over) its pattern.
    pub fn look_after(&self, object: Object, changed: &[String]) -> Vec<Change> {
        let mut draft = Draft {
            object,
            kinds: self.clone(),
            changes: vec![],
        };
        for kind in changed {
            if let Some(edit) = self.get(kind).and_then(|k| k.edit.as_ref()) {
                edit(&mut draft);
            }
        }
        draft.changes
    }

    /// The kind with a key.
    pub fn get(&self, key: &str) -> Option<&PartKind> {
        self.0.iter().find(|k| k.key == key)
    }

    /// Those that [go along with](PartKind::along_with) a part.
    pub fn company(&self, key: &str) -> impl Iterator<Item = &PartKind> {
        self.iter().filter(move |k| k.goes_with.contains(&key))
    }

    /// All kinds, in the order in which they were added.
    pub fn iter(&self) -> impl Iterator<Item = &PartKind> {
        self.0.iter()
    }
}

/// Adds kinds of parts to an application.
pub trait AddPart {
    /// Adds a kind of part, which scenes can use and the editor offers.
    fn add_part(&mut self, kind: PartKind) -> &mut Self;
    /// Lets the editor offer an object that is made of such parts.
    fn add_offer(&mut self, offer: Offer) -> &mut Self;
}

impl AddPart for App {
    fn add_part(&mut self, kind: PartKind) -> &mut Self {
        self.init_resource::<PartKinds>();
        self.world_mut().resource_mut::<PartKinds>().add(kind);
        self
    }

    fn add_offer(&mut self, offer: Offer) -> &mut Self {
        self.init_resource::<PartKinds>();
        self.world_mut().resource_mut::<PartKinds>().1.push(offer);
        self
    }
}
