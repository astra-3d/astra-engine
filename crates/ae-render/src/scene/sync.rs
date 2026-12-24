//! Keeps the [`Scene`] in step with the entities of the world.

use ae_ecs::entity::EntityHashMap;
use ae_ecs::prelude::*;
use ae_look::{Hidden, PointLight, SpotLight, Watched};
use ae_world::{Sector, Transform};

use super::{InstanceId, MeshId, Scene};
use crate::{Screen, View};

/// Draws a mesh at the entity's [`Transform`].
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[require(Transform)]
pub struct MeshInstance(pub MeshId);

pub(super) fn hide(
    hidden: On<Insert<Hidden>>,
    mut instances: ResMut<Instances>,
    mut lamps: ResMut<crate::lights::Lamps>,
) {
    instances.gone.push(hidden.entity);
    lamps.forget(hidden.entity);
}

type Seen = (
    Option<&'static mut MeshInstance>,
    Option<&'static mut PointLight>,
    Option<&'static mut SpotLight>,
);

/// What comes back has to look as if it had changed.
pub(super) fn unhide(hidden: On<Remove<Hidden>>, mut all: Query<Seen>) {
    let Ok((mesh, point, spot)) = all.get_mut(hidden.entity) else {
        return;
    };
    if let Some(mut mesh) = mesh {
        mesh.set_changed();
    }
    if let Some(mut point) = point {
        point.set_changed();
    }
    if let Some(mut spot) = spot {
        spot.set_changed();
    }
}

/// Which entity is which instance, and what has disappeared since the last frame.
#[derive(Resource, Default)]
pub struct Instances {
    of: EntityHashMap<(MeshId, InstanceId)>,
    /// By the slot of the instance. Free slots keep the last one.
    entities: Vec<Entity>,
    gone: Vec<Entity>,
}

impl Instances {
    /// The instance that shows an entity.
    pub fn id(&self, entity: Entity) -> Option<InstanceId> {
        self.of.get(&entity).map(|&(_, id)| id)
    }

    /// None for instances that were added without an entity.
    pub(super) fn entity(&self, id: InstanceId) -> Option<Entity> {
        let entity = *self.entities.get(id.0 as usize)?;
        (self.id(entity) == Some(id)).then_some(entity)
    }
}

/// Remembers entities that are no longer drawn. Bevy's own record only reaches back two
/// ticks, and a slow frame can span more.
pub(super) fn forget(removed: On<Remove<MeshInstance>>, mut instances: ResMut<Instances>) {
    instances.gone.push(removed.entity);
}

type Drawn = (
    Entity,
    &'static MeshInstance,
    &'static Sector,
    &'static Transform,
    Option<&'static super::Posed>,
);
type Moved = Or<(
    Changed<MeshInstance>,
    Changed<Sector>,
    Changed<Transform>,
    Changed<super::Posed>,
)>;

pub(super) fn sync(
    mut scene: ResMut<Scene>,
    mut instances: ResMut<Instances>,
    changed: Query<Drawn, (Moved, Without<Hidden>)>,
) {
    let Instances { of, entities, gone } = &mut *instances;
    for entity in gone.drain(..) {
        if let Some((_, id)) = of.remove(&entity) {
            scene.remove_instance(id);
        }
    }
    for (entity, &MeshInstance(mesh), &sector, transform, pose) in &changed {
        let id = match of.get(&entity) {
            Some(&(before, id)) if before == mesh => {
                scene.move_instance(id, sector, transform.matrix());
                id
            }
            before => {
                if let Some(&(_, id)) = before {
                    scene.remove_instance(id);
                }
                let id = scene.add_instance(mesh, sector, transform.matrix());
                of.insert(entity, (mesh, id));
                let slot = id.0 as usize;
                if entities.len() <= slot {
                    entities.resize(slot + 1, Entity::PLACEHOLDER);
                }
                entities[slot] = entity;
                id
            }
        };
        scene.set_pose(id, pose.copied());
    }
}

