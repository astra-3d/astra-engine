//! Objects inside of others while a game runs: they move along, and go with them.

use std::sync::Arc;

use ae_ecs::change_detection::Tick;
use ae_ecs::lifecycle::HookContext;
use ae_ecs::prelude::*;
use ae_ecs::system::SystemParam;
use ae_ecs::world::DeferredWorld;
use ae_look::Smooth;
use ae_world::glam::Affine3A;
use ae_world::{Position, Sector, Transform};

use crate::{ObjectId, Order, PartKinds, SceneFile, Shown};

/// What is directly inside of an entity, kept in step with every [`Child`].
#[derive(Component, Debug, Default)]
pub struct Inside(Vec<Entity>);

impl Inside {
    /// The children, in the order in which they came.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = Entity> + '_ {
        self.0.iter().copied()
    }
}

fn enter(mut world: DeferredWorld<'_>, context: HookContext) {
    let entity = context.entity;
    let Some(parent) = world.get::<Child>(entity).map(|c| c.parent) else {
        return;
    };
    if let Some(mut inside) = world.get_mut::<Inside>(parent) {
        inside.0.push(entity);
        return;
    }
    world.commands().queue(move |world: &mut World| {
        // It can have gone elsewhere before this.
        let is_in = world.get::<Child>(entity).map(|c| c.parent) == Some(parent);
        if let Some(mut inside) = world.get_mut::<Inside>(parent) {
            if is_in && !inside.0.contains(&entity) {
                inside.0.push(entity);
            }
        } else if is_in && let Ok(mut parent) = world.get_entity_mut(parent) {
            parent.insert(Inside(vec![entity]));
        }
    });
}

fn leave(mut world: DeferredWorld<'_>, context: HookContext) {
    let entity = context.entity;
    let parent = world.get::<Child>(entity).map(|c| c.parent);
    if let Some(mut inside) = parent.and_then(|p| world.get_mut::<Inside>(p))
        // From the end, as those that came last usually go first.
        && let Some(at) = inside.0.iter().rposition(|e| *e == entity)
    {
        inside.0.remove(at);
    }
}

/// Moves along with another entity. [`Follow`] keeps it in its place, and what moves the
/// entity itself moves it within its parent.
#[derive(Component, Clone, Copy, Debug)]
#[component(on_insert = enter, on_discard = leave)]
pub struct Child {
    parent: Entity,
    depth: u16,
    /// The place within the parent.
    local: Affine3A,
    /// Where the parent and the entity were the last time.
    seen: [Option<At>; 2],
}

type At = (Sector, Transform);

impl Child {
    /// Of a parent that is itself inside of `depth` others.
    pub(crate) fn of(parent: Entity, depth: usize, local: Affine3A) -> Self {
        Self {
            parent,
            depth: depth.min(usize::from(u16::MAX)) as u16,
            local,
            seen: [None; 2],
        }
    }

    /// Its place within the parent, in the units of the parent.
    pub fn local(&self) -> Affine3A {
        self.local
    }

    /// What it moves along with.
    pub fn parent(&self) -> Entity {
        self.parent
    }
}

/// The part of [`FixedUpdate`](ae_app::FixedUpdate) and [`Update`](ae_app::Update) in which
/// children move to where their parents have gone. What moves things runs before it, or its
/// children come one step late.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Follow;

/// A place as a matrix, seen from the middle of a sector.
fn matrix((sector, transform): At, from: Sector) -> Affine3A {
    let mut matrix = transform.matrix();
    matrix.translation += ae_world::glam::Vec3A::from(sector.way_from(from));
    matrix
}

pub(crate) fn place(world: Affine3A, from: Sector) -> At {
    let (scale, rotation, translation) = world.to_scale_rotation_translation();
    let at = Position::new(from, translation);
    let transform = Transform {
        translation: at.local,
        rotation: rotation.normalize(),
        scale,
    };
    (at.sector, transform)
}

type Places = (&'static mut Sector, &'static mut Transform);

type Moved = Or<(Changed<Transform>, Changed<Sector>)>;

/// On a child that goes its own way and does not follow its parent, such as a crate that falls
/// out of a cart.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Loose;

/// Whether [`follow`] has something to do. It is not free.
#[doc(hidden)]
pub fn is_needed(moved: Query<(), Moved>, children: Query<(), With<Child>>) -> bool {
    !children.is_empty() && !moved.is_empty()
}

