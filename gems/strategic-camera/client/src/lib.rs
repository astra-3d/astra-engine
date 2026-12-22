//! A camera that looks down on the world, as in strategy games.
//!
//! | Input | Does |
//! |---|---|
//! | Wheel | Zooms towards what is under the pointer |
//! | W, A, S, D or arrows | Moves, faster from higher up |
//! | Middle button | Drags the ground |
//! | Right button | Turns, by moving sideways |
//! | Q, E | Turns |
//!
//! ```no_run
//! use ae_gem_strategic_camera_client::{StrategicCamera, StrategicCameraGem};
//! use astra_engine_client::prelude::*;
//!
//! let mut app = App::new();
//! app.add_gem(ClientGem::default())
//!     .add_gem(StrategicCameraGem)
//!     .add_systems(Startup, |mut commands: Commands| {
//!         commands.spawn(StrategicCamera::default());
//!     });
//! ```
//!
//! # Network
//!
//! Nothing here replicates or persists. A camera belongs to one player's screen.

use std::ops::RangeInclusive;

use astra_engine_client::prelude::*;

/// Moves entities with a [`StrategicCamera`] by keyboard and mouse.
#[derive(Clone, Copy, Debug, Default)]
pub struct StrategicCameraGem;

/// The part of [`Update`] in which the camera moves. What asks where the camera is, runs
/// after it.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct MoveCamera;

impl Gem for StrategicCameraGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        app.add_systems(Update, (control, follow).chain().in_set(MoveCamera));
    }
}

/// Where the camera looks, and from where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// The place on the ground in the middle of the picture.
    pub focus: Position,
    /// Metres from the camera to the focus.
    pub distance: f32,
    /// The direction it looks, turned around the vertical axis, in radians. At 0 it looks
    /// along negative z.
    pub yaw: f32,
}

/// A camera above the ground. It moves smoothly to the pose that its methods change.
#[derive(Component, Clone, Debug)]
#[require(Camera, Transform)]
pub struct StrategicCamera {
    /// The nearest and farthest distance to the ground, in metres.
    pub distances: RangeInclusive<f32>,
    /// How steeply it looks down at those two distances, in radians.
    pub pitches: [f32; 2],
    /// Where it goes.
    goal: Pose,
    /// Where it is.
    shown: Pose,
    pointer: Option<[f32; 2]>,
    /// It does not go below this height, in metres.
    floor: f32,
}

impl Default for StrategicCamera {
    fn default() -> Self {
        Self::at(Position::default(), 200.0)
    }
}

impl StrategicCamera {
    /// Looks at a place from a distance.
    pub fn at(focus: Position, distance: f32) -> Self {
        let pose = Pose {
            focus,
            distance,
            yaw: 0.0,
        };
        Self {
            distances: 15.0..=8_000.0,
            pitches: [35_f32.to_radians(), 70_f32.to_radians()],
            goal: pose,
            shown: pose,
            pointer: None,
            floor: f32::MIN,
        }
    }

    /// Where it is now.
    pub fn pose(&self) -> Pose {
        self.shown
    }

    /// Goes to a place smoothly. For a jump, insert a new component.
    pub fn go_to(&mut self, focus: Position) {
        self.goal.focus = focus;
    }

    /// Follows land that is not level. `height` gives the height of the ground at a place, or
    /// none where it is not known. Call it every frame, before [`MoveCamera`].
    pub fn follow_ground(&mut self, height: impl Fn(Position) -> Option<f32>) {
        if let Some(height) = height(self.goal.focus) {
            self.goal.focus.local.y = height;
        }
        let near = *self.distances.start();
        self.floor = height(self.place().0).map_or(f32::MIN, |height| height + near / 4.0);
    }

    /// Moves over the ground: `right` and `forward` in metres, as seen by the camera.
    pub fn pan(&mut self, right: f32, forward: f32) {
        let way = Quat::from_rotation_y(self.goal.yaw) * Vec3::new(right, 0.0, -forward);
        self.goal.focus = self.goal.focus + way;
    }

    /// Turns around the focus, in radians.
    pub fn turn(&mut self, angle: f32) {
        self.goal.yaw += angle;
    }

    /// Multiplies the distance. What is seen in the direction `ray` stays where it is in
    /// the picture. `ray` is relative to the camera, as from [`Camera::ray`].
    pub fn zoom(&mut self, factor: f32, ray: Vec3) {
        let before = self.ground(self.goal, ray);
        let (near, far) = (*self.distances.start(), *self.distances.end());
        self.goal.distance = (self.goal.distance * factor).clamp(near, far);
        let after = self.ground(self.goal, ray);
        if let (Some(before), Some(after)) = (before, after) {
            self.goal.focus = self.goal.focus + (before - after);
        }
    }

