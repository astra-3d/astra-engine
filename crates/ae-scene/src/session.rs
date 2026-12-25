//! A game as it is at a moment, to go on with it later.
//!
//! Only what is different from the scene is kept, so a game that is loaded also has what was added
//! to its scenes since then.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

use ae_app::App;
use ae_ecs::entity::EntityHashMap;
use ae_ecs::name::Name;
use ae_ecs::prelude::*;
use ae_look::Hidden;
use ae_world::glam::Affine3A;
use ae_world::{Position, Sector, Transform};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::family::{self, Added, Child, Copied, Kept};
use crate::shown::{self, Parts};
use crate::{Object, ObjectId, Order, Part, PartKinds, SceneFile, Shown};

/// Where something is, exact at any distance.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct At {
    sector: [i32; 2],
    at: [f32; 3],
    turn: [f32; 4],
    scale: [f32; 3],
}

impl At {
    fn new((sector, transform): (Sector, Transform)) -> Option<Self> {
        let at = Self {
            sector: [sector.x, sector.z],
            at: transform.translation.into(),
            turn: transform.rotation.into(),
            scale: transform.scale.into(),
        };
        let numbers = at.at.iter().chain(&at.turn).chain(&at.scale);
        numbers.copied().all(f32::is_finite).then_some(at)
    }

    fn get(self) -> (Sector, Transform) {
        let transform = Transform {
            translation: self.at.into(),
            rotation: ae_world::glam::Quat::from_array(self.turn),
            scale: self.scale.into(),
        };
        let place = Position::new(Sector::new(self.sector[0], self.sector[1]), self.at.into());
        (
            place.sector,
            Transform {
                translation: place.local,
                ..transform
            },
        )
    }
}

/// An object: 0 and its number in the scene, or the number of a [`Group`] and its own in there.
type Link = (usize, u32);

/// What an object is inside of, and where in there.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Inside {
    of: Link,
    at: At,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Where {
    /// Not inside of anything.
    Free(At),
    In(Inside),
}

/// What is different at an object, or all of it if it is not from the scene.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Change {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    place: Option<Where>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parts: Option<Vec<Part>>,
    #[serde(default, skip_serializing_if = "is_false")]
    hidden: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    kept: bool,
    /// The group that came with it, if it stands for an added scene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    brought: Option<usize>,
    /// What others know about it, by their names.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    more: More,
}

/// What scripts and gems know about an object, by their names.
pub type More = BTreeMap<String, Json>;

fn is_false(v: &bool) -> bool {
    !v
}

/// Objects that were made together while the game ran.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Group {
    is_closed: bool,
    objects: BTreeMap<u32, Change>,
}

/// A game as it is at a moment: which objects of the scene are gone or different, and what was made
/// since. [`Session::of`] takes it from a world, and [`resume`](Self::resume) goes on with it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Session {
    gone: Vec<u32>,
    scene: BTreeMap<u32, Change>,
    made: Vec<Group>,
    /// What gems [keep](KeepInGames), by their names.
    gems: BTreeMap<String, Json>,
}

/// On every entity of a scene that was there when the game was saved with which one goes on.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Resumed;

/// Numbers that are as good as equal, after a matrix was taken apart and put together.
fn is_same(a: Affine3A, b: Affine3A) -> bool {
    let size = b.translation.abs().max_element().max(1.0);
    a.abs_diff_eq(b, 1e-5 * size.max(10.0))
}

impl Session {
    /// What there is now. `more` is what others know about each entity.
    pub fn of(world: &mut World, mut more: EntityHashMap<More>) -> Self {
        let mut session = Self::default();
        let mut links: EntityHashMap<Link> = EntityHashMap::default();
        let mut scene: Vec<(ObjectId, Entity)> = Vec::new();
        if let Some(shown) = world.get_resource::<Shown>() {
            for (id, entity) in shown.all() {
                if world.get_entity(entity).is_ok() {
                    links.insert(entity, (0, id.0));
                    scene.push((id, entity));
                } else {
                    session.gone.push(id.0);
                }
            }
        }
        session.gone.sort_unstable();
        let mut groups: Vec<Copied> = Vec::new();
        let mut known = HashSet::new();
        let mut copies = world.query::<&Copied>();
        for copied in copies.iter(world) {
            if known.insert(copied.number()) {
                groups.push(copied.clone());
            }
        }
        // In the order in which they were made, as far as it is known.
        groups.sort_by_key(|g| g.all().iter().map(|(_, e)| e.index()).min());
        let groups = groups.into_iter().map(|group| {
            let is_there = |&(_, entity): &(ObjectId, Entity)| {
                let own = world.get::<Copied>(entity);
                // What is kept is also from the scene, as long as that is shown.
                !links.contains_key(&entity)
                    && own.is_some_and(|own| own.number() == group.number())
            };
            let all: Vec<_> = group.all().iter().copied().filter(is_there).collect();
            (group.is_closed(), all)
        });
        let groups: Vec<_> = groups.filter(|(_, all)| !all.is_empty()).collect();
        for (nth, (_, all)) in groups.iter().enumerate() {
            links.extend(all.iter().map(|(id, entity)| (*entity, (nth + 1, id.0))));
        }
        let file = world.get_resource::<Shown>().map(Shown::shared);
        let file = file.unwrap_or_default();
        let objects: HashMap<ObjectId, &Object> =
            file.objects().iter().map(|o| (o.id, o)).collect();
        for (id, entity) in scene {
            let own = more.remove(&entity).unwrap_or_default();
            let first = objects.get(&id).copied();
            let change = change(world, entity, &links, own, first);
            if change != Change::default() {
                session.scene.insert(id.0, change);
            }
        }
        for (is_closed, all) in groups {
            let objects = all.into_iter().map(|(id, entity)| {
                let own = more.remove(&entity).unwrap_or_default();
                (id.0, change(world, entity, &links, own, None))
            });
            let objects = objects.collect();
            session.made.push(Group { is_closed, objects });
        }
        for keeper in world
            .get_resource::<Keepers>()
            .map_or(vec![], |k| k.0.clone())
        {
            session
                .gems
                .insert(keeper.name.into(), (keeper.save)(world));
        }
        session
    }

