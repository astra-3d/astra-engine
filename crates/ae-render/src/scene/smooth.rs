//! Smooth movement between ticks.

use ae_app::FrameTime;
use ae_ecs::prelude::*;
use ae_world::Transform;

use super::Scene;
use super::sync::Instances;

/// Draws an entity between its places in the last two ticks, so that what moves 20 times a
/// second looks smooth at any frame rate. It is shown up to one tick late.
///
/// For entities that rules move in ticks. What moves every frame does not need it.
///
/// Insert a new one to make the entity jump, for example when it is teleported.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Smooth {
    /// The transforms after the last two ticks.
    steps: Option<[Transform; 2]>,
    /// The scene already has the last of them.
    is_settled: bool,
}

impl Smooth {
    /// Where the entity is seen. `now` is its transform, and `fraction` is how much of the
    /// time to the next tick has passed.
    pub fn seen(&self, now: &Transform, fraction: f32) -> Transform {
        match self.steps {
            // Something other than a tick moved it since.
            Some([_, last]) if last != *now => *now,
            Some([before, last]) => Transform {
                translation: before.translation.lerp(last.translation, fraction),
                rotation: before.rotation.lerp(last.rotation, fraction),
                scale: before.scale.lerp(last.scale, fraction),
            },
            None => *now,
        }
    }
}

/// Runs after each tick.
pub(super) fn remember(mut entities: Query<(&Transform, &mut Smooth)>) {
    for (transform, mut smooth) in &mut entities {
        let before = smooth.steps.map_or(*transform, |[_, last]| last);
        if smooth.steps != Some([before, *transform]) {
            smooth.steps = Some([before, *transform]);
            smooth.is_settled = false;
        }
    }
}

/// Runs each frame, after the scene has the transforms themselves.
pub(super) fn show(
    time: Res<FrameTime>,
    mut scene: ResMut<Scene>,
    instances: Res<Instances>,
    mut entities: Query<(Entity, &Transform, &mut Smooth)>,
) {
    for (entity, transform, mut smooth) in &mut entities {
        if smooth.is_settled {
            continue;
        }
        if let Some(id) = instances.id(entity) {
            scene.move_instance(id, smooth.seen(transform, time.fraction).matrix());
        }
        smooth.is_settled = smooth.steps.is_none_or(|[before, last]| before == last);
    }
}