/// Answers those who want to know whether something is in the picture.
pub(super) fn watch(world: &mut World, watched: &mut QueryState<(Entity, &mut Watched)>) {
    if watched.is_empty(world, world.last_change_tick(), world.read_change_tick()) {
        return;
    }
    let size = world.resource::<Screen>().size;
    let view = if size.contains(&0) {
        None
    } else {
        View::of_frame(world, size)
    };
    world.resource_scope(|world, scene: Mut<Scene>| {
        world.resource_scope(|world, instances: Mut<Instances>| {
            for (entity, watched) in watched.iter_mut(world) {
                let id = instances.id(entity);
                let is_seen = view
                    .as_ref()
                    .zip(id)
                    .is_some_and(|(v, id)| scene.is_in(v, id));
                watched
                    .map_unchanged(|w| &mut w.is_seen)
                    .set_if_neq(is_seen);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use ae_ecs::system::RunSystemOnce;

    use super::*;
    use crate::{Mesh, lights::Lamps};

    #[test]
    fn what_is_hidden_is_not_drawn_until_it_comes_back() {
        let mut world = World::new();
        world.init_resource::<Scene>();
        world.init_resource::<Instances>();
        world.init_resource::<Lamps>();
        world.add_observer(hide);
        world.add_observer(unhide);
        let mut scene = world.resource_mut::<Scene>();
        let mesh = Mesh::cuboid(ae_world::glam::Vec3::ONE, Default::default());
        let mesh = scene.add_mesh(&mesh).unwrap();
        let entity = world.spawn(MeshInstance(mesh)).id();
        let count = |world: &mut World| {
            world.run_system_once(sync).unwrap();
            world.resource::<Scene>().instance_count()
        };
        assert_eq!(count(&mut world), 1);
        world.entity_mut(entity).insert(Hidden);
        assert_eq!(count(&mut world), 0);
        // It may move in the meantime.
        world.get_mut::<Transform>(entity).unwrap().translation.x = 5.0;
        assert_eq!(count(&mut world), 0);
        world.entity_mut(entity).remove::<Hidden>();
        assert_eq!(count(&mut world), 1);
        world.entity_mut(entity).insert(Hidden).remove::<Hidden>();
        assert_eq!(count(&mut world), 1);
    }

    #[test]
    fn those_who_are_watched_learn_when_they_come_into_the_picture() {
        let mut world = World::new();
        world.init_resource::<Scene>();
        world.init_resource::<Instances>();
        world.init_resource::<ae_look::Sun>();
        world.init_resource::<ae_app::FrameTime>();
        world.insert_resource(Screen::of([200, 100]));
        world.register_component::<ae_look::Smooth>();
        world.spawn((ae_look::Camera::default(), Transform::IDENTITY));
        let mut scene = world.resource_mut::<Scene>();
        let mesh = Mesh::cuboid(ae_world::glam::Vec3::ONE, Default::default());
        let mesh = scene.add_mesh(&mesh).unwrap();
        let ahead = Transform::at(ae_world::glam::Vec3::NEG_Z * 10.0);
        let entity = world.spawn((MeshInstance(mesh), ahead, Watched::default()));
        let entity = entity.id();
        let look = |world: &mut World| {
            world.run_system_once(sync).unwrap();
            world.run_system_once(watch).unwrap();
            world.get::<Watched>(entity).unwrap().is_seen
        };
        assert!(look(&mut world));
        world.get_mut::<Transform>(entity).unwrap().translation.z = 10.0;
        assert!(!look(&mut world), "it is behind the camera");
        world.get_mut::<Transform>(entity).unwrap().translation.z = -10.0;
        assert!(look(&mut world));
        world.resource_mut::<Screen>().size = [0; 2];
        assert!(!look(&mut world), "there is no picture");
    }
}