    /// Moves the ground along with the pointer, at once.
    pub fn drag(&mut self, from: Vec3, to: Vec3) {
        let places = [from, to].map(|ray| self.ground(self.shown, ray));
        if let [Some(from), Some(to)] = places {
            self.shown.focus = self.shown.focus + (from - to);
            self.goal.focus = self.goal.focus + (from - to);
        }
    }

    /// The way from the focus to the place on level ground that is seen along a ray. None
    /// for rays that go up, or meet the ground very far away.
    fn ground(&self, pose: Pose, ray: Vec3) -> Option<Vec3> {
        let rotation = self.rotation(pose);
        let camera = rotation * Vec3::Z * pose.distance;
        let ray = (rotation * ray).normalize();
        (ray.y < -0.05).then(|| {
            let hit = camera + ray * (camera.y / -ray.y);
            Vec3::new(hit.x, 0.0, hit.z)
        })
    }

    fn rotation(&self, pose: Pose) -> Quat {
        let (near, far) = (self.distances.start().ln(), self.distances.end().ln());
        let height = ((pose.distance.ln() - near) / (far - near)).clamp(0.0, 1.0);
        let [low, high] = self.pitches;
        let pitch = low + (high - low) * height;
        Quat::from_rotation_y(pose.yaw) * Quat::from_rotation_x(-pitch)
    }

    /// Moves what is shown towards the goal.
    fn advance(&mut self, seconds: f32) {
        // The same path at any frame rate.
        let part = 1.0 - (-12.0 * seconds).exp();
        let (shown, goal) = (&mut self.shown, &self.goal);
        let way = goal.focus - shown.focus;
        // Zooming is even when each step multiplies.
        let ratio = goal.distance / shown.distance;
        let yaw = goal.yaw - shown.yaw;
        let is_close =
            way.length() < shown.distance * 1e-5 && (ratio - 1.0).abs() < 1e-5 && yaw.abs() < 1e-5;
        if is_close {
            *shown = *goal;
        } else {
            shown.focus = shown.focus + way * part;
            shown.distance *= ratio.powf(part);
            shown.yaw += yaw * part;
        }
    }

    /// Where the camera itself is.
    fn place(&self) -> (Position, Quat) {
        let rotation = self.rotation(self.shown);
        let way = rotation * Vec3::Z * self.shown.distance;
        let mut place = self.shown.focus + way;
        place.local.y = place.local.y.max(self.floor);
        (place, rotation)
    }
}

/// The part of the distance that it moves per second.
const PAN_SPEED: f32 = 1.0;
/// Radians per second.
const TURN_SPEED: f32 = 1.8;
/// Radians per pixel.
const TURN_PER_PIXEL: f32 = 0.005;
/// How much one line of the wheel brings it closer.
const ZOOM_PER_LINE: f32 = 0.88;

fn control(
    input: Option<Res<Input>>,
    window: Option<Res<MainWindow>>,
    time: Res<FrameTime>,
    mut cameras: Query<(&mut StrategicCamera, &Camera)>,
) {
    let (Some(input), Some(window)) = (input, window) else {
        return;
    };
    let size = window.size();
    // After a stall, a held key should not throw the camera far away.
    let seconds = time.delta.as_secs_f32().min(0.1);
    let held = |keys: [KeyCode; 2]| f32::from(keys.iter().any(|&key| input.key(key)));
    let right =
        held([KeyCode::KeyD, KeyCode::ArrowRight]) - held([KeyCode::KeyA, KeyCode::ArrowLeft]);
    let forward =
        held([KeyCode::KeyW, KeyCode::ArrowUp]) - held([KeyCode::KeyS, KeyCode::ArrowDown]);
    let turn = held([KeyCode::KeyQ; 2]) - held([KeyCode::KeyE; 2]);
    let middle = [size[0] as f32 / 2.0, size[1] as f32 / 2.0];

    for (mut camera, lens) in &mut cameras {
        let camera = &mut *camera;
        if right != 0.0 || forward != 0.0 {
            let step = camera.goal.distance * PAN_SPEED * seconds / right.hypot(forward);
            camera.pan(right * step, forward * step);
        }
        if turn != 0.0 {
            camera.turn(turn * TURN_SPEED * seconds);
        }
        if input.button(MouseButton::Right) {
            camera.turn(-input.motion()[0] * TURN_PER_PIXEL);
        }
        let lines = input.scroll()[1];
        if lines != 0.0 {
            let pointer = input.pointer().unwrap_or(middle);
            camera.zoom(ZOOM_PER_LINE.powf(lines), lens.ray(size, pointer));
        }
        let pointer = input.pointer();
        if input.button(MouseButton::Middle)
            && let (Some(from), Some(to)) = (camera.pointer, pointer)
            && from != to
        {
            camera.drag(lens.ray(size, from), lens.ray(size, to));
        }
        camera.pointer = pointer;
    }
}

