//! What is simulated, and what games ask about it.

use std::sync::{Mutex, PoisonError};

use astra_engine::ecs::entity::EntityHashMap;
use astra_engine::prelude::*;
use rapier3d::prelude as r;

use crate::cook::Cooked;
use crate::joint::Joints;
use crate::{Layers, Velocity};

/// The most that a thick ray finds, as it has to look for each of them anew.
const MOST_MET: usize = 64;

/// Two colliders that began or stopped to touch in the last tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// The entities with the colliders.
    pub entities: [Entity; 2],
    /// Whether they touch now, or no longer.
    pub begins: bool,
    /// Whether one of them is a trigger.
    pub is_trigger: bool,
    /// Where. Only known when solid ones begin to touch.
    pub place: Option<Position>,
    /// The way out of the second one, towards the first. Zero without a place.
    pub normal: Vec3,
    /// How fast they moved towards each other, in m/s.
    pub speed: f32,
}

impl Touch {
    /// The other one, as one of them sees it.
    pub fn other(&self, own: Entity) -> Option<Entity> {
        let [a, b] = self.entities;
        match own {
            _ if own == a => Some(b),
            _ if own == b => Some(a),
            _ => None,
        }
    }
}

/// What a ray has met.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// The entity with the collider.
    pub entity: Entity,
    /// Where.
    pub place: Position,
    /// The way out of its surface. Zero if the ray began inside.
    pub normal: Vec3,
    /// How far away, in metres.
    pub distance: f32,
}

/// What a question looks at.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// Without this one and everything that belongs to its body, such as whoever asks.
    pub except: Option<Entity>,
    /// Also at triggers.
    pub triggers: bool,
    /// Only at colliders in these layers.
    pub layers: u32,
    /// Only at what others have to walk round, such as floors, walls, doors and lifts: no free
    /// bodies and no characters.
    pub only_still: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            except: None,
            triggers: false,
            layers: u32::MAX,
            only_still: false,
        }
    }
}

impl Look {
    /// At everything solid except one.
    pub fn except(entity: Entity) -> Self {
        Self {
            except: Some(entity),
            ..Self::default()
        }
    }
}

pub(crate) struct BodyEntry {
    pub handle: r::RigidBodyHandle,
    /// The place and the speed as they were written, to notice when somebody changes them.
    pub place: (Sector, Transform),
    pub velocity: Velocity,
    pub mass: f32,
}

pub(crate) struct ColliderEntry {
    pub handle: r::ColliderHandle,
    /// The scale that its shape has.
    pub scale: Vec3,
    /// The body that it wants to belong to.
    pub part_of: Option<Entity>,
    /// The shape and place of a character that crouches, as they are when it stands.
    pub tall: Option<(r::SharedShape, r::Pose)>,
}

/// Everything that is simulated in this application.
#[derive(Resource)]
pub struct Physics {
    /// What pulls on free bodies, in m/s². The default is that of the earth, downwards.
    pub gravity: Vec3,
    pub(crate) last_gravity: Vec3,
    pub(crate) world: r::PhysicsWorld,
    /// The sector in whose middle the origin of Rapier is.
    pub(crate) origin: Sector,
    pub(crate) bodies: EntityHashMap<BodyEntry>,
    pub(crate) colliders: EntityHashMap<ColliderEntry>,
    pub(crate) cooked: Cooked,
    pub(crate) joints: Joints,
    pub(crate) touches: Vec<Touch>,
    pub(crate) awake: Vec<r::RigidBodyHandle>,
    /// Bodies that move by rules in this tick, and where they go.
    pub(crate) led: Vec<(r::RigidBodyHandle, r::Pose)>,
    /// Bodies that something pushes in this tick.
    pub(crate) pushed: Vec<r::RigidBodyHandle>,
    pub(crate) listener: Listener,
    /// For how many ticks Rapier still has to look at a change, even if nothing is awake.
    pub(crate) stirred: u8,
}

