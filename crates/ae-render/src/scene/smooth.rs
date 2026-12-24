//! Smooth movement between ticks.

use ae_app::FrameTime;
use ae_ecs::prelude::*;
use ae_look::Smooth;
use ae_world::{Sector, Transform};

use super::Scene;
use super::sync::Instances;

/// Runs after each tick.
pub(super) fn remember(mut entities: Query<(&Sector, &Transform, &mut Smooth)>) {
    for (&sector, &transform, mut smooth) in &mut entities {
        smooth.tick((sector, transform));
    }
}

/// Runs each frame, after the scene has the transforms themselves.
pub(super) fn show(
    time: Res<FrameTime>,
    mut scene: ResMut<Scene>,
    instances: Res<Instances>,
    mut entities: Query<(Entity, &Sector, Ref<Transform>, &mut Smooth)>,
) {
    for (entity, &sector, transform, mut smooth) in &mut entities {
        let has_moved = transform.is_changed();
        let transform = *transform;
        if has_moved {
            smooth.frame((sector, transform));
        }
        if !smooth.has_news() {
            continue;
        }
        if let Some(id) = instances.id(entity) {
            let (sector, transform) = smooth.seen((sector, transform), time.fraction);
            scene.move_instance(id, sector, transform.matrix());
        }
    }
}
