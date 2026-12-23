//! Smooth movement between ticks.

use ae_app::FrameTime;
use ae_ecs::prelude::*;
use ae_world::{Sector, Transform};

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
    steps: Option<[(Sector, Transform); 2]>,
    /// The scene already has the last of them.
    is_settled: bool,
}

impl Smooth {
    /// Whether it is shown where it is, and stays there until the next tick at least.
    pub(crate) fn is_settled(&self) -> bool {
        self.is_settled
    }

    /// Where the entity is seen. `now` is its place, and `fraction` is how much of the time
    /// to the next tick has passed.
    pub fn seen(&self, now: (Sector, Transform), fraction: f32) -> (Sector, Transform) {
        let Some([(from, before), last]) = self.steps else {
            return now;
        };
        if last != now {
            // Something other than a tick moved it since.
            return now;
        }
        let (sector, last) = last;
        let start = before.translation + from.way_from(sector);
        let transform = Transform {
            translation: start.lerp(last.translation, fraction),
            rotation: before.rotation.lerp(last.rotation, fraction),
            scale: before.scale.lerp(last.scale, fraction),
        };
        (sector, transform)
    }
}

/// Runs after each tick.
pub(super) fn remember(mut entities: Query<(&Sector, &Transform, &mut Smooth)>) {
    for (&sector, &transform, mut smooth) in &mut entities {
        let now = (sector, transform);
        let before = smooth.steps.map_or(now, |[_, last]| last);
        if smooth.steps != Some([before, now]) {
            smooth.steps = Some([before, now]);
            smooth.is_settled = false;
        }
    }
}

/// Runs each frame, after the scene has the transforms themselves.
pub(super) fn show(
    time: Res<FrameTime>,
    mut scene: ResMut<Scene>,
    instances: Res<Instances>,
    mut entities: Query<(Entity, &Sector, &Transform, &mut Smooth)>,
) {
    for (entity, &sector, &transform, mut smooth) in &mut entities {
        if smooth.is_settled {
            continue;
        }
        if let Some(id) = instances.id(entity) {
            let (sector, transform) = smooth.seen((sector, transform), time.fraction);
            scene.move_instance(id, sector, transform.matrix());
        }
        smooth.is_settled = smooth.steps.is_none_or(|[before, last]| before == last);
    }
}