impl Default for Physics {
    fn default() -> Self {
        let gravity = Vec3::Y * -9.81;
        Self {
            gravity,
            last_gravity: gravity,
            world: r::PhysicsWorld {
                gravity,
                ..Default::default()
            },
            origin: Sector::ORIGIN,
            bodies: EntityHashMap::default(),
            colliders: EntityHashMap::default(),
            cooked: Cooked::default(),
            joints: Joints::default(),
            touches: Vec::new(),
            awake: Vec::new(),
            led: Vec::new(),
            pushed: Vec::new(),
            listener: Listener::default(),
            stirred: 0,
        }
    }
}

/// In the data of colliders that belong to a character, beside the entity.
pub(crate) const PERSON: u128 = 1 << 64;

pub(crate) fn entity_of(data: u128) -> Entity {
    Entity::from_bits(data as u64)
}

impl Physics {
    /// Where something is for Rapier.
    pub(crate) fn inside(&self, place: Position) -> Vec3 {
        place.sector.way_from(self.origin) + place.local
    }

    fn outside(&self, point: Vec3) -> Position {
        Position::new(self.origin, point)
    }

    /// Who began and who stopped to touch in the last tick, in this order. Of the entities that
    /// are gone by now it still tells.
    pub fn touches(&self) -> &[Touch] {
        &self.touches
    }

    /// Everything solid that touches an entity or a part of its body now, with the way out of it
    /// towards the entity.
    pub fn touching(&self, entity: Entity) -> impl Iterator<Item = (Entity, Vec3)> {
        let own = self.colliders.get(&entity).map(|c| c.handle);
        let body = self.bodies.get(&entity);
        let body = body.and_then(|b| self.world.bodies.get(b.handle));
        let parts = body.map(|b| b.colliders()).unwrap_or_default();
        let own = own.filter(|own| !parts.contains(own));
        parts.iter().copied().chain(own).flat_map(move |own| {
            let pairs = self.world.contact_pairs_with(own);
            pairs.filter_map(move |pair| {
                if !pair.has_any_active_contact() {
                    return None;
                }
                let is_first = pair.collider1 == own;
                let other = if is_first {
                    pair.collider2
                } else {
                    pair.collider1
                };
                let other = self.world.colliders.get(other)?;
                // The normal points from the first to the second.
                let normal = pair.find_deepest_contact()?.0.data.normal;
                let normal = if is_first { -normal } else { normal };
                Some((entity_of(other.user_data), normal))
            })
        })
    }

    /// How many free bodies move at the moment. Those that lie still sleep and cost nothing.
    pub fn awake(&self) -> usize {
        self.world.islands.num_active_bodies()
    }