/// Brings children to where their parents are. This runs in [`Follow`]. What moves things after
/// that, near the end of a tick, adds it once more behind itself.
pub fn follow(
    mut children: Query<(Entity, &mut Child)>,
    mut places: Query<Places>,
    smooth: Query<Has<Smooth>>,
    loose: Query<(), With<Loose>>,
    mut order: Local<Vec<(u16, Entity)>>,
    mut commands: Commands,
) {
    order.clear();
    order.extend(children.iter().map(|(entity, child)| (child.depth, entity)));
    // Parents before their children. Usually it is sorted already.
    order.sort_unstable();
    for &(_, entity) in &*order {
        let Ok((_, mut child)) = children.get_mut(entity) else {
            continue;
        };
        let at = |places: &Query<Places>, e| places.get(e).ok().map(|(s, t)| (*s, *t));
        let (Some(parent), Some(now)) = (at(&places, child.parent), at(&places, entity)) else {
            continue;
        };
        let [parent_seen, own_seen] = child.seen;
        if own_seen.is_some() && loose.contains(entity) {
            if child.seen != [Some(parent), Some(now)] {
                let local = matrix(parent, parent.0).inverse() * matrix(now, parent.0);
                if local.is_finite() {
                    child.local = local;
                }
                child.seen = [Some(parent), Some(now)];
            }
            continue;
        }
        if own_seen.is_some_and(|seen| seen != now) {
            // Something moved it by itself. Its place is meant relative to where the parent
            // was at that time.
            let before = parent_seen.unwrap_or(parent);
            let local = matrix(before, before.0).inverse() * matrix(now, before.0);
            if local.is_finite() {
                child.local = local;
            }
        }
        let mut new = now;
        if own_seen.is_none() || parent_seen != Some(parent) {
            let world = matrix(parent, parent.0) * child.local;
            if world.is_finite() {
                new = place(world, parent.0);
            }
        }
        if new != now
            && let Ok((mut sector, mut transform)) = places.get_mut(entity)
        {
            sector.set_if_neq(new.0);
            *transform = new.1;
            // Both are drawn between ticks, or the child would tremble.
            if smooth.get(child.parent) == Ok(true) && smooth.get(entity) == Ok(false) {
                commands.entity(entity).insert(Smooth::default());
            }
        }
        child.seen = [Some(parent), Some(new)];
    }
}

/// An entity with everything inside of it, parents first.
pub fn with_inside(world: &World, entity: Entity) -> Vec<Entity> {
    let mut found = vec![entity];
    let mut next = 0;
    while let Some(entity) = found.get(next) {
        if let Some(inside) = world.get::<Inside>(*entity) {
            found.extend(inside.iter());
        }
        next += 1;
    }
    found
}

/// Who was put into something else or taken out, and when. It is only kept if somebody has added
/// it, who then also empties it, as scripts do.
#[derive(Resource, Debug, Default)]
pub struct Regrouped(pub Vec<(Entity, Tick)>);

/// Puts an entity into another one, or into none. It stays where it is in the world, and from
/// then on moves along. False if that is not possible, as nothing can be inside of itself.
pub fn put_in(world: &mut World, entity: Entity, parent: Option<Entity>) -> bool {
    let at = |world: &World, e| Some((*world.get::<Sector>(e)?, *world.get::<Transform>(e)?));
    if world.get_entity(entity).is_err() {
        return false;
    }
    let before = world.get::<Child>(entity).map(|c| c.parent);
    let all = with_inside(world, entity);
    if let Some(parent) = parent {
        let places = (at(world, parent), at(world, entity));
        let (Some(above), Some(own)) = places else {
            return false;
        };
        let local = matrix(above, above.0).inverse() * matrix(own, above.0);
        if all.contains(&parent) || !local.is_finite() {
            return false;
        }
        let depth = world.get::<Child>(parent).map_or(0, |c| c.depth) + 1;
        let child = Child::of(parent, usize::from(depth), local);
        world.entity_mut(entity).insert(child);
    } else {
        world.entity_mut(entity).remove::<Child>();
    }
    let now = world.change_tick();
    if before != parent
        && let Some(mut regrouped) = world.get_resource_mut::<Regrouped>()
    {
        regrouped.0.push((entity, now));
    }
    for inside in &all[1..] {
        let parent = world.get::<Child>(*inside).map(|c| c.parent);
        let above = parent.and_then(|p| world.get::<Child>(p));
        let above = above.map_or(0, |c| c.depth);
        if let Some(mut child) = world.get_mut::<Child>(*inside) {
            child.depth = above + 1;
        }
    }
    true
}