fn follow(
    time: Res<FrameTime>,
    mut cameras: Query<(&mut StrategicCamera, &mut Sector, &mut Transform)>,
) {
    for (mut camera, mut sector, mut transform) in &mut cameras {
        camera.advance(time.delta.as_secs_f32());
        let (place, rotation) = camera.place();
        sector.set_if_neq(place.sector);
        transform.set_if_neq(Transform {
            translation: place.local,
            rotation,
            ..*transform
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [u32; 2] = [1600, 900];

    /// Runs long enough to arrive.
    fn arrive(camera: &mut StrategicCamera) {
        for _ in 0..300 {
            camera.advance(1.0 / 60.0);
        }
        assert_eq!(camera.shown, camera.goal);
    }

    #[test]
    fn zooming_keeps_what_is_under_the_pointer() {
        let lens = Camera::default();
        for pointer in [[800.0, 450.0], [200.0, 700.0], [1500.0, 300.0]] {
            let ray = lens.ray(SIZE, pointer);
            let mut camera = StrategicCamera::at(
                Position::new(Sector::new(976_563, 4), Vec3::X * 500.0),
                300.0,
            );
            camera.turn(0.7);
            arrive(&mut camera);
            let seen = |camera: &StrategicCamera| {
                camera.shown.focus + camera.ground(camera.shown, ray).unwrap()
            };
            let before = seen(&camera);
            for factor in [0.2, 3.0, 1.5] {
                camera.zoom(factor, ray);
                arrive(&mut camera);
                let moved = (seen(&camera) - before).length();
                assert!(moved < 0.01, "{pointer:?} {factor}: {moved} m");
            }
        }
    }

    #[test]
    fn dragging_keeps_the_ground_under_the_pointer() {
        let lens = Camera::default();
        let [from, to] = [[300.0, 600.0], [900.0, 500.0]].map(|p| lens.ray(SIZE, p));
        let mut camera = StrategicCamera::at(Position::default(), 900.0);
        let seen = |camera: &StrategicCamera, ray| {
            camera.shown.focus + camera.ground(camera.shown, ray).unwrap()
        };
        let before = seen(&camera, from);
        camera.drag(from, to);
        assert!((seen(&camera, to) - before).length() < 0.01);
        assert_eq!(camera.shown, camera.goal);
    }

    #[test]
    fn zoom_stays_within_its_limits_and_looks_at_the_focus() {
        let mut camera = StrategicCamera::default();
        for (factor, distance) in [(1e-6, 15.0), (1e9, 8_000.0)] {
            camera.zoom(factor, Vec3::NEG_Z);
            arrive(&mut camera);
            assert_eq!(camera.pose().distance, distance);
            let (place, rotation) = camera.place();
            let to_focus = (camera.pose().focus - place).normalize();
            assert!((rotation * Vec3::NEG_Z).dot(to_focus) > 0.999_99);
            assert!(place.local.y > 0.0);
        }
    }

    #[test]
    fn it_follows_the_ground_and_stays_above_it() {
        let mut camera = StrategicCamera::at(Position::default(), 15.0);
        // A step of 40 metres right behind the focus.
        let ground = |place: Position| Some(if place.local.z > 5.0 { 140.0 } else { 100.0 });
        for _ in 0..300 {
            camera.follow_ground(ground);
            camera.advance(1.0 / 60.0);
        }
        assert_eq!(camera.pose().focus.local.y, 100.0);
        assert!(camera.place().0.local.z > 5.0);
        assert!(camera.place().0.local.y > 140.0);
        // Where nothing is known it stays as high as it was.
        camera.follow_ground(|_| None);
        assert_eq!(camera.goal.focus.local.y, 100.0);
    }

    #[test]
    fn the_frame_rate_does_not_change_the_path() {
        let place = |frames: u32| {
            let mut camera = StrategicCamera::default();
            camera.pan(300.0, 100.0);
            camera.turn(1.0);
            for _ in 0..frames {
                camera.advance(0.1 / frames as f32);
            }
            camera.place().0
        };
        assert!((place(3) - place(24)).length() < 0.5);
    }

    #[test]
    fn it_works_without_a_window_and_crosses_sectors() {
        let mut app = App::new();
        app.add_gem(WorldGem).add_gem(StrategicCameraGem);
        app.run_ticks(1).unwrap();
        let mut camera = StrategicCamera::default();
        camera.go_to(Position::new(Sector::new(3, -2), Vec3::ZERO));
        let camera = app.world_mut().spawn(camera).id();
        for _ in 0..200 {
            app.frame(std::time::Duration::from_millis(16));
        }
        let sector = *app.world().get::<Sector>(camera).unwrap();
        assert_eq!(sector, Sector::new(3, -2));
    }
}