    fn filter(&self, look: &Look) -> r::QueryFilter<'_> {
        let groups = r::InteractionGroups::new(
            r::Group::ALL,
            r::Group::from_bits_retain(look.layers),
            r::InteractionTestMode::And,
        );
        let mut filter = r::QueryFilter::new().groups(groups);
        if !look.triggers {
            filter = filter.exclude_sensors();
        }
        if look.only_still {
            filter.flags |= r::QueryFilterFlags::EXCLUDE_DYNAMIC;
            filter = filter.predicate(&|_, c| c.user_data & PERSON == 0);
        }
        let Some(except) = look.except else {
            return filter;
        };
        let collider = self.colliders.get(&except).map(|c| c.handle);
        let body = self.bodies.get(&except).map(|b| b.handle);
        let body = body.or_else(|| self.world.colliders.get(collider?)?.parent());
        match (body, collider) {
            (Some(body), _) => filter.exclude_rigid_body(body),
            (None, Some(collider)) => filter.exclude_collider(collider),
            (None, None) => filter,
        }
    }

    /// The first collider on the way from a place, up to a distance. The length of `way` does
    /// not matter. It sees everything as it was after the last tick.
    pub fn ray(&self, from: Position, way: Vec3, reach: f32, look: &Look) -> Option<Hit> {
        let way = way.try_normalize()?;
        let start = self.inside(from);
        if !start.is_finite() || reach.is_nan() {
            return None;
        }
        let ray = r::Ray::new(start, way);
        let filter = self.filter(look);
        let (handle, hit) = self
            .world
            .cast_ray_and_get_normal(&ray, reach, true, filter)?;
        Some(Hit {
            entity: entity_of(self.world.colliders.get(handle)?.user_data),
            place: from + way * hit.time_of_impact,
            normal: hit.normal,
            distance: hit.time_of_impact,
        })
    }

    /// The same for a ball that flies along the way. It finds what a thin ray would miss.
    pub fn ball_ray(
        &self,
        from: Position,
        radius: f32,
        way: Vec3,
        reach: f32,
        look: &Look,
    ) -> Option<Hit> {
        let way = way.try_normalize()?;
        let start = self.inside(from);
        if !start.is_finite() || reach.is_nan() || radius.is_nan() {
            return None;
        }
        self.fly(start, radius, way, reach, self.filter(look))
    }

    fn fly(
        &self,
        start: Vec3,
        radius: f32,
        way: Vec3,
        reach: f32,
        filter: r::QueryFilter<'_>,
    ) -> Option<Hit> {
        let options = rapier3d::parry::query::ShapeCastOptions {
            max_time_of_impact: reach,
            stop_at_penetration: true,
            compute_impact_geometry_on_penetration: true,
            ..Default::default()
        };
        let ball = r::Ball::new(radius.max(1e-3));
        let pose = r::Pose::from_translation(start);
        let (handle, hit) = self.world.cast_shape(&pose, way, &ball, options, filter)?;
        let collider = self.world.colliders.get(handle)?;
        Some(Hit {
            entity: entity_of(collider.user_data),
            place: self.outside(hit.witness1),
            normal: hit.normal1,
            distance: hit.time_of_impact,
        })
    }

    /// Whether two entities belong to the same body.
    pub(crate) fn are_one(&self, a: Entity, b: Entity) -> bool {
        let body = |e: Entity| {
            let own = self.bodies.get(&e).map(|b| b.handle);
            let collider = self.colliders.get(&e).map(|c| c.handle);
            own.or_else(|| self.world.colliders.get(collider?)?.parent())
        };
        a == b || body(a).is_some_and(|own| body(b) == Some(own))
    }

    /// What a ray, or a ball with a radius, meets on its way, the nearest first and not more than
    /// so many. It passes through whoever `keep` does not want.
    #[expect(clippy::too_many_arguments, reason = "they are the pieces of a `Cast`")]
    pub(crate) fn meets(
        &self,
        from: Position,
        radius: f32,
        way: Vec3,
        reach: f32,
        look: &Look,
        keep: &dyn Fn(Entity) -> bool,
        most: usize,
    ) -> Vec<Hit> {
        let start = self.inside(from);
        let is_fine = start.is_finite() && way.is_finite() && way != Vec3::ZERO;
        if !is_fine || reach.is_nan() || radius.is_nan() {
            return Vec::new();
        }
        let mut found: Vec<Hit> = Vec::new();
        if radius <= 0.0 {
            let ray = r::Ray::new(start, way);
            let hit = |collider: &r::Collider, hit: r::RayIntersection| Hit {
                entity: entity_of(collider.user_data),
                place: from + way * hit.time_of_impact,
                normal: hit.normal,
                distance: hit.time_of_impact,
            };
            if most == 1 {
                let is_kept = |_: r::ColliderHandle, c: &r::Collider| {
                    keep(entity_of(c.user_data)) && is_still(look, c)
                };
                let mut filter = self.filter(look);
                filter.predicate = Some(&is_kept);
                let first = self
                    .world
                    .cast_ray_and_get_normal(&ray, reach, true, filter);
                let first =
                    first.and_then(|(handle, h)| Some(hit(self.world.colliders.get(handle)?, h)));
                return first.into_iter().collect();
            }
            let all = self
                .world
                .intersect_ray(ray, reach, true, self.filter(look));
            found.extend(all.map(|(_, c, h)| hit(c, h)).filter(|h| keep(h.entity)));
        } else {
            // One after the other, each time without those that are known.
            while found.len() < most.min(MOST_MET) {
                let is_kept = |_: r::ColliderHandle, c: &r::Collider| {
                    let entity = entity_of(c.user_data);
                    is_still(look, c) && !found.iter().any(|h| h.entity == entity) && keep(entity)
                };
                let mut filter = self.filter(look);
                filter.predicate = Some(&is_kept);
                let Some(next) = self.fly(start, radius, way, reach, filter) else {
                    break;
                };
                found.push(next);
            }
        }
        found.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        found
    }

    /// Whether an upright capsule has room at a place, which is its lowest point.
    pub fn has_room(&self, place: Position, radius: f32, height: f32, look: &Look) -> bool {
        let radius = radius.max(1e-3);
        let half = (height / 2.0 - radius).max(0.0);
        let middle = self.inside(place) + Vec3::Y * (half + radius);
        if !middle.is_finite() || !radius.is_finite() {
            return false;
        }
        let form = r::Capsule::new_y(half, radius);
        let pose = r::Pose::from_translation(middle);
        let mut found = self.world.intersect_shape(pose, &form, self.filter(look));
        found.next().is_none()
    }

    /// The lowest and the highest corner of the box around the collider of an entity, as it was
    /// after the last tick.
    pub fn bounds(&self, entity: Entity) -> Option<[Position; 2]> {
        let handle = self.colliders.get(&entity)?.handle;
        let around = self.world.colliders.get(handle)?.compute_aabb();
        Some([self.outside(around.mins), self.outside(around.maxs)])
    }

    /// Everything that a ball around a place touches.
    pub fn around(&self, place: Position, radius: f32, look: &Look) -> Vec<Entity> {
        let middle = self.inside(place);
        if !middle.is_finite() || !radius.is_finite() {
            return Vec::new();
        }
        let ball = r::Ball::new(radius.max(1e-3));
        let pose = r::Pose::from_translation(middle);
        let found = self.world.intersect_shape(pose, &ball, self.filter(look));
        found.map(|(_, c)| entity_of(c.user_data)).collect()
    }
}