/// Takes an entity of a scene and everything inside of it out of the world, and undoes what
/// their parts have done. Other entities are only despawned.
pub fn despawn(world: &mut World, entity: Entity) {
    let kinds = world.get_resource::<PartKinds>().cloned();
    for entity in with_inside(world, entity).into_iter().rev() {
        crate::shown::strip(world, kinds.as_ref(), entity);
        // What its parts did at the end may have taken it away already.
        if world.get_entity(entity).is_ok() {
            world.despawn(entity);
        }
    }
}

/// Puts a new object without any parts into the world. It goes with the scene that is
/// [shown](crate::show), and parts can be [added](crate::add_part) to it.
pub fn create(world: &mut World, name: &str, at: (Sector, Transform)) -> Entity {
    let shown = world.get_resource::<Shown>();
    let order = shown.map_or(0, |s| s.file.objects().len() as u32);
    let copied = Copied {
        all: Arc::new([]),
        is_closed: false,
    };
    let name = ae_ecs::name::Name::new(name.to_owned());
    world.spawn((name, Order(order), at, copied)).id()
}

/// Puts another one of an object of the scene into the world, with everything inside of it.
/// The object may be turned off, so that it is only a pattern for others. Without a place it
/// is where the object is in the scene.
///
/// Gives nothing if the scene that is [shown](crate::show) has no such object.
pub fn spawn(
    world: &mut World,
    object: ObjectId,
    at: Option<(Sector, Transform)>,
) -> Option<Entity> {
    let shown = world.get_resource::<Shown>()?;
    let (file, folder) = (Arc::clone(&shown.file), shown.folder.clone());
    let order = shown_order(world, &file, object);
    make(world, &file, &folder, (object, order), at, false)
}

/// Puts a new one of a [pattern](crate::Patterns) into the world. `path` is that of its file,
/// in the folder in which files of the shown scene are looked for.
///
/// Gives nothing if the file cannot be used, which the console explains.
pub fn spawn_pattern(world: &mut World, path: &str, at: (Sector, Transform)) -> Option<Entity> {
    let shown = world.get_resource_or_init::<Shown>();
    let (folder, order) = (shown.folder.clone(), shown.file.objects().len() as u32);
    let mut patterns = world.get_resource_or_init::<crate::Patterns>();
    let file = patterns.get(&folder, path)?;
    let object = crate::pattern::first(&file)?;
    make(world, &file, &folder, (object, order), Some(at), true)
}

/// `is_closed`: numbers of objects mean only what is made here, and nothing in the scene.
fn make(
    world: &mut World,
    file: &SceneFile,
    folder: &std::path::Path,
    (object, order): (ObjectId, u32),
    at: Option<(Sector, Transform)>,
    is_closed: bool,
) -> Option<Entity> {
    let branches = branches(file, object);
    let (_, _, first) = *branches.first()?;
    let kinds = world
        .get_resource::<PartKinds>()
        .cloned()
        .unwrap_or_default();
    let (from, into) = match at {
        Some(at) => (at.0, matrix(at, at.0)),
        None => (Sector::ORIGIN, first),
    };
    // Scenes are around the middle of the world, and its new place can be far away.
    let way = into * first.inverse();
    let mut made: Vec<(ObjectId, Entity)> = Vec::new();
    for (nth, (id, depth, matrix)) in branches.into_iter().enumerate() {
        let object = file.get(id)?;
        let world_matrix = if made.is_empty() { into } else { way * matrix };
        if !world_matrix.is_finite() {
            continue;
        }
        let name = ae_ecs::name::Name::new(object.name.clone());
        let order = Order(order + nth as u32);
        let entity = world.spawn((name, order, place(world_matrix, from))).id();
        let parent = made.iter().find(|(p, _)| Some(*p) == object.parent);
        if let Some(&(parent, above)) = parent {
            let local = file.in_world(parent).inverse() * matrix;
            world
                .entity_mut(entity)
                .insert(Child::of(above, depth, local));
        }
        let parts = object.parts.iter().filter(|p| !p.off).cloned().collect();
        crate::shown::dress(world, &kinds, entity, parts, &object.name, folder);
        made.push((id, entity));
    }
    let first = made.first().map(|(_, entity)| *entity);
    let all: Arc<[_]> = made.into();
    for (_, entity) in &*all {
        if let Ok(mut entity) = world.get_entity_mut(*entity) {
            entity.insert(Copied {
                all: Arc::clone(&all),
                is_closed,
            });
        }
    }
    first
}

