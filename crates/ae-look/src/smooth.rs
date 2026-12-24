//! Smooth movement between ticks, and what is not seen for now.

use ae_ecs::prelude::*;
use ae_world::{Sector, Transform};

/// The part of `FixedLast` in which the renderer remembers where
/// everything is after a tick. What moves things near the end of a tick runs before it.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Remember;

/// On an entity that is not drawn for now. Its mesh and its lamps come back when it is removed.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Hidden;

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

    /// Remembers where the entity is after a tick. The renderer does this by itself.
    pub fn tick(&mut self, now: (Sector, Transform)) {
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

    /// Remembers where it is in a frame, after everything has moved, like
    /// [`tick`](Self::tick).
    pub fn frame(&mut self, now: (Sector, Transform)) {
        if self.steps.is_some_and(|[_, last]| last != now) {
            self.by_frames = Some(now);
        }
    }

    /// Whether it has to be shown in another place than in the last frame. Once it rests, this is
    /// false until the next tick that moves it.
    pub fn has_news(&mut self) -> bool {
        if self.is_settled {
            return false;
        }
        self.is_settled = self.steps.is_none_or(|[before, last]| before == last);
        true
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
