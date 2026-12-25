//! One tick: what entities ask for goes in, time passes, and where everything is comes out.

use std::collections::HashSet;
use std::sync::PoisonError;

use astra_engine::ecs::entity::EntityHashSet;
use astra_engine::ecs::system::SystemParam;
use astra_engine::prelude::*;
use rapier3d::prelude as r;

use crate::physics::{BodyEntry, ColliderEntry, PERSON, entity_of, groups};
use crate::{Body, Character, Collider, Moves, PartOf, Physics, Pushes, Touch, Velocity};

/// The longest step, in seconds. Longer ones let stacks tremble.
const STEP: f32 = 1.0 / 60.0;
/// Bodies can be this many sectors from the origin before it follows them.
const LEASH: i64 = 2;
/// Scales that differ less are the same. Turning a parent changes the last digits.
const SAME: f32 = 1e-3;
/// Lighter bodies would fly away at the first touch.
const LIGHTEST: f32 = 1e-3;
/// Ticks in which a change is looked at. The second one is for what the first one woke.
pub(crate) const STIR: u8 = 2;

type Place = (Sector, Transform);
type Moved<T> = Or<(Changed<Transform>, Changed<Sector>, Changed<T>)>;
type At<'a, T> = (Entity, Ref<'a, T>, &'a Sector, &'a Transform);
type NewSpeed = (With<Body>, Changed<Velocity>);
type Whole = (
    &'static Collider,
    &'static Sector,
    &'static Transform,
    Option<&'static PartOf>,
);