/// Where an object is in the list of the editor.
fn shown_order(world: &World, file: &SceneFile, object: ObjectId) -> u32 {
    let shown = world.get_resource::<Shown>();
    let known = shown.and_then(|s| world.get::<Order>(s.entity(object)?));
    known.map_or_else(
        // Patterns that are turned off have no entity.
        || {
            file.tree()
                .iter()
                .take_while(|b| b.object.id != object)
                .count() as u32
        },
        |order| order.0,
    )
}

/// On everything that was [spawned](spawn) together: which object each entity is.
#[derive(Component)]
pub(crate) struct Copied {
    all: Arc<[(ObjectId, Entity)]>,
    is_closed: bool,
}

fn find(copied: Option<&Copied>, shown: Option<&Shown>, id: ObjectId) -> Option<Entity> {
    let of_copy = copied.and_then(|c| c.all.iter().find(|(o, _)| *o == id));
    let is_closed = copied.is_some_and(|c| c.is_closed);
    of_copy
        .map(|(_, entity)| *entity)
        .or_else(|| shown.filter(|_| !is_closed)?.entity(id))
}

/// Which entity an object is, for something `from` the same scene. Things that were
/// [spawned](spawn) together find each other, and not the ones that they were made from.
pub fn entity_of(world: &World, from: Entity, id: ObjectId) -> Option<Entity> {
    let found = find(world.get(from), world.get_resource(), id)?;
    world.get_entity(found).is_ok().then_some(found)
}

/// The same as [`entity_of`] for systems.
#[derive(SystemParam)]
pub struct Objects<'w, 's> {
    shown: Option<Res<'w, Shown>>,
    copied: Query<'w, 's, &'static Copied>,
    all: Query<'w, 's, ()>,
}

impl Objects<'_, '_> {
    /// Which entity an object is, for something `from` the same scene.
    pub fn entity(&self, from: Entity, id: ObjectId) -> Option<Entity> {
        let found = find(self.copied.get(from).ok(), self.shown.as_deref(), id)?;
        self.all.contains(found).then_some(found)
    }
}

