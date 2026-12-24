//! Smooth movement between ticks.

use ae_app::FrameTime;
use ae_ecs::prelude::*;
use ae_world::{Sector, Transform};

use super::Scene;
use super::sync::Instances;

/// Draws an entity between its places in the last two ticks, so that what moves 20 times a
/// second looks smooth at any frame rate. It is shown up to one tick late.
///
/// For entities that rules move in ticks. What is moved or turned in frames is shown as it is, each
/// for itself: a camera that walks in ticks and looks around in frames does both smoothly.
///
/// Insert a new one to make the entity jump, for example when it is teleported.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Smooth {
    /// The transforms after the last two ticks.
    steps: Option<[(Sector, Transform); 2]>,
    /// Where it was last put between two ticks.
    by_frames: Option<(Sector, Transform)>,
    /// The scene already has the last of them.
    is_settled: bool,
}

impl Smooth {
    /// Where the entity is seen. `now` is its place, and `fraction` is how much of the time
    /// to the next tick has passed.
    pub fn seen(&self, now: (Sector, Transform), fraction: f32) -> (Sector, Transform) {
        let Some([(from, before), last]) = self.steps else {
            return now;
        };
        let (sector, last) = last;
        // What something other than a tick has changed since is shown as it is.
        let mut transform = now.1;
        let has_place = (sector, last.translation) == (now.0, now.1.translation);
        if has_place {
            let start = before.translation + from.way_from(sector);
            transform.translation = start.lerp(last.translation, fraction);
        }
        if last.rotation == transform.rotation {
            transform.rotation = before.rotation.lerp(last.rotation, fraction);
        }
        if last.scale == transform.scale {
            transform.scale = before.scale.lerp(last.scale, fraction);
        }
        (now.0, transform)
    }

    /// After a tick.
    fn tick(&mut self, now: (Sector, Transform)) {
        let mut before = self.steps.map_or(now, |[_, last]| last);
        if let Some((sector, frame)) = self.by_frames.take() {
            // The tick has not touched it, so it was seen there already and does not go back.
            let has_place = (sector, frame.translation) == (now.0, now.1.translation);
            if has_place {
                before.0 = now.0;
                before.1.translation = now.1.translation;
            }
            if frame.rotation == now.1.rotation {
                before.1.rotation = now.1.rotation;
            }
            if frame.scale == now.1.scale {
                before.1.scale = now.1.scale;
            }
        }
        if self.steps != Some([before, now]) {
            self.steps = Some([before, now]);
            self.is_settled = false;
        }
    }

    /// In a frame, after everything has moved.
    fn frame(&mut self, now: (Sector, Transform)) {
        if self.steps.is_some_and(|[_, last]| last != now) {
            self.by_frames = Some(now);
        }
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use ae_world::glam::{Quat, Vec3};

    fn at(x: f32, turn: f32) -> (Sector, Transform) {
        let transform = Transform {
            translation: Vec3::X * x,
            rotation: Quat::from_rotation_y(turn),
            ..Transform::IDENTITY
        };
        (Sector::ORIGIN, transform)
    }

    #[test]
    fn walking_stays_smooth_while_looking_around() {
        let mut smooth = Smooth::default();
        smooth.tick(at(0.0, 0.0));
        smooth.tick(at(1.0, 0.0));
        // A script turns it between two ticks.
        let now = at(1.0, 0.5);
        smooth.frame(now);
        let (_, seen) = smooth.seen(now, 0.25);
        assert!((seen.translation.x - 0.25).abs() < 1e-6, "{seen:?}");
        assert_eq!(seen.rotation, now.1.rotation);
        // The next tick moves it on, and it does not look back for that.
        let now = at(2.0, 0.5);
        smooth.tick(now);
        let (_, seen) = smooth.seen(now, 0.25);
        assert!((seen.translation.x - 1.25).abs() < 1e-6, "{seen:?}");
        assert!(seen.rotation.angle_between(now.1.rotation) < 1e-3);
        // What a tick turns is smooth as before.
        let now = at(2.0, 1.0);
        smooth.tick(now);
        let (_, seen) = smooth.seen(now, 0.0);
        assert!(seen.rotation.angle_between(at(0.0, 0.5).1.rotation) < 1e-3);
    }
}