/// The part of [`Physics::filter`] that is lost when a question brings its own predicate.
fn is_still(look: &Look, collider: &r::Collider) -> bool {
    !look.only_still || collider.user_data & PERSON == 0
}

pub(crate) fn groups(layers: Layers) -> r::InteractionGroups {
    r::InteractionGroups::new(
        r::Group::from_bits_retain(layers.own),
        r::Group::from_bits_retain(layers.meets),
        r::InteractionTestMode::And,
    )
}

/// Collects who touches whom while Rapier works.
#[derive(Default)]
pub(crate) struct Listener {
    pub origin: Sector,
    pub heard: Mutex<Vec<Touch>>,
}

impl r::EventHandler for Listener {
    fn handle_collision_event(
        &self,
        bodies: &r::RigidBodySet,
        colliders: &r::ColliderSet,
        event: r::CollisionEvent,
        pair: Option<&r::ContactPair>,
    ) {
        let (Some(a), Some(b)) = (
            colliders.get(event.collider1()),
            colliders.get(event.collider2()),
        ) else {
            // Those that were taken away. `simulate` tells about them.
            return;
        };
        let mut touch = Touch {
            entities: [a, b].map(|c| entity_of(c.user_data)),
            begins: event.started(),
            is_trigger: event.sensor(),
            place: None,
            normal: Vec3::ZERO,
            speed: 0.0,
        };
        let pair = pair.filter(|_| touch.begins);
        if let Some((pair, (manifold, contact))) =
            pair.and_then(|p| Some((p, p.find_deepest_contact()?)))
        {
            // The pair can have them the other way round.
            let is_turned = pair.collider1 != event.collider1();
            let first = if is_turned { b } else { a };
            let at = manifold.subshape_pos1().map_or(contact.local_p1, |pose| {
                pose.transform_point(contact.local_p1)
            });
            let at = first.position().transform_point(at);
            let normal = manifold.data.normal;
            let normal = if is_turned { normal } else { -normal };
            let speed = |c: &r::Collider| {
                let body = c.parent().and_then(|body| bodies.get(body));
                body.map_or(Vec3::ZERO, |body| body.velocity_at_point(at))
            };
            touch.place = Some(Position::new(self.origin, at));
            touch.normal = normal;
            touch.speed = (speed(b) - speed(a)).dot(normal).max(0.0);
        }
        self.heard
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(touch);
    }

    fn handle_contact_force_event(
        &self,
        _: f32,
        _: &r::RigidBodySet,
        _: &r::ColliderSet,
        _: &r::ContactPair,
        _: f32,
    ) {
    }

    fn handle_soft_body_tear_event(&self, _: &r::SoftBodySet, _: &r::SoftBodyTearEvent) {}
}
