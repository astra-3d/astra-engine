//! What a script can reach.

use std::cell::Cell;

use ae_app::{AppExit, ExitRequest, FrameTime, GameSpeed, TickTime};
use ae_core::log;
use ae_ecs::component::Mutable;
use ae_ecs::name::Name;
use ae_ecs::prelude::*;
use ae_input::{Input, KeyCode, MouseButton};
use ae_look::{Camera, Elsewhere, Hidden};
use ae_scene::{Child, Inside, ObjectId, PartKinds, Shown, Value};
use ae_world::glam::{EulerRot, Quat, Vec3};
use ae_world::{Position, Sector, Transform};

use crate::run::{self, Live, Next, NextScene, Wish, Wishes};
use crate::{Field, Pattern, Script, Target};

/// From the camera through the pointer, as [`Me::pointer_ray`] gives it. For gems.
pub fn pointer_ray(world: &mut World) -> Option<(Position, Vec3)> {
    let input = world.get_resource::<Input>()?;
    let (pointer, size) = (input.pointer()?, input.view_size());
    if size.contains(&0) || input.is_covered() {
        return None;
    }
    let mut cameras = world.query::<(&Camera, &Sector, &Transform, Option<&Elsewhere>)>();
    let (camera, sector, transform, other) = cameras.iter(world).next()?;
    let (camera, sector, transform) = other.map_or((camera, sector, transform), |other| {
        (&other.camera, &other.sector, &other.transform)
    });
    let way = transform.rotation * camera.ray(size, pointer);
    Some((Position::new(*sector, transform.translation), way))
}

/// The object that a script is on, and through it the whole world.
///
/// Places are in metres from the middle of the world. Very far away, use
/// [`place`](Self::place), which stays exact.
pub struct Me<'w> {
    world: &'w mut World,
    entity: Entity,
    is_tick: bool,
    is_unused: Cell<bool>,
}

impl<'w> Me<'w> {
    pub(crate) fn new(world: &'w mut World, entity: Entity, is_tick: bool) -> Self {
        Self {
            world,
            entity,
            is_tick,
            is_unused: Cell::new(false),
        }
    }

    /// An object as a script in a tick has it, for gems and tests that come from outside.
    pub fn of(world: &'w mut World, entity: Entity) -> Self {
        Self::new(world, entity, true)
    }

    pub(crate) fn look(&self) -> &World {
        self.world
    }

    pub(crate) fn is_unused(&self) -> bool {
        self.is_unused.get()
    }

    /// Only the empty functions of [`Script`] say this, so that nobody calls them again.
    pub(crate) fn mark_unused(&self) {
        self.is_unused.set(true);
    }

    /// The object.
    pub fn entity(&self) -> Entity {
        self.entity
    }