    /// Shows a scene and makes everything as it was. What others know is given back to `more`,
    /// for each entity that has something.
    pub fn resume(
        self,
        world: &mut World,
        file: &SceneFile,
        mut more: impl FnMut(&mut World, Entity, More),
    ) {
        forget_kept(world);
        crate::open(world, file);
        let entity = |world: &World, id: u32| {
            let shown = world.get_resource::<Shown>();
            shown.and_then(|s| s.entity(ObjectId(id)))
        };
        for id in &self.gone {
            if let Some(entity) = entity(world, *id)
                && world.get_entity(entity).is_ok()
            {
                family::despawn(world, entity);
            }
        }
        let mut links: HashMap<Link, Entity> = HashMap::new();
        let mut all: Vec<(Entity, Change)> = Vec::new();
        if let Some(shown) = world.get_resource::<Shown>() {
            links.extend(shown.all().map(|(id, entity)| ((0, id.0), entity)));
        }
        for (id, change) in self.scene {
            // The object can be gone from the scene since then.
            if let Some(entity) = entity(world, id).filter(|e| world.get_entity(*e).is_ok()) {
                all.push((entity, change));
            }
        }
        let order = file.objects().len() as u32;
        for (nth, group) in self.made.into_iter().enumerate() {
            let mut own = Vec::with_capacity(group.objects.len());
            for (id, change) in group.objects {
                let at = (Sector::ORIGIN, Transform::IDENTITY);
                let entity = world.spawn((Order(order), at)).id();
                links.insert((nth + 1, id), entity);
                own.push((ObjectId(id), entity));
                all.push((entity, change));
            }
            Copied::add(world, own, group.is_closed);
        }
        for (entity, change) in &all {
            change.put(world, *entity, &links);
        }
        settle(world);
        let folder = world.get_resource::<Shown>().map(|s| s.folder.clone());
        let folder = folder.unwrap_or_default();
        let kinds = world.get_resource::<PartKinds>().cloned();
        let kinds = kinds.unwrap_or_default();
        for (entity, change) in all {
            if let Some(parts) = change.parts {
                let name = world.get::<Name>(entity).map(ToString::to_string);
                let name = name.unwrap_or_default();
                shown::dress(world, &kinds, entity, parts, &name, &folder);
            }
            if !change.more.is_empty() {
                more(world, entity, change.more);
            }
        }
        for keeper in world
            .get_resource::<Keepers>()
            .map_or(vec![], |k| k.0.clone())
        {
            // One that was added to the game since then has nothing.
            if let Some(kept) = self.gems.get(keeper.name) {
                (keeper.load)(world, kept);
            }
        }
        for entity in links.into_values() {
            if let Ok(mut entity) = world.get_entity_mut(entity) {
                entity.insert(Resumed);
            }
        }
    }
}

/// Everything that was [kept](crate::keep) goes with its scene after this.
pub fn forget_kept(world: &mut World) {
    let mut kept = world.query_filtered::<Entity, With<Kept>>();
    for entity in kept.iter(world).collect::<Vec<_>>() {
        family::despawn(world, entity);
    }
}

fn place_of(world: &World, entity: Entity) -> Option<(Sector, Transform)> {
    Some((
        *world.get::<Sector>(entity)?,
        *world.get::<Transform>(entity)?,
    ))
}

/// Where an entity is within another one.
fn within(world: &World, parent: Entity, entity: Entity) -> Option<Affine3A> {
    let (above, own) = (place_of(world, parent)?, place_of(world, entity)?);
    let local = family::matrix(above, above.0).inverse() * family::matrix(own, above.0);
    local.is_finite().then_some(local)
}

