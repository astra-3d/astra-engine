//! What a script can reach.

use ae_app::{FrameTime, TickTime};
use ae_ecs::component::Mutable;
use ae_ecs::name::Name;
use ae_ecs::prelude::*;
use ae_platform::{Input, KeyCode, MouseButton};
use ae_scene::Shown;
use ae_world::glam::{EulerRot, Quat, Vec3};
use ae_world::{Position, Sector, Transform};

use crate::run::{Doomed, Live};
use crate::{Script, Target};

/// The object that a script is on, and through it the whole world.
///
/// Places are in metres from the middle of the world. Very far away, use
/// [`place`](Self::place), which stays exact.
pub struct Me<'w> {
    world: &'w mut World,
    entity: Entity,
    is_tick: bool,
}

impl<'w> Me<'w> {
    pub(crate) fn new(world: &'w mut World, entity: Entity, is_tick: bool) -> Self {
        Self {
            world,
            entity,
            is_tick,
        }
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
        let (id, place) = (object.id, object.place);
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
        self.world.resource_mut::<Doomed>().0.push(self.entity);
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

    /// The whole world, for everything that is not here.
    pub fn world(&mut self) -> &mut World {
        self.world
    }
}