/// An object, whether or not it is on, and what is on inside of it, parents first.
fn branches(file: &SceneFile, object: ObjectId) -> Vec<(ObjectId, usize, Affine3A)> {
    let mut found: Vec<(ObjectId, usize, Affine3A)> = Vec::new();
    for branch in file.tree() {
        let own = branch.object;
        let above = found.iter().find(|(id, ..)| Some(*id) == own.parent);
        let depth = match above {
            Some((_, depth, _)) if !own.off => depth + 1,
            _ if own.id == object => 0,
            _ => continue,
        };
        found.push((own.id, depth, branch.world));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LIGHT, Part, Place, SceneFileGem, show};
    use ae_app::{App, FixedUpdate};
    use ae_ecs::name::Name;
    use ae_look::PointLight;
    use ae_world::glam::{Quat, Vec3};
    use std::path::Path;

    #[derive(Component)]
    struct Turns;

    /// A house at 10 m with a lamp 2 m to its right, which has a bulb 1 m above.
    fn start() -> (App, [ObjectId; 3]) {
        let mut app = App::new();
        app.add_gem(SceneFileGem::default());
        let turn = |mut all: Query<&mut Transform, With<Turns>>| {
            for mut transform in &mut all {
                transform.rotation *= Quat::from_rotation_y(90_f32.to_radians());
            }
        };
        app.add_systems(FixedUpdate, turn.before(Follow));
        app.run_ticks(0).unwrap();
        let mut file = SceneFile::default();
        let house = file.add("House", None, vec![]);
        let lamp = file.add("Lamp", Some(house), vec![]);
        let bulb = file.add("Bulb", Some(lamp), vec![Part::new(LIGHT)]);
        file.get_mut(house).unwrap().place = Place::at([10.0, 0.0, 0.0]);
        file.get_mut(lamp).unwrap().place = Place::at([2.0, 0.0, 0.0]);
        file.get_mut(bulb).unwrap().place = Place::at([0.0, 1.0, 0.0]);
        show(app.world_mut(), &file, Path::new(""));
        (app, [house, lamp, bulb])
    }

    fn at(app: &App, entity: Entity) -> Vec3 {
        app.world().get::<Transform>(entity).unwrap().translation
    }

    #[test]
    fn children_go_where_their_parents_go() {
        let (mut app, ids) = start();
        let [house, lamp, bulb] = ids.map(|id| app.world().resource::<Shown>().entity(id).unwrap());
        app.run_ticks(1).unwrap();
        assert_eq!(at(&app, bulb), Vec3::new(12.0, 1.0, 0.0));
        app.world_mut().entity_mut(house).insert(Turns);
        app.run_ticks(1).unwrap();
        assert!(at(&app, bulb).distance(Vec3::new(10.0, 1.0, -2.0)) < 1e-4);
        // The lamp goes on by itself, and still turns with the house.
        app.world_mut()
            .get_mut::<Transform>(lamp)
            .unwrap()
            .translation
            .z -= 3.0;
        app.run_ticks(1).unwrap();
        assert!(at(&app, lamp).distance(Vec3::new(5.0, 0.0, 0.0)) < 1e-4);
        assert!(at(&app, bulb).distance(Vec3::new(5.0, 1.0, 0.0)) < 1e-4);
        despawn(app.world_mut(), house);
        assert!(
            [house, lamp, bulb]
                .iter()
                .all(|e| app.world().get_entity(*e).is_err())
        );
    }

    #[test]
    fn something_goes_into_another_and_out_again() {
        let (mut app, ids) = start();
        let [house, lamp, bulb] = ids.map(|id| app.world().resource::<Shown>().entity(id).unwrap());
        let world = app.world_mut();
        let box_ = world.spawn(Transform::at(Vec3::new(0.0, 0.0, 5.0))).id();
        assert!(!put_in(world, house, Some(bulb)), "not into itself");
        assert!(put_in(world, lamp, Some(box_)));
        assert_eq!(with_inside(world, house), [house]);
        assert_eq!(with_inside(world, box_), [box_, lamp, bulb]);
        app.run_ticks(1).unwrap();
        assert_eq!(at(&app, bulb), Vec3::new(12.0, 1.0, 0.0));
        app.world_mut()
            .get_mut::<Transform>(box_)
            .unwrap()
            .translation
            .y = 4.0;
        app.run_ticks(1).unwrap();
        assert_eq!(at(&app, bulb), Vec3::new(12.0, 5.0, 0.0));
        assert!(put_in(app.world_mut(), lamp, None));
        despawn(app.world_mut(), box_);
        assert!(app.world().get_entity(bulb).is_ok());
    }

    #[test]
    fn a_pattern_is_put_into_the_world_many_times() {
        let (mut app, [house, lamp, _]) = start();
        let mut file = app.world().resource::<Shown>().file().clone();
        file.get_mut(lamp).unwrap().off = true;
        let world = app.world_mut();
        show(world, &file, Path::new(""));
        let count = |world: &mut World| world.query::<&PointLight>().iter(world).count();
        assert_eq!(count(world), 0);
        let there = (Sector::new(3, 0), Transform::at(Vec3::new(5.0, 0.0, 0.0)));
        let new = spawn(world, lamp, Some(there)).unwrap();
        spawn(world, lamp, None).unwrap();
        assert_eq!(count(world), 2);
        assert_eq!(world.get::<Sector>(new), Some(&Sector::new(3, 0)));
        let bulb = with_inside(world, new)[1];
        assert_eq!(world.get::<Name>(bulb).unwrap().as_str(), "Bulb");
        let lit = world.get::<Transform>(bulb).unwrap().translation;
        assert!(lit.distance(Vec3::new(5.0, 1.0, 0.0)) < 1e-4);
        despawn(world, new);
        assert_eq!(count(world), 1);
        assert!(spawn(world, ObjectId(99), None).is_none());
        assert!(spawn(world, house, None).is_some());
    }
}