/// What is to be kept of an entity. That is only what is different, if it is an object of the scene.
fn change(
    world: &World,
    entity: Entity,
    links: &EntityHashMap<Link>,
    more: More,
    object: Option<&Object>,
) -> Change {
    let parent = world.get::<Child>(entity).map(Child::parent);
    let inside = parent.and_then(|parent| {
        let of = *links.get(&parent)?;
        let local = within(world, parent, entity)?;
        let is_as_before = object.is_some_and(|object| {
            object.parent.is_some_and(|p| of == (0, p.0)) && is_same(local, object.place.matrix())
        });
        if is_as_before {
            return Some(None);
        }
        let at = At::new(family::place(local, Sector::ORIGIN))?;
        Some(Some(Where::In(Inside { of, at })))
    });
    let place = inside.unwrap_or_else(|| {
        let now = place_of(world, entity)?;
        let is_as_before = object.is_some_and(|object| {
            let shown = world.get_resource::<Shown>();
            let first = shown.and_then(|s| s.place(object.id));
            let is_there = first.is_some_and(|f| is_same(family::matrix(now, Sector::ORIGIN), f));
            object.parent.is_none() && is_there
        });
        Some(Where::Free(At::new(now).filter(|_| !is_as_before)?))
    });
    let brought = world.get::<Added>(entity).and_then(|a| {
        let first = a.0.iter().find_map(|e| links.get(e))?;
        Some(first.0)
    });
    let name = world.get::<Name>(entity).map(Name::as_str);
    let name = name.filter(|name| object.is_none_or(|o| o.name != *name));
    let parts = world.get::<Parts>(entity).filter(|parts| {
        let is_new = |o: &Object| !parts.0.iter().eq(o.parts.iter().filter(|p| !p.off));
        object.is_none_or(is_new)
    });
    Change {
        name: name.map(Into::into),
        place,
        parts: parts.map(|p| p.0.clone()),
        hidden: world.get::<Hidden>(entity).is_some(),
        kept: world.get::<Kept>(entity).is_some(),
        brought,
        more,
    }
}

impl Change {
    fn put(&self, world: &mut World, entity: Entity, links: &HashMap<Link, Entity>) {
        if let Some(name) = &self.name {
            world.entity_mut(entity).insert(Name::new(name.clone()));
        }
        let mut entity = world.entity_mut(entity);
        if self.hidden {
            entity.insert(Hidden);
        }
        if self.kept {
            entity.insert(Kept);
        }
        if let Some(brought) = self.brought {
            let all = links.iter().filter(|((group, _), _)| *group == brought);
            let all = all.map(|(_, entity)| *entity).collect();
            entity.insert(Added(all));
        }
        match self.place {
            Some(Where::Free(at)) => {
                entity.remove::<Child>();
                entity.insert(at.get());
            }
            Some(Where::In(inside)) => {
                let local = family::matrix(inside.at.get(), Sector::ORIGIN);
                if let Some(parent) = links.get(&inside.of) {
                    entity.insert(Child::of(*parent, 0, local));
                }
            }
            None => {}
        }
    }
}

/// Finds out how deep everything is inside of others, and brings it to its place.
fn settle(world: &mut World) {
    let mut children = world.query::<(Entity, &Child)>();
    let mut order: Vec<(usize, Entity)> = (children.iter(world))
        .map(|(entity, child)| {
            let above = |e: &Entity| world.get::<Child>(*e).map(Child::parent);
            let depth = std::iter::successors(Some(child.parent()), above);
            // Never without end, whatever is in the file.
            (depth.take(usize::from(u16::MAX)).count(), entity)
        })
        .collect();
    order.sort_unstable();
    for (depth, entity) in order {
        let Some(child) = world.get::<Child>(entity).copied() else {
            continue;
        };
        let parent = child.parent();
        let above = place_of(world, parent);
        let mut entity = world.entity_mut(entity);
        let Some(above) = above else {
            entity.remove::<Child>();
            continue;
        };
        entity.insert(Child::of(parent, depth, child.local()));
        let matrix = family::matrix(above, above.0) * child.local();
        if matrix.is_finite() {
            entity.insert(family::place(matrix, above.0));
        }
    }
}

type Save = fn(&mut World) -> Json;
type Load = fn(&mut World, &Json);

#[derive(Clone, Copy)]
struct Keeper {
    name: &'static str,
    save: Save,
    load: Load,
}

/// What gems want in a saved game.
#[derive(Resource, Default)]
struct Keepers(Vec<Keeper>);

impl fmt::Debug for Keepers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.0.iter().map(|k| k.name))
            .finish()
    }
}

/// Puts more into saved games than objects, such as land that was dug up. For gems.
pub trait KeepInGames {
    /// Adds something under a name. `save` gives it when a game is saved, and `load` gets it back
    /// after the scene is there and before scripts start. It is not called for games that were
    /// saved without it.
    fn keep_in_games(&mut self, name: &'static str, save: Save, load: Load) -> &mut Self;
}

impl KeepInGames for App {
    fn keep_in_games(&mut self, name: &'static str, save: Save, load: Load) -> &mut Self {
        self.init_resource::<Keepers>();
        let mut keepers = self.world_mut().resource_mut::<Keepers>();
        keepers.0.retain(|k| k.name != name);
        keepers.0.push(Keeper { name, save, load });
        self
    }
}