    /// Another object, to do the same things with it.
    pub fn other(&mut self, entity: Entity) -> Me<'_> {
        Me::new(self.world, entity, self.is_tick)
    }

    /// Whether the object is still there.
    pub fn is_there(&self) -> bool {
        self.world.get_entity(self.entity).is_ok()
    }

    /// Its name in the scene.
    pub fn name(&self) -> &str {
        self.world.get::<Name>(self.entity).map_or("", Name::as_str)
    }

    /// Writes a line into the log, with the name of the object. The editor shows it.
    pub fn print(&self, text: impl std::fmt::Display) {
        log::info!(object = self.name(), "{text}");
    }

    // ---- Time ------------------------------------------------------------------------

    /// Seconds since the last frame, or the length of a tick in
    /// [`fixed_update`](Script::fixed_update). Multiply speeds with it.
    pub fn delta(&self) -> f32 {
        let delta = if self.is_tick {
            self.world.resource::<TickTime>().delta
        } else {
            self.world.resource::<FrameTime>().delta
        };
        delta.as_secs_f32()
    }

    /// Seconds that the game has run.
    pub fn time(&self) -> f64 {
        let ticks = self.world.resource::<TickTime>();
        let part = if self.is_tick {
            0.0
        } else {
            f64::from(self.world.resource::<FrameTime>().fraction)
        };
        (ticks.tick as f64 + part) * ticks.delta.as_secs_f64()
    }

    /// Seconds since the last frame as a clock shows them, also while the game is paused. For
    /// menus.
    pub fn real_delta(&self) -> f32 {
        self.world.resource::<FrameTime>().real.as_secs_f32()
    }

    /// How fast the time of the game goes. 1 is as usual.
    pub fn game_speed(&self) -> f32 {
        self.world.resource::<GameSpeed>().0
    }

    /// Lets the whole game go slower or faster, up to 10. With 0 it is paused: there are no
    /// ticks, and only [`update`](Script::update) and [`late_update`](Script::late_update) go
    /// on.
    pub fn set_game_speed(&mut self, speed: f32) {
        if speed.is_finite() {
            self.world.resource_mut::<GameSpeed>().0 = speed.clamp(0.0, 10.0);
        }
    }

    // ---- Place -----------------------------------------------------------------------

    fn at(&self) -> (Sector, Transform) {
        let entity = self.world.get_entity(self.entity).ok();
        let sector = entity.and_then(|e| e.get::<Sector>()).copied();
        let transform = entity.and_then(|e| e.get::<Transform>()).copied();
        (sector.unwrap_or_default(), transform.unwrap_or_default())
    }

    fn change(&mut self, change: impl FnOnce(&mut Transform)) {
        if let Ok(mut entity) = self.world.get_entity_mut(self.entity) {
            let mut transform = entity.get::<Transform>().copied().unwrap_or_default();
            change(&mut transform);
            entity.insert(transform);
        }
    }

    /// Where it is, exact at any distance.
    pub fn place(&self) -> Position {
        let (sector, transform) = self.at();
        Position::new(sector, transform.translation)
    }

    /// Puts it somewhere. A place that is not finite is ignored.
    pub fn set_place(&mut self, place: Position) {
        if !place.local.is_finite() {
            return;
        }
        let place = Position::new(place.sector, place.local);
        self.change(|t| t.translation = place.local);
        if let Ok(mut entity) = self.world.get_entity_mut(self.entity)
            && entity.get::<Sector>() != Some(&place.sector)
        {
            entity.insert(place.sector);
        }
    }

    /// Where it is, in metres from the middle of the world.
    pub fn position(&self) -> Vec3 {
        self.place() - Position::default()
    }

    /// Puts it somewhere, in metres from the middle of the world.
    pub fn set_position(&mut self, position: Vec3) {
        self.set_place(Position::new(Sector::ORIGIN, position));
    }

    /// Moves it along the axes of the world.
    pub fn walk(&mut self, way: Vec3) {
        self.set_place(self.place() + way);
    }

    /// Moves it along its own axes: x is to its right, y is up, and -z is ahead.
    pub fn walk_ahead(&mut self, way: Vec3) {
        self.walk(self.rotation() * way);
    }

    /// How it is turned.
    pub fn rotation(&self) -> Quat {
        self.at().1.rotation
    }

    /// Turns it to a direction of its own.
    pub fn set_rotation(&mut self, rotation: Quat) {
        if let Some(rotation) = Some(rotation).filter(|r| r.is_finite() && r.length() > 1e-6) {
            self.change(|t| t.rotation = rotation.normalize());
        }
    }

    /// Turns it further, by degrees around the x, y and z axes of the world.
    pub fn turn(&mut self, degrees: Vec3) {
        let [x, y, z] = degrees.to_array().map(f32::to_radians);
        let turn = Quat::from_euler(EulerRot::YXZ, y, x, z);
        self.set_rotation(turn * self.rotation());
    }

    /// Turns it further, by degrees around its own x, y and z axes.
    pub fn turn_own(&mut self, degrees: Vec3) {
        let [x, y, z] = degrees.to_array().map(f32::to_radians);
        let turn = Quat::from_euler(EulerRot::YXZ, y, x, z);
        self.set_rotation(self.rotation() * turn);
    }

    /// Turns its front to a place, with its head up.
    pub fn look_at(&mut self, target: Vec3) {
        let way = Position::new(Sector::ORIGIN, target) - self.place();
        if way.length() > 1e-6 {
            self.change(|t| *t = t.looking_at(t.translation + way));
        }
    }

    /// Moves it towards a place by at most `step` metres. Says whether it is there.
    pub fn move_towards(&mut self, place: Vec3, step: f32) -> bool {
        let way = Position::new(Sector::ORIGIN, place) - self.place();
        let far = way.length();
        if far <= step.max(0.0) {
            self.set_position(place);
            return true;
        }
        self.walk(way * (step.max(0.0) / far));
        false
    }

    /// Turns its front towards a place by at most so many degrees, with its head up.
    pub fn turn_towards(&mut self, place: Vec3, degrees: f32) {
        let way = Position::new(Sector::ORIGIN, place) - self.place();
        if way.length() > 1e-6 {
            let there = Transform::IDENTITY.looking_at(way).rotation;
            let most = degrees.max(0.0).to_radians();
            self.set_rotation(self.rotation().rotate_towards(there, most));
        }
    }

    /// How far another object is away.
    pub fn distance_to(&self, other: Entity) -> f32 {
        let there = self.world.get_entity(other).ok();
        let there = there.and_then(|e| e.get_components::<(&Sector, &Transform)>().ok());
        there.map_or(f32::INFINITY, |(sector, transform)| {
            (Position::new(*sector, transform.translation) - self.place()).length()
        })
    }

    /// The direction of its front.
    pub fn forward(&self) -> Vec3 {
        self.rotation() * Vec3::NEG_Z
    }

    /// The direction to its right.
    pub fn right(&self) -> Vec3 {
        self.rotation() * Vec3::X
    }

    /// How large it is along its own axes.
    pub fn scale(&self) -> Vec3 {
        self.at().1.scale
    }

    /// Makes it larger or smaller.
    pub fn set_scale(&mut self, scale: Vec3) {
        if scale.is_finite() {
            self.change(|t| t.scale = scale);
        }
    }

    // ---- The player ------------------------------------------------------------------

    /// Keys, the mouse and gamepads. Keys that were just pressed belong into
    /// [`update`](Script::update), as there can be frames without a tick.
    pub fn input(&self) -> &Input {
        self.world.resource::<Input>()
    }

    /// Whether a key is held.
    pub fn key(&self, key: KeyCode) -> bool {
        self.input().key(key)
    }

    /// Whether a key was pressed in this frame.
    pub fn key_pressed(&self, key: KeyCode) -> bool {
        self.input().key_just_pressed(key)
    }

    /// Whether a key was let go in this frame.
    pub fn key_released(&self, key: KeyCode) -> bool {
        self.input().key_just_released(key)
    }

    /// -1 while the first key is held, 1 while the second is, and 0 for none or both.
    pub fn axis(&self, less: KeyCode, more: KeyCode) -> f32 {
        f32::from(i8::from(self.key(more)) - i8::from(self.key(less)))
    }

    /// Hides the pointer of the mouse and holds it in the middle, for games in the first person,
    /// or gives it back, for menus. The player can always get it back by going to another
    /// window, and in the editor with Escape.
    pub fn lock_pointer(&mut self, locked: bool) {
        self.world.resource_mut::<Input>().lock_pointer(locked);
    }

    /// Whether the pointer is locked now. [`pointer_ray`](Self::pointer_ray) then goes through
    /// the middle of the picture.
    pub fn is_pointer_locked(&self) -> bool {
        self.input().is_pointer_locked()
    }

    /// How far the player looks around in this frame, in degrees: x to the right and y up. With
    /// the mouse while the pointer is [locked](Self::lock_pointer), or the right stick of a
    /// gamepad. For [`update`](Script::update).
    pub fn look_input(&self) -> Vec3 {
        /// Degrees for one step of the mouse.
        const MOUSE: f32 = 0.08;
        /// Degrees in a second.
        const STICK: f32 = 180.0;
        let input = self.input();
        let mut look = Vec3::ZERO;
        if input.is_pointer_locked() {
            let [x, y] = input.motion();
            look += Vec3::new(x, -y, 0.0) * MOUSE;
        }
        for pad in input.gamepads() {
            let [x, y] = pad.right_stick();
            look += Vec3::new(x, y, 0.0) * STICK * self.delta();
        }
        look
    }

    /// A way as the player sees it, as one on level ground: with [`steer`](Self::steer), up on
    /// the screen is away from the camera.
    pub fn from_camera(&mut self, way: Vec3) -> Vec3 {
        let Some(camera) = self.camera() else {
            return way;
        };
        let turn = self.other(camera).rotation();
        // Looking straight down, the top of the picture is ahead.
        let ahead = (turn * Vec3::NEG_Z).with_y(0.0);
        let ahead = ahead.try_normalize().filter(|_| ahead.length() > 0.01);
        let ahead = ahead.unwrap_or_else(|| (turn * Vec3::Y).with_y(0.0).normalize_or(Vec3::NEG_Z));
        let right = ahead.cross(Vec3::Y);
        right * way.x - ahead * way.z + Vec3::Y * way.y
    }

    /// The object with the camera through which the player sees.
    pub fn camera(&mut self) -> Option<Entity> {
        let mut cameras = self.world.query_filtered::<Entity, With<Camera>>();
        cameras.iter(self.world).next()
    }

    /// From the camera through the pointer: where it begins, and its direction. Nothing if the
    /// pointer is not over the picture, or if a button or a panel is under it.
    pub fn pointer_ray(&mut self) -> Option<(Position, Vec3)> {
        pointer_ray(self.world)
    }

    /// Whether a mouse button was pressed in this frame. Not if that was on a button or a panel
    /// of the interface; [`input`](Self::input) also knows about those.
    pub fn button_pressed(&self, button: MouseButton) -> bool {
        self.input().button_just_pressed(button) && !self.input().is_covered()
    }

    /// Whether a mouse button was let go in this frame.
    pub fn button_released(&self, button: MouseButton) -> bool {
        self.input().button_just_released(button)
    }

    /// Whether a mouse button is held.
    pub fn button(&self, button: MouseButton) -> bool {
        self.input().button(button)
    }

    // ---- Others ----------------------------------------------------------------------

    /// The first object with a name. It looks at all of them, so do it in
    /// [`start`](Script::start) and keep what it finds.
    pub fn find(&mut self, name: &str) -> Option<Entity> {
        let mut query = self.world.query::<(Entity, &Name)>();
        let mut all = query.iter(self.world);
        all.find(|(_, n)| n.as_str() == name).map(|(e, _)| e)
    }

    /// All objects with a name.
    pub fn find_all(&mut self, name: &str) -> Vec<Entity> {
        let mut query = self.world.query::<(Entity, &Name)>();
        let all = query.iter(self.world);
        all.filter(|(_, n)| n.as_str() == name)
            .map(|(e, _)| e)
            .collect()
    }

    /// All objects with a kind of script, as in `me.all::<Monster>()`.
    pub fn all<S: Script>(&mut self) -> Vec<Entity> {
        let mut query = self.world.query_filtered::<Entity, With<Live<S>>>();
        query.iter(self.world).collect()
    }

    /// The nearest other object with a kind of script, up to a distance. It looks at all of
    /// them, so with thousands, do it from [`every`](Self::every) and not in each tick.
    pub fn nearest<S: Script>(&mut self, reach: f32) -> Option<Entity> {
        type Places = (Entity, &'static Sector, &'static Transform);
        let (here, own) = (self.place(), self.entity);
        let mut query = self.world.query_filtered::<Places, With<Live<S>>>();
        let all = query.iter(self.world).filter(|(e, ..)| *e != own);
        let far = all.map(|(entity, sector, transform)| {
            let way = Position::new(*sector, transform.translation) - here;
            (entity, way.length())
        });
        let near = far.filter(|(_, far)| *far <= reach);
        near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(e, _)| e)
    }

    /// What it is directly inside of.
    pub fn parent(&self) -> Option<Entity> {
        self.get::<Child>().map(Child::parent)
    }

    /// What is directly inside of it.
    pub fn children(&self) -> Vec<Entity> {
        self.get::<Inside>().map_or(vec![], |i| i.iter().collect())
    }

    /// Something with a name inside of it, however deep.
    pub fn child(&self, name: &str) -> Option<Entity> {
        let all = ae_scene::with_inside(self.world, self.entity);
        let is_it = |e: &Entity| {
            self.world
                .get::<Name>(*e)
                .is_some_and(|n| n.as_str() == name)
        };
        all.into_iter().skip(1).find(is_it)
    }

    /// Puts it into another object, or takes it out with `None`. It stays where it is, and from
    /// then on moves along, like something that is picked up. False if it would be inside of
    /// itself. What is moved by physics does not follow.
    pub fn set_parent(&mut self, parent: Option<Entity>) -> bool {
        ae_scene::put_in(self.world, self.entity, parent)
    }

    // ---- Parts and looks -------------------------------------------------------------

    /// Does not draw it and what is inside of it for now. Everything else goes on: it can still
    /// be touched, and its scripts run.
    pub fn hide(&mut self) {
        for entity in ae_scene::with_inside(self.world, self.entity) {
            if let Ok(mut entity) = self.world.get_entity_mut(entity)
                && !entity.contains::<Hidden>()
            {
                entity.insert(Hidden);
            }
        }
    }

    /// Draws it again, with everything inside of it.
    pub fn show(&mut self) {
        for entity in ae_scene::with_inside(self.world, self.entity) {
            if let Ok(mut entity) = self.world.get_entity_mut(entity) {
                entity.remove::<Hidden>();
            }
        }
    }

    /// Whether it is hidden.
    pub fn is_hidden(&self) -> bool {
        self.get::<Hidden>().is_some()
    }

    /// Changes anything that the inspector shows, while the game runs. Parts and settings have
    /// the keys that are listed in the manual: `me.set("light", "strength", 5.0)`, or
    /// `me.set("shape", "color", Hue::hex(0xFF0000))`. The scene stays as it is.
    ///
    /// False if it has no such part or setting. The own fields of a script are changed directly.
    pub fn set(&mut self, part: &str, key: &str, value: impl Into<Value>) -> bool {
        ae_scene::set(self.world, self.entity, part, key, value.into())
    }

    /// What a setting is now, as in `me.setting::<f32>("light", "strength")`.
    pub fn setting<F: Field>(&self, part: &str, key: &str) -> Option<F> {
        let kind = self.world.get_resource::<PartKinds>()?.get(part)?;
        let property = kind.property(key)?;
        let part = ae_scene::part(self.world, self.entity, part)?;
        F::fits(&property.holds).then(|| F::read(&kind.read(part), key))
    }

    /// Lets the updates of a script on the object rest, or go on. It keeps all that it knows:
    /// `me.other(guard).set_running::<Guard>(false)`. It happens once the script that asks has done
    /// what it does now, and is told with [`on_disable`](Script::on_disable) and
    /// [`on_enable`](Script::on_enable).
    ///
    /// `update`, `late_update`, `fixed_update`, `crowd_update` and `on_sketch` rest. Touches,
    /// messages, timers and all else still reach it, so it can wake itself:
    /// `me.after(3.0, |_: &mut Self, me| me.set_running::<Self>(true))`.
    pub fn set_running<S: Script>(&mut self, runs: bool) {
        let wish = Wish::Run(self.entity, runs, run::set_running::<S>);
        self.world.resource_mut::<Wishes>().0.push(wish);
    }

    /// Whether the object has a script of this kind that does not [rest](Self::set_running).
    pub fn is_running<S: Script>(&self) -> bool {
        self.get::<Live<S>>().is_some_and(|l| !l.is_resting)
    }

    /// Where another object is, in metres from the middle of the world. Nothing if it is gone.
    pub fn position_of(&self, other: Entity) -> Option<Vec3> {
        let other = self.world.get_entity(other).ok()?;
        let (sector, transform) = other.get_components::<(&Sector, &Transform)>().ok()?;
        Some(Position::new(*sector, transform.translation) - Position::default())
    }

    /// Takes a part away until it is [turned on](Self::turn_on) again, once the script has done
    /// what it does now. A script has the name of its type: `me.turn_off("Chaser")`.
    pub fn turn_off(&mut self, part: &str) {
        let wish = Wish::TurnOff(self.entity, part.into());
        self.world.resource_mut::<Wishes>().0.push(wish);
    }

    /// Gives back a part that was turned off, as it was set. A script begins anew. To only let
    /// one rest, use [`set_running`](Self::set_running).
    pub fn turn_on(&mut self, part: &str) {
        let wish = Wish::TurnOn(self.entity, part.into());
        self.world.resource_mut::<Wishes>().0.push(wish);
    }

    // ---- The game --------------------------------------------------------------------

    /// Shows another scene of the project, such as `"scenes/cave.ascene"`, once all scripts have
    /// run. Everything of this one goes, and the game has its usual speed. Resources stay, so
    /// keep there what the next scene needs.
    pub fn open_scene(&mut self, path: &str) {
        self.world.resource_mut::<NextScene>().0 = Some(Next::Other(path.into()));
    }

    /// Begins the scene from its start.
    pub fn restart_scene(&mut self) {
        self.world.resource_mut::<NextScene>().0 = Some(Next::Again);
    }

    /// Ends the game. In the editor, it stops.
    pub fn quit(&mut self) {
        self.world
            .resource_mut::<ExitRequest>()
            .exit(AppExit::Success);
    }

    // ---- More of the world -----------------------------------------------------------

    /// The object that was chosen in the editor for a field. Nothing if there is none or it is
    /// gone.
    pub fn target(&self, target: Target) -> Option<Entity> {
        ae_scene::entity_of(self.world, self.entity, target.0?)
    }

    /// Puts another one of an object of the scene into the world, with everything inside of
    /// it, at a place. The object can be turned off in the scene, so that it is only a pattern.
    pub fn spawn(&mut self, name: &str, position: Vec3) -> Option<Entity> {
        let shown = self.world.get_resource::<Shown>()?;
        let object = shown.file().objects().iter().find(|o| o.name == name)?;
        self.put(object.id, position)
    }

    /// The same with an object that was chosen in the editor for a field.
    pub fn spawn_target(&mut self, target: Target, position: Vec3) -> Option<Entity> {
        self.put(target.0?, position)
    }

    /// Makes a new one of an object that has a file of its own, at a place. It stands as it does
    /// in that file. Nothing if none was chosen, or if the file cannot be used.
    pub fn spawn_pattern(&mut self, pattern: &Pattern, position: Vec3) -> Option<Entity> {
        if pattern.0.is_empty() {
            return None;
        }
        let at = Position::new(Sector::ORIGIN, position);
        let at = (at.sector, Transform::at(at.local));
        ae_scene::spawn_pattern(self.world, &pattern.0, at)
    }

    fn put(&mut self, id: ObjectId, position: Vec3) -> Option<Entity> {
        let shown = self.world.get_resource::<Shown>()?;
        let place = shown.file().get(id)?.place;
        let at = Position::new(Sector::ORIGIN, position);
        let transform = Transform {
            translation: at.local,
            rotation: place.turn(),
            scale: place.scale.into(),
        };
        ae_scene::spawn(self.world, id, Some((at.sector, transform)))
    }

    /// Takes the object out of the world, with everything inside of it, once the script has
    /// done what it does now.
    pub fn destroy(&mut self) {
        let wish = Wish::Destroy(self.entity);
        self.world.resource_mut::<Wishes>().0.push(wish);
    }

    /// A component of the object.
    pub fn get<C: Component>(&self) -> Option<&C> {
        self.world.get::<C>(self.entity)
    }

    /// A component of the object, to change it.
    pub fn get_mut<C: Component<Mutability = Mutable>>(&mut self) -> Option<Mut<'_, C>> {
        self.world.get_mut::<C>(self.entity)
    }

    /// Gives the object a component.
    pub fn insert(&mut self, bundle: impl Bundle) {
        if let Ok(mut entity) = self.world.get_entity_mut(self.entity) {
            entity.insert(bundle);
        }
    }

    /// Another script on the object. A script cannot reach itself in this way while it runs.
    pub fn script<S: Script>(&mut self) -> Option<&mut S> {
        let live = self.world.get_mut::<Live<S>>(self.entity)?;
        live.into_inner().script.as_mut()
    }

    /// Something that there is only one of in the world, such as a list of scores.
    pub fn resource<R: Resource>(&self) -> Option<&R> {
        self.world.get_resource()
    }

    /// The whole world, only to look at it.
    pub fn peek(&self) -> &World {
        self.world
    }

    /// Whether it is asked in a tick, and not in a frame.
    pub fn is_tick(&self) -> bool {
        self.is_tick
    }

    /// The whole world, for everything that is not here.
    pub fn world(&mut self) -> &mut World {
        self.world
    }
}
