//! Keeps the [`Scene`] in step with the entities of the world.

use ae_ecs::entity::EntityHashMap;
use ae_ecs::prelude::*;
use ae_world::{Sector, Transform};

use super::{InstanceId, MeshId, Scene};

/// Draws a mesh at the entity's [`Transform`].
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[require(Transform)]
pub struct MeshInstance(pub MeshId);

/// Which entity is which instance, and what has disappeared since the last frame.
#[derive(Resource, Default)]
pub struct Instances {
    of: EntityHashMap<(MeshId, InstanceId)>,
    /// By the slot of the instance. Free slots keep the last one.
    entities: Vec<Entity>,
    gone: Vec<Entity>,
}

impl Instances {
    pub(super) fn id(&self, entity: Entity) -> Option<InstanceId> {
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
);
type Moved = Or<(Changed<MeshInstance>, Changed<Sector>, Changed<Transform>)>;

pub(super) fn sync(
    mut scene: ResMut<Scene>,
    mut instances: ResMut<Instances>,
    changed: Query<Drawn, Moved>,
) {
    let Instances { of, entities, gone } = &mut *instances;
    for entity in gone.drain(..) {
        if let Some((_, id)) = of.remove(&entity) {
            scene.remove_instance(id);
        }
    }
    for (entity, &MeshInstance(mesh), &sector, transform) in &changed {
        match of.get(&entity) {
            Some(&(before, id)) if before == mesh => {
                scene.move_instance(id, sector, transform.matrix());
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
            }
        }
    }
}