/// What entities ask for.
#[derive(SystemParam)]
pub(crate) struct Asked<'w, 's> {
    bodies: Query<'w, 's, At<'static, Body>, Moved<Body>>,
    colliders: Query<'w, 's, At<'static, Collider>, Moved<Collider>>,
    parts: Query<'w, 's, Entity, (Changed<PartOf>, With<Collider>)>,
    characters: Query<'w, 's, (), With<Character>>,
    all_bodies: Query<'w, 's, (&'static Body, &'static Sector, &'static Transform)>,
    all_colliders: Query<'w, 's, Whole>,
    velocities: Query<'w, 's, (Entity, &'static Velocity), NewSpeed>,
    no_bodies: RemovedComponents<'w, 's, Body>,
    no_colliders: RemovedComponents<'w, 's, Collider>,
    no_parts: RemovedComponents<'w, 's, PartOf>,
}

/// Characters move by rules, whatever their body says.
fn ruled(characters: &Query<(), With<Character>>, entity: Entity, body: &Body) -> Body {
    let mut body = *body;
    if characters.contains(entity) {
        body.moves = Moves::ByRules;
    }
    body
}

/// Something that could sleep is held after so many seconds more.
const HOLD: f32 = 0.1;

/// Lists that are used again in every tick.
#[derive(Default)]
pub(crate) struct Lists {
    /// Colliders that have to be made again.
    rebuild: EntityHashSet,
    /// Bodies whose colliders or mass have changed.
    weigh: EntityHashSet,
}

fn is_place((_, transform): Place) -> bool {
    transform.translation.is_finite() && transform.rotation.is_finite()
}

fn is_same_scale(a: Vec3, b: Vec3) -> bool {
    (a - b).abs().cmple(a.abs() * SAME + 1e-6).all()
}

fn is_same_place(a: Place, b: Place) -> bool {
    a.0 == b.0 && a.1.translation == b.1.translation && a.1.rotation == b.1.rotation
}

fn finite(value: f32, instead: f32) -> f32 {
    if value.is_finite() { value } else { instead }
}

impl Physics {
    pub(crate) fn pose(&self, (sector, transform): Place) -> r::Pose {
        let local = transform.translation;
        let turn = transform.rotation;
        let turn = if turn.length_squared() > 1e-6 {
            turn.normalize()
        } else {
            Quat::IDENTITY
        };
        r::Pose::from_parts(self.inside(Position { sector, local }), turn)
    }

    /// Takes a collider out, and tells those who touch it.
    fn remove_collider(&mut self, entity: Entity, lists: &mut Lists) {
        let Some(entry) = self.colliders.remove(&entity) else {
            return;
        };
        self.stirred = STIR;
        let end = |other: Option<&r::Collider>, is_trigger| {
            other.map(|other| Touch {
                entities: [entity, entity_of(other.user_data)],
                begins: false,
                is_trigger,
                place: None,
                normal: Vec3::ZERO,
                speed: 0.0,
            })
        };
        let other = |a, b| {
            self.world
                .colliders
                .get(if a == entry.handle { b } else { a })
        };
        for pair in self.world.contact_pairs_with(entry.handle) {
            if pair.has_any_active_contact() {
                let ended = end(other(pair.collider1, pair.collider2), false);
                self.touches.extend(ended);
            }
        }
        for (a, _, b, _, do_meet) in self.world.intersection_pairs_with(entry.handle) {
            if do_meet {
                self.touches.extend(end(other(a, b), true));
            }
        }
        if let Some(body) = self.world.remove_collider(entry.handle)
            && let Some(body) = body.parent().and_then(|b| self.world.bodies.get(b))
        {
            lists.weigh.insert(entity_of(body.user_data));
        }
    }

    /// Takes a body out. Its colliders have to be made again.
    fn remove_body(&mut self, entity: Entity, lists: &mut Lists) {
        let Some(entry) = self.bodies.remove(&entity) else {
            return;
        };
        self.stirred = STIR;
        let body = self.world.bodies.get(entry.handle);
        let handles = body.map(|b| b.colliders()).unwrap_or_default();
        let own = handles.iter().filter_map(|h| self.world.colliders.get(*h));
        let own: Vec<Entity> = own.map(|c| entity_of(c.user_data)).collect();
        for part in own {
            self.remove_collider(part, lists);
            lists.rebuild.insert(part);
        }
        self.unjoin(entry.handle);
        self.world.remove_body(entry.handle);
        lists.weigh.remove(&entity);
    }

    fn set_body(&mut self, entity: Entity, body: &Body, place: Place, lists: &mut Lists) {
        let kind = match body.moves {
            Moves::Freely => r::RigidBodyType::Dynamic,
            Moves::ByRules => r::RigidBodyType::KinematicPositionBased,
        };
        if !self.bodies.contains_key(&entity) {
            if !is_place(place) {
                return;
            }
            if self.bodies.is_empty() && self.colliders.is_empty() {
                self.origin = place.0;
            }
            let new = r::RigidBodyBuilder::new(kind)
                .pose(self.pose(place))
                .user_data(u128::from(entity.to_bits()));
            let entry = BodyEntry {
                handle: self.world.insert_body(new),
                place,
                velocity: Velocity::default(),
                mass: body.mass,
            };
            self.bodies.insert(entity, entry);
            // Parts that came before their body wait for it.
            let waiting = self.colliders.iter();
            let waiting = waiting.filter(|(e, c)| **e == entity || c.part_of == Some(entity));
            lists.rebuild.extend(waiting.map(|(e, _)| *e));
        }
        lists.weigh.insert(entity);
        self.stirred = STIR;
        let entry = self.bodies.get_mut(&entity).expect("it is there now");
        entry.mass = finite(body.mass, 1.0).max(LIGHTEST);
        let Some(to) = self.world.bodies.get_mut(entry.handle) else {
            return;
        };
        if to.body_type() != kind {
            to.set_body_type(kind, true);
            // A mesh is a hull while it moves freely.
            let parts = to.colliders().iter();
            let parts = parts.filter_map(|h| self.world.colliders.get(*h));
            lists.rebuild.extend(parts.map(|c| entity_of(c.user_data)));
        }
        to.set_gravity_scale(finite(body.gravity, 1.0), true);
        to.set_linear_damping(finite(body.drag, 0.0).max(0.0));
        to.set_angular_damping(finite(body.spin_drag, 0.0).max(0.0));
        let slow = finite(body.sleeps_below, 0.05);
        // Rapier keeps those awake whose limit is negative.
        to.activation_mut().normalized_linear_threshold = if slow > 0.0 { slow } else { -1.0 };
        to.enable_ccd(body.is_bullet);
        let all = [
            r::LockedAxes::TRANSLATION_LOCKED_X,
            r::LockedAxes::TRANSLATION_LOCKED_Y,
            r::LockedAxes::TRANSLATION_LOCKED_Z,
            r::LockedAxes::ROTATION_LOCKED_X,
            r::LockedAxes::ROTATION_LOCKED_Y,
            r::LockedAxes::ROTATION_LOCKED_Z,
        ];
        let is_locked = body.locks.walk.into_iter().chain(body.locks.turn);
        let locks = all.into_iter().zip(is_locked).filter(|(_, is)| *is);
        let locks = locks.fold(r::LockedAxes::empty(), |all, (one, _)| all | one);
        if to.locked_axes() != locks {
            to.set_locked_axes(locks, true);
        }
    }

    /// Makes a collider, instead of the one that the entity had.
    fn set_collider(&mut self, entity: Entity, asked: &Asked<'_, '_>, lists: &mut Lists) {
        self.remove_collider(entity, lists);
        let Ok((collider, sector, transform, part)) = asked.all_colliders.get(entity) else {
            return;
        };
        let place = (*sector, *transform);
        if !is_place(place) {
            return;
        }
        if self.bodies.is_empty() && self.colliders.is_empty() {
            self.origin = place.0;
        }
        let has_own = self.bodies.contains_key(&entity);
        let part = part.filter(|_| !has_own);
        let owner = if has_own {
            Some(entity)
        } else {
            part.map(|p| p.body).filter(|b| self.bodies.contains_key(b))
        };
        let body = owner.and_then(|b| Some((b, self.bodies.get(&b)?.handle)));
        let is_free = body.is_some_and(|(_, handle)| {
            let body = self.world.bodies.get(handle);
            body.is_some_and(r::RigidBody::is_dynamic)
        });
        let scale = transform.scale;
        let Some(shape) = self.cooked.shape(&collider.shape, scale, is_free) else {
            log::warn!(%entity, "the shape of a collider has no size, or numbers that are none");
            return;
        };
        // Where the entity is, seen from its body or from the world.
        let from = match (body, part) {
            (Some(_), None) => r::Pose::IDENTITY,
            (Some(_), Some(part)) if part.place.is_finite() && part.turn.is_finite() => {
                r::Pose::from_parts(part.place, part.turn.normalize())
            }
            _ => self.pose(place),
        };
        let middle = collider.middle * scale;
        let middle = if middle.is_finite() {
            middle
        } else {
            Vec3::ZERO
        };
        let mut meets = r::ActiveCollisionTypes::default();
        if collider.is_trigger {
            // A door notices a lift too, and not only what moves freely.
            meets = r::ActiveCollisionTypes::all() - r::ActiveCollisionTypes::FIXED_FIXED;
        }
        let walks = owner.is_some_and(|owner| asked.characters.contains(owner));
        let person = if walks { PERSON } else { 0 };
        let new = r::ColliderBuilder::new(shape)
            .position(from * r::Pose::from_translation(middle))
            .sensor(collider.is_trigger)
            .friction(finite(collider.friction, 0.5).max(0.0))
            .restitution(finite(collider.bounce, 0.0).clamp(0.0, 1.0))
            // The bouncier one of the two decides, or a ball would not jump on a floor.
            .restitution_combine_rule(r::CoefficientCombineRule::Max)
            .collision_groups(groups(collider.layers))
            .active_events(r::ActiveEvents::COLLISION_EVENTS)
            .active_collision_types(meets)
            .density(if collider.is_trigger { 0.0 } else { 1.0 })
            .user_data(u128::from(entity.to_bits()) | person);
        let handle = self.world.insert_collider(new, body.map(|b| b.1));
        if let Some((owner, handle)) = body {
            lists.weigh.insert(owner);
            self.world.wake_up(handle, true);
        }
        let entry = ColliderEntry {
            handle,
            scale,
            part_of: part.map(|p| p.body),
            tall: None,
        };
        self.colliders.insert(entity, entry);
        self.stirred = STIR;
    }

    /// Spreads the mass of a body evenly over its colliders.
    fn weigh(&mut self, entity: Entity) {
        let Some(entry) = self.bodies.get(&entity) else {
            return;
        };
        let world = &mut self.world;
        let Some(body) = world.bodies.get_mut(entry.handle) else {
            return;
        };
        let solid = |c: &&r::Collider| !c.is_sensor();
        let parts = body.colliders().iter();
        let parts = parts.filter_map(|h| world.colliders.get(*h)).filter(solid);
        let volume: f32 = parts.map(|c| c.volume().abs()).sum();
        if volume.is_finite() && volume > 1e-9 {
            let density = entry.mass / volume;
            for handle in body.colliders() {
                if let Some(collider) = world.colliders.get_mut(*handle)
                    && !collider.is_sensor()
                    && collider.density() != density
                {
                    collider.set_density(density);
                }
            }
            body.set_additional_mass(0.0, true);
        } else {
            // Like a ball of 1 m, so that it can turn.
            let turns = Vec3::splat(entry.mass * 0.1);
            let mass = r::MassProperties::new(Vec3::ZERO, entry.mass, turns);
            body.set_additional_mass_properties(mass, true);
        }
        // At once, as a push in this tick needs the middle of the mass.
        body.recompute_mass_properties_from_colliders(&world.colliders);
    }

    /// Holds everything in its place that is slow enough to sleep, but does not fall asleep.
    ///
    /// Rapier lets things that touch or hang together sleep only if no contact of theirs has ended
    /// lately. A hand that trembles on the floor keeps a whole body awake so. Once nothing moves,
    /// contacts stay as they are, and all of them fall asleep.
    fn hold(&mut self) {
        let world = &self.world;
        let bodies = || {
            let all = world.islands.active_bodies();
            all.filter_map(|handle| Some((handle, world.bodies.get(handle)?)))
        };
        let is_ready = |body: &r::RigidBody| {
            let own = body.activation();
            own.time_since_can_sleep > own.time_until_sleep + HOLD
        };
        let ready = bodies().filter(|(_, body)| body.is_dynamic() && is_ready(body));
        let mut held: Vec<_> = ready.map(|(handle, _)| handle).collect();
        if held.is_empty() {
            return;
        }
        // Nothing that belongs together may move any more.
        let island = |handle| world.islands.persistent_island_of(&world.bodies, handle);
        let moving = bodies().filter(|(_, body)| !is_ready(body));
        let moving: HashSet<_> = moving.filter_map(|(handle, _)| island(handle)).collect();
        held.retain(|handle| island(*handle).is_some_and(|own| !moving.contains(&own)));
        for handle in held {
            let user_data = self.world.bodies[handle].user_data;
            let Some(entry) = self.bodies.get(&entity_of(user_data)) else {
                continue;
            };
            let pose = self.pose(entry.place);
            let body = &mut self.world.bodies[handle];
            body.set_position(pose, false);
            body.set_linvel(Vec3::ZERO, false);
            body.set_angvel(Vec3::ZERO, false);
        }
    }

    /// Keeps the origin near to what moves, where numbers are exact.
    fn follow(&mut self) {
        let mut around: Option<[Sector; 2]> = None;
        for handle in self.world.islands.active_bodies() {
            let body = self.world.bodies.get(handle);
            let entry = body.and_then(|b| self.bodies.get(&entity_of(b.user_data)));
            let Some(sector) = entry.map(|e| e.place.0) else {
                continue;
            };
            let [low, high] = around.unwrap_or([sector; 2]);
            around = Some([
                Sector::new(low.x.min(sector.x), low.z.min(sector.z)),
                Sector::new(high.x.max(sector.x), high.z.max(sector.z)),
            ]);
        }
        let Some([low, high]) = around else { return };
        let middle = |a: i32, b: i32| i64::midpoint(i64::from(a), i64::from(b)) as i32;
        let new = Sector::new(middle(low.x, high.x), middle(low.z, high.z));
        let away = |a: i32, b: i32| (i64::from(a) - i64::from(b)).abs();
        let origin = self.origin;
        if away(new.x, origin.x).max(away(new.z, origin.z)) <= LEASH {
            return;
        }
        let way = origin.way_from(new);
        self.origin = new;
        for (_, body) in self.world.bodies.iter_mut() {
            let mut pose = *body.position();
            pose.translation += way;
            body.set_position(pose, false);
        }
        for (_, collider) in self.world.colliders.iter_mut() {
            if collider.parent().is_none() {
                collider.set_translation(collider.translation() + way);
            }
        }
    }
}

/// Brings Rapier in step with the entities. It looks only at those that changed.
pub(crate) fn gather(
    mut physics: ResMut<Physics>,
    mut asked: Asked<'_, '_>,
    mut pushes: Query<(Entity, &mut Pushes), Changed<Pushes>>,
    mut lists: Local<Lists>,
) {
    let physics = &mut *physics;
    let lists = &mut *lists;
    physics.touches.clear();

    // What is gone, or was given away and put back.
    for entity in asked.no_colliders.read() {
        physics.remove_collider(entity, lists);
        lists.rebuild.insert(entity);
    }
    for entity in asked.no_bodies.read() {
        physics.remove_body(entity, lists);
        if let Ok((body, sector, transform)) = asked.all_bodies.get(entity) {
            let body = ruled(&asked.characters, entity, body);
            physics.set_body(entity, &body, (*sector, *transform), lists);
        }
    }
    lists.rebuild.extend(asked.no_parts.read());
    lists.rebuild.extend(asked.parts.iter());

    // Before anything is placed. It has to be the same for all.
    physics.follow();

    for (entity, body, sector, transform) in &asked.bodies {
        let place = (*sector, *transform);
        let is_new = body.is_changed();
        let body = ruled(&asked.characters, entity, &body);
        if is_new || !physics.bodies.contains_key(&entity) {
            physics.set_body(entity, &body, place, lists);
        }
        let pose = physics.pose(place);
        let Some(entry) = physics.bodies.get_mut(&entity) else {
            continue;
        };
        if is_same_place(entry.place, place) || !is_place(place) {
            continue;
        }
        entry.place = place;
        physics.stirred = STIR;
        match body.moves {
            Moves::Freely => {
                if let Some(body) = physics.world.bodies.get_mut(entry.handle) {
                    body.set_position(pose, true);
                }
            }
            Moves::ByRules => physics.led.push((entry.handle, pose)),
        }
    }
    for (entity, collider, sector, transform) in &asked.colliders {
        let entry = physics.colliders.get(&entity);
        let is_right = |e: &&ColliderEntry| is_same_scale(e.scale, transform.scale);
        let Some(entry) = entry.filter(is_right).filter(|_| !collider.is_changed()) else {
            lists.rebuild.insert(entity);
            continue;
        };
        // Those with a body go with it.
        let handle = entry.handle;
        let is_alone = |c: &r::Collider| c.parent().is_none();
        let place = (*sector, *transform);
        if physics.world.colliders.get(handle).is_some_and(is_alone) && is_place(place) {
            let middle = r::Pose::from_translation(collider.middle * transform.scale);
            let pose = physics.pose(place) * middle;
            if let Some(collider) = physics.world.colliders.get_mut(handle)
                && *collider.position() != pose
            {
                collider.set_position(pose);
                physics.stirred = STIR;
            }
        }
    }
    // Bodies are all there by now, and a new one may have asked for its parts.
    let rebuild = std::mem::take(&mut lists.rebuild);
    for entity in &rebuild {
        physics.set_collider(*entity, &asked, lists);
    }
    lists.rebuild = rebuild;
    lists.rebuild.clear();
    for entity in lists.weigh.drain() {
        physics.weigh(entity);
    }

    for (entity, velocity) in &asked.velocities {
        let Some(entry) = physics.bodies.get_mut(&entity) else {
            continue;
        };
        let is_sound = velocity.linear.is_finite() && velocity.angular.is_finite();
        if entry.velocity == *velocity || !is_sound {
            continue;
        }
        entry.velocity = *velocity;
        physics.stirred = STIR;
        if let Some(body) = physics.world.bodies.get_mut(entry.handle) {
            body.set_linvel(velocity.linear, true);
            body.set_angvel(velocity.angular, true);
        }
    }
    for (entity, mut pushes) in &mut pushes {
        let now = std::mem::take(pushes.bypass_change_detection());
        let all = [now.force, now.torque, now.impulse, now.spin];
        if now == Pushes::default() || !all.iter().all(|v| v.is_finite()) {
            continue;
        }
        let Some(entry) = physics.bodies.get(&entity) else {
            continue;
        };
        let Some(body) = physics.world.bodies.get_mut(entry.handle) else {
            continue;
        };
        // From the place of the entity to the middle of the mass.
        let way = body.translation() - body.center_of_mass();
        body.apply_impulse(now.impulse, true);
        body.apply_torque_impulse(now.spin + way.cross(now.impulse), true);
        body.add_force(now.force, true);
        body.add_torque(now.torque + way.cross(now.force), true);
        physics.pushed.push(entry.handle);
        physics.stirred = STIR;
    }
}

/// Lets a tick pass, and writes where everything is now.
pub(crate) fn advance(
    mut physics: ResMut<Physics>,
    mut places: Query<(&mut Sector, &mut Transform, &mut Velocity)>,
    time: Res<TickTime>,
) {
    let physics = &mut *physics;
    let delta = time.delta.as_secs_f32();
    if delta <= 0.0 {
        return;
    }
    if physics.last_gravity != physics.gravity && physics.gravity.is_finite() {
        physics.last_gravity = physics.gravity;
        physics.world.gravity = physics.gravity;
        physics.world.wake_up_all(true);
        physics.stirred = STIR;
    }
    // Everything sleeps, and nobody has touched anything.
    if physics.stirred == 0 && physics.awake.is_empty() && physics.awake() == 0 {
        return;
    }
    physics.stirred = physics.stirred.saturating_sub(1);
    let steps = (delta / STEP - 0.01).ceil().max(1.0);
    physics.world.integration_parameters.dt = delta / steps;
    physics.listener.origin = physics.origin;
    let world = &mut physics.world;
    for step in 0..steps as u32 {
        let left = steps - step as f32;
        for (handle, to) in &physics.led {
            if let Some(body) = world.bodies.get_mut(*handle) {
                let next = if left <= 1.0 {
                    *to
                } else {
                    body.position().lerp(to, 1.0 / left)
                };
                body.set_next_kinematic_position(next);
            }
        }
        world.step_with_events(&(), &physics.listener);
    }
    physics.led.clear();
    for handle in physics.pushed.drain(..) {
        if let Some(body) = world.bodies.get_mut(handle) {
            body.reset_forces(false);
            body.reset_torques(false);
        }
    }
    let heard = physics.listener.heard.get_mut();
    let heard = heard.unwrap_or_else(PoisonError::into_inner);
    physics.touches.append(heard);

    physics.hold();

    // Those that fell asleep in this tick have moved a last time.
    let slept = physics.awake.len();
    physics.awake.extend(physics.world.islands.active_bodies());
    for handle in &physics.awake {
        let Some(body) = physics.world.bodies.get(*handle) else {
            continue;
        };
        let entity = entity_of(body.user_data);
        let Some(entry) = physics.bodies.get_mut(&entity) else {
            continue;
        };
        let Ok((mut sector, mut transform, mut velocity)) = places.get_mut(entity) else {
            continue;
        };
        let new = Velocity {
            linear: body.linvel(),
            angular: body.angvel(),
        };
        if new.linear.is_finite() && new.angular.is_finite() {
            entry.velocity = new;
            velocity.set_if_neq(new);
        }
        let pose = body.position();
        // What moves by rules is where its rules have put it, to the last digit.
        if !body.is_dynamic() || !pose.translation.is_finite() || !pose.rotation.is_finite() {
            continue;
        }
        let at = Position::new(physics.origin, pose.translation);
        let place = Transform {
            translation: at.local,
            rotation: pose.rotation,
            scale: transform.scale,
        };
        entry.place = (at.sector, place);
        sector.set_if_neq(at.sector);
        transform.set_if_neq(place);
    }
    physics.awake.drain(..slept);
}
