//! People and animals: they walk over steps and slopes, slide along walls, and never fall over.

use std::cell::Cell;

use astra_engine::prelude::*;
use rapier3d::parry::query::{self, ShapeCastOptions};
use rapier3d::prelude as r;

use crate::facet::{Answer, FACETS, Facet, Form};
use crate::physics::entity_of;
use crate::step::STIR;
use crate::{Body, Collider, Physics, Shape};

/// How far characters stay away from everything, in metres. At no distance, rounding decides
/// whether something is in the way.
const SKIN: f32 = 0.01;
/// How many things can turn a character aside in a tick.
const TURNS: usize = 4;
/// Nobody falls faster, in m/s.
const FASTEST: f32 = 60.0;
/// Those that stand still look at the ground only every this many ticks.
const REST: u32 = 6;
const RULED: r::RigidBodyType = r::RigidBodyType::KinematicPositionBased;
/// Fewer characters are not worth waking other threads.
const FEW: usize = 32;

/// Lets an entity walk like a person. Tell it where to with [`Walk`], and read [`Footing`].
///
/// It has the form of its [`Collider`], which should be a capsule, and a [`Body`] that moves
/// [by rules](crate::Moves::ByRules), whatever that says. Its place is where the entity is, so
/// with an ordinary capsule that is its middle and not its feet.
///
/// Collisions do not throw it around. It stops at free bodies and pushes them with
/// [`strength`](Self::strength). Down is always against y.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Transform, Walk, Footing, Body = Body::by_rules(), Collider = person())]
pub struct Character {
    /// The highest step that it walks up without a jump, in metres.
    pub step: f32,
    /// The steepest ground that it can stand on, in degrees.
    pub slope: f32,
    /// How quickly it reaches its speed on the ground, in m/s².
    pub quickness: f32,
    /// The same in the air: 0 to have no control there.
    pub air: f32,
    /// How much of gravity it feels.
    pub gravity: f32,
    /// How hard it pushes free bodies that are in its way, in newtons.
    pub strength: f32,
    /// For how long it can still jump after a ledge, and how long before landing it can ask for
    /// the next jump, in seconds. Without it, people think that keys do not work.
    pub grace: f32,
    /// How high it is while it crouches, as a part of its height: 0.6 for a person.
    pub crouch: f32,
}

impl Default for Character {
    fn default() -> Self {
        Self {
            step: 0.35,
            slope: 50.0,
            quickness: 50.0,
            air: 12.0,
            gravity: 1.0,
            strength: 400.0,
            grace: 0.1,
            crouch: 0.6,
        }
    }
}

fn person() -> Collider {
    Collider::new(Shape::Capsule {
        radius: 0.35,
        height: 1.8,
    })
}

/// Where a [`Character`] wants to go. It keeps on until this changes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Walk {
    /// Metres in a second along the axes of the world. Its height does not matter.
    pub velocity: Vec3,
    jump: f32,
    /// How long it still wants to jump.
    asks: f32,
    /// How fast it climbs in this tick.
    climbs: Option<f32>,
    /// Other characters are not in its way in this tick.
    slips: bool,
    /// It makes itself small in this tick.
    ducks: bool,
    /// The speed with which it is thrown.
    flung: Option<Vec3>,
}

impl Walk {
    /// Walks this way, in m/s along the axes of the world.
    pub fn to(velocity: Vec3) -> Self {
        Self {
            velocity,
            ..Self::default()
        }
    }

    /// Jumps this high, in metres, as soon as it stands on something. It forgets about it after
    /// [`Character::grace`].
    pub fn jump(&mut self, height: f32) {
        self.jump = height.max(0.0);
        self.asks = f32::INFINITY;
    }

    /// Holds on to something for one tick, such as a ladder, and climbs at a speed in m/s, or down
    /// if it is less than 0. Say it in every tick, or it falls. Other characters are not in its
    /// way, as it could not go round them.
    pub fn climb(&mut self, speed: f32) {
        self.climbs = speed.is_finite().then_some(speed);
    }

    /// Gets past other characters for one tick as if they were not there, such as in a narrow
    /// door. Once nobody says it any more, they move apart.
    pub fn slip(&mut self) {
        self.slips = true;
    }

    /// Makes itself small for one tick, as low as [`Character::crouch`] says. Its feet stay where
    /// they are. Say it in every tick, or it stands up as soon as there is room above it.
    pub fn crouch(&mut self) {
        self.ducks = true;
    }

    /// Is thrown with a speed in m/s, from the ground or in the air, such as by a hit or a
    /// trampoline. From there on it flies as usual.
    pub fn fling(&mut self, velocity: Vec3) {
        self.flung = velocity.is_finite().then_some(velocity);
    }
}

/// How a [`Character`] stands. Only for reading.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Footing {
    ground: Option<(Entity, r::ColliderHandle)>,
    normal: Vec3,
    /// Its own speed, without that of what it stands on.
    speed: Vec3,
    /// The speed of what it stands on.
    carried: Vec3,
    /// How long it is in the air.
    falls: f32,
    rests: u32,
    /// What it pushes: a body, where, and how much.
    shoves: [Option<(r::RigidBodyHandle, Vec3, Vec3)>; 2],
    /// What it walks against: a collider, where, the way out of it, and how fast.
    bump: Option<(Entity, Position, Vec3, f32)>,
    moves: Option<Vec3>,
    /// How much lower than usual its head is.
    low: f32,
    /// It makes itself small, or stands up again.
    changes: bool,
}

impl Footing {
    /// How much lower than usual its head is, in metres: 0 as long as it does not crouch.
    pub fn low(&self) -> f32 {
        self.low
    }

    /// What it stands on. Nothing in the air and on ground that is too steep.
    pub fn ground(&self) -> Option<Entity> {
        self.ground.map(|(entity, _)| entity)
    }

    /// The way out of the ground, or zero in the air.
    pub fn normal(&self) -> Vec3 {
        self.normal
    }

    /// What it walked against in the last tick, where that was, the way out of it, and how fast it
    /// was. Not the ground.
    pub fn bump(&self) -> Option<(Entity, Position, Vec3, f32)> {
        self.bump
    }

    /// Its speed over the ground, without that of a lift or a ship on which it stands.
    pub fn speed(&self) -> Vec3 {
        self.speed
    }
}

/// Something in the way.
#[derive(Clone, Copy)]
struct Bump {
    /// How far it can go.
    free: f32,
    normal: Vec3,
    at: Vec3,
    handle: r::ColliderHandle,
}

/// Another character near by. To each other they are upright posts, which is far cheaper than
/// any other form, and nobody ends up on the head of another.
#[derive(Clone, Copy)]
struct Post {
    middle: Vec3,
    radius: f32,
    half: f32,
    handle: r::ColliderHandle,
}

impl Post {
    fn new(handle: r::ColliderHandle, around: &r::Aabb) -> Self {
        let half = around.half_extents();
        Self {
            middle: around.center(),
            radius: half.x.max(half.z),
            half: half.y,
            handle,
        }
    }

    /// The way from the other one, if they are beside each other and not above.
    fn from(&self, other: &Self) -> Option<Vec3> {
        let way = self.middle - other.middle;
        (way.y.abs() < self.half + other.half - SKIN).then(|| way.with_y(0.0))
    }

    /// How far it can go a way until it touches the other one, and the way out of that.
    fn meets(&self, other: &Self, way: Vec3) -> Option<(f32, Vec3)> {
        let from = self.from(other)?;
        let radius = self.radius + other.radius;
        let level = way.with_y(0.0);
        let (a, b) = (level.length_squared(), from.dot(level));
        // It goes away from it, or only up or down.
        if b >= 0.0 || a < 1e-6 {
            return None;
        }
        let c = from.length_squared() - radius * radius;
        if c <= 0.0 {
            return Some((0.0, from.try_normalize()?));
        }
        let root = b * b - a * c;
        (root > 0.0).then(|| {
            let far = (-b - root.sqrt()) / a;
            (far, (from + level * far) / radius)
        })
    }

    /// The way out of the other one, if they are in each other.
    fn leaves(&self, other: &Self) -> Option<Vec3> {
        let from = self.from(other)?;
        let deep = self.radius + other.radius + SKIN * 0.5 - from.length();
        // Two at the same place go apart along x, each its own way.
        let aside = if self.handle.0 < other.handle.0 {
            Vec3::X
        } else {
            Vec3::NEG_X
        };
        (deep > SKIN * 0.5).then(|| from.normalize_or(aside) * deep)
    }
}

/// The most things near by that are looked at one by one.
const NEAR: usize = 24;

/// Something near by.
#[derive(Clone, Copy)]
struct Near<'a> {
    handle: r::ColliderHandle,
    other: &'a r::Collider,
    /// All of it that matters is among the facets.
    is_split: bool,
}

/// One character that looks around.
struct Feet<'a> {
    physics: &'a Physics,
    shape: &'a dyn r::Shape,
    /// Its form, seen from the entity.
    form: r::Pose,
    turn: Quat,
    filter: r::QueryFilter<'a>,
    /// It as a post, seen from the entity.
    post: Post,
    posts: [Option<Post>; NEAR],
    /// What is near and no character.
    near: [Option<Near<'a>>; NEAR],
    /// The triangles of lands and meshes that are near.
    facets: [Option<Facet>; FACETS],
    /// Its box, seen from the entity.
    around: r::Aabb,
    /// The ground that it moves along with is not in its way.
    without: Option<r::ColliderHandle>,
    /// The height of the normal of the steepest ground.
    steep: f32,
    /// From its place down to its lowest point.
    leg: f32,
    step: f32,
    /// Then others are not in its way.
    slips: bool,
}

impl<'a> Feet<'a> {
    fn shaped(&self) -> Form<'a> {
        Form {
            shape: self.shape,
            turn: r::Pose::from_rotation(self.turn) * self.form,
        }
    }

    fn near(&self, handle: r::ColliderHandle) -> Option<&'a r::Collider> {
        let mut near = self.near.iter().map_while(Option::as_ref);
        near.find(|n| n.handle == handle).map(|n| n.other)
    }

    fn pose(&self, at: Vec3) -> r::Pose {
        r::Pose::from_parts(at, self.turn) * self.form
    }

    /// Finds everything that it can meet in this tick, so that nobody has to search again.
    fn gather(&mut self, others: &Query<'_, '_, (), With<Character>>, at: Vec3, reach: Vec3) {
        let mut around = self.shape.compute_aabb(&self.pose(at));
        around.mins -= reach;
        around.maxs += reach;
        let world = &self.physics.world;
        let (mut posts, mut near, mut facets) = (0, 0, 0);
        let form = self.shaped();
        let middle = around.center();
        for (handle, other) in world.intersect_aabb_conservative(around, self.filter) {
            if others.contains(entity_of(other.user_data)) {
                if !self.slips
                    && let Some(free) = self.posts.get_mut(posts)
                {
                    *free = Some(Post::new(handle, &other.compute_aabb()));
                    posts += 1;
                }
            } else if let Some(free) = self.near.get_mut(near) {
                near += 1;
                let first = facets;
                let is_split = Facet::each(handle, other, &around, middle, &form, |facet| {
                    let free = self.facets.get_mut(facets);
                    facets += usize::from(free.is_some());
                    free.map(|free| *free = Some(facet)).is_some()
                });
                if !is_split {
                    self.facets[first..facets].fill(None);
                    facets = first;
                }
                *free = Some(Near {
                    handle,
                    other,
                    is_split,
                });
            }
        }
    }

    /// What is in the way, if anything. `way` has a length of 1.
    fn look(&self, at: Vec3, way: Vec3, reach: f32) -> Option<Bump> {
        let options = |most| ShapeCastOptions {
            max_time_of_impact: most,
            stop_at_penetration: false,
            compute_impact_geometry_on_penetration: true,
            ..Default::default()
        };
        // It has to see things before it is too close to them.
        let most = Cell::new(reach + 8.0 * SKIN);
        let mut found: Option<Bump> = None;
        let mut take = |far: f32, normal: Vec3, at: Vec3, handle| {
            let towards = -way.dot(normal);
            if towards <= 1e-4 {
                return;
            }
            let free = (far - SKIN / towards.max(0.125)).max(0.0);
            if free < reach && found.is_none_or(|f| free < f.free) {
                most.set(most.get().min(free + 8.0 * SKIN));
                found = Some(Bump {
                    free,
                    normal,
                    at,
                    handle,
                });
            }
        };
        let own = Post {
            middle: at + self.post.middle,
            ..self.post
        };
        for post in self.posts.iter().map_while(Option::as_ref) {
            if let Some((far, normal)) = own.meets(post, way) {
                take(far, normal, post.middle + normal * post.radius, post.handle);
            }
        }
        let pose = self.pose(at);
        for near in self.near.iter().map_while(Option::as_ref) {
            let (handle, other) = (near.handle, near.other);
            if near.is_split || self.without == Some(handle) {
                continue;
            }
            let place = other.position();
            let hit = query::cast_shapes(
                place,
                Vec3::ZERO,
                other.shape(),
                &pose,
                way,
                self.shape,
                options(reach + 8.0 * SKIN),
            );
            if let Ok(Some(hit)) = hit
                && let Some(normal) = (place.rotation * hit.normal1).try_normalize()
            {
                let at = place.transform_point(hit.witness1);
                take(hit.time_of_impact, normal, at, handle);
            }
        }
        // First those that are easy, so that few of the others are near enough to matter.
        let mut unsure = 0_u64;
        let facets = || self.facets.iter().map_while(Option::as_ref).enumerate();
        for (i, facet) in facets() {
            if self.without == Some(facet.handle) {
                continue;
            }
            match facet.meets(at, way, most.get()) {
                Answer::Free => {}
                Answer::Meets(far) => {
                    let touched = facet.touched(at, way * far);
                    take(far, facet.normal(), touched, facet.handle);
                }
                Answer::Unsure => unsure |= 1 << i,
            }
        }
        for (i, facet) in facets() {
            if unsure & (1 << i) != 0
                && let Some((far, normal, touched)) =
                    facet.cast(&self.shaped(), &self.around, at, way, most.get())
            {
                take(far, normal, touched, facet.handle);
            }
        }
        found
    }

    /// Goes out of what it is in, such as a door that has closed on it.
    fn escape(&self, at: &mut Vec3) {
        for _ in 0..3 {
            let mut out = Vec3::ZERO;
            // Two walls that say the same count once.
            let mut add = |more: Vec3| {
                let known = more.dot(out) / out.length_squared().max(1e-9);
                out += more - out * known.clamp(0.0, 1.0);
            };
            let own = Post {
                middle: *at + self.post.middle,
                ..self.post
            };
            for post in self.posts.iter().map_while(Option::as_ref) {
                if let Some(more) = own.leaves(post) {
                    // The other one goes the other half of the way.
                    add(more * 0.5);
                }
            }
            let pose = self.pose(*at);
            for near in self.near.iter().map_while(Option::as_ref) {
                let other = near.other;
                let body = other.parent();
                let body = body.and_then(|b| self.physics.world.bodies.get(b));
                // Those go away by themselves.
                if near.is_split || body.is_some_and(r::RigidBody::is_dynamic) {
                    continue;
                }
                let found = query::contact(other.position(), other.shape(), &pose, self.shape, 0.0);
                if let Ok(Some(contact)) = found {
                    add(contact.normal1 * (SKIN * 0.5 - contact.dist));
                }
            }
            for facet in self.facets.iter().map_while(Option::as_ref) {
                if let Some(more) = facet.leaves(&self.shaped(), *at, SKIN * 0.5) {
                    add(more);
                }
            }
            if out.length_squared() < 1e-10 || !out.is_finite() {
                return;
            }
            *at += out;
        }
    }

    /// The way out of the ground below a bump, if it can stand there. A round foot on an edge
    /// touches it at an angle, so the surface beside the edge counts.
    fn stand(&self, at: Vec3, bump: &Bump) -> Option<Vec3> {
        if bump.normal.y >= self.steep {
            return Some(bump.normal);
        }
        let out = (bump.at - at).with_y(0.0).normalize_or_zero();
        let from = bump.at + out * SKIN + Vec3::Y * 0.05;
        let ray = r::Ray::new(from, Vec3::NEG_Y);
        let other = self.near(bump.handle)?;
        let hit = (other.shape()).cast_ray_and_get_normal(other.position(), &ray, 0.08, false)?;
        (hit.normal.y >= self.steep).then_some(hit.normal)
    }

    /// Tries to walk up a step. Gives the way that is left.
    fn climb(&self, at: &mut Vec3, way: Vec3, bump: &Bump) -> Option<Vec3> {
        // Nobody climbs on others. And what has no parts is a wall if it is high.
        let other = self.near(bump.handle)?;
        let highest = at.y - self.leg + self.step + 2.0 * SKIN;
        if other.shape().as_composite_shape().is_none() && other.compute_aabb().maxs.y > highest {
            return None;
        }
        let ahead = way.with_y(0.0);
        let far = ahead.length();
        let ahead = ahead.try_normalize()?;
        let rise = self.look(*at, Vec3::Y, self.step);
        let rise = rise.map_or(self.step, |b| b.free);
        let above = *at + Vec3::Y * rise;
        let free = self.look(above, ahead, far).map_or(far, |b| b.free);
        if free < 1e-4 {
            return None;
        }
        let there = above + ahead * free;
        let ground = self.look(there, Vec3::NEG_Y, rise + SKIN)?;
        self.stand(there, &ground)?;
        let new = there - Vec3::Y * ground.free;
        if new.y < at.y - SKIN {
            return None;
        }
        *at = new;
        Some(ahead * (far - free))
    }

    /// Goes a way and slides along what is in it. Tells about everything that it meets.
    fn slide(&self, at: &mut Vec3, way: Vec3, on_ground: bool, mut meet: impl FnMut(&Bump)) {
        let first = way;
        let mut way = way;
        let mut walls = [Vec3::ZERO; TURNS];
        for turn in 0..TURNS {
            let far = way.length();
            if far < 1e-5 {
                return;
            }
            let ahead = way / far;
            let Some(bump) = self.look(*at, ahead, far) else {
                *at += way;
                return;
            };
            *at += ahead * bump.free;
            way -= ahead * bump.free;
            meet(&bump);
            let mut normal = bump.normal;
            if normal.y >= self.steep {
                if on_ground {
                    // Uphill it is as fast as on level ground.
                    way.y = -(normal.x * way.x + normal.z * way.z) / normal.y;
                    walls[turn] = normal;
                    continue;
                }
            } else if normal.y > -0.1 {
                if on_ground && let Some(left) = self.climb(at, way, &bump) {
                    way = left;
                    continue;
                }
                // Steep ground is a wall for those who walk or rise.
                if on_ground || way.y > 0.0 {
                    normal = normal.with_y(0.0).normalize_or(normal);
                }
            }
            let falls = way.y <= 0.0;
            way -= normal * way.dot(normal);
            walls[turn] = normal;
            for wall in &walls[..turn] {
                if way.dot(*wall) < -1e-6 {
                    // Between two walls there is only the way along both.
                    let along = wall.cross(normal).normalize_or_zero();
                    way = along * way.dot(along);
                }
            }
            if falls && !on_ground {
                way.y = way.y.min(0.0);
            }
            // Never back, or it would tremble in a corner.
            if walls[..turn].iter().any(|w| way.dot(*w) < -1e-5) || way.dot(first) <= 0.0 {
                return;
            }
        }
    }
}

/// `now` on its way to `to`, by at most `most`.
fn towards(now: Vec3, to: Vec3, most: f32) -> Vec3 {
    let way = to - now;
    let far = way.length();
    if far <= most {
        to
    } else {
        now + way * (most / far)
    }
}

impl Physics {
    /// How something under a character moves in this tick, as a speed at a place.
    fn carries(&self, ground: r::ColliderHandle, at: Vec3, delta: f32) -> Vec3 {
        let handle = self.world.colliders.get(ground).and_then(|c| c.parent());
        let Some((handle, body)) = handle.and_then(|h| Some((h, self.world.bodies.get(h)?))) else {
            return Vec3::ZERO;
        };
        if body.is_dynamic() {
            return body.velocity_at_point(at);
        }
        // Where it will be is known, so nobody lags behind on a lift.
        let led = self.led.iter().find(|(led, _)| *led == handle);
        led.map_or(Vec3::ZERO, |(_, to)| {
            let there = to.transform_point(body.position().inverse_transform_point(at));
            (there - at) / delta
        })
    }

    /// Whether there is room above somebody who crouches.
    fn can_rise(
        &self,
        others: &Query<'_, '_, (), With<Character>>,
        body: r::RigidBodyHandle,
        collider: &r::Collider,
        low: f32,
    ) -> bool {
        let around = collider.compute_aabb();
        let half = around.half_extents();
        let radius = (half.x.max(half.z) - 0.02).max(1e-3);
        // Only from its head on, as it has the room below already.
        let from = around.center().with_y(around.maxs.y - radius - 0.02);
        let above = r::Capsule::new(Vec3::ZERO, Vec3::Y * low, radius);
        let filter = r::QueryFilter::new()
            .groups(collider.collision_groups())
            .exclude_sensors()
            .exclude_rigid_body(body);
        let pose = r::Pose::from_translation(from);
        let mut found = self.world.intersect_shape(pose, &above, filter);
        !found.any(|(_, c)| !others.contains(entity_of(c.user_data)))
    }

    /// Makes somebody small, or as tall as before. Tells how much lower the head is now.
    fn resize(&mut self, entity: Entity, part: f32) -> f32 {
        let Some(entry) = self.colliders.get_mut(&entity) else {
            return 0.0;
        };
        let Some(collider) = self.world.colliders.get_mut(entry.handle) else {
            return 0.0;
        };
        self.stirred = STIR;
        if let Some((shape, form)) = entry.tall.take() {
            collider.set_shape(shape);
            collider.set_position_wrt_parent(form);
            return 0.0;
        }
        let form = collider.position_wrt_parent().copied().unwrap_or_default();
        let around = collider.shape().compute_aabb(&form);
        let half = around.half_extents();
        let radius = half.x.max(half.z);
        let new = (half.y * part.clamp(0.1, 1.0)).max(radius);
        if new >= half.y - 1e-3 {
            return 0.0;
        }
        entry.tall = Some((collider.shared_shape().clone(), form));
        collider.set_shape(r::SharedShape::capsule_y((new - radius).max(1e-3), radius));
        let middle = around.center() - Vec3::Y * (half.y - new);
        collider.set_position_wrt_parent(r::Pose::from_translation(middle));
        (half.y - new) * 2.0
    }

    /// One tick of one character. Everything else stands still.
    fn stride(
        &self,
        others: &Query<'_, '_, (), With<Character>>,
        (entity, character, walk, footing): (Entity, &Character, &mut Walk, &mut Footing),
        (sector, transform): (Sector, &Transform),
        delta: f32,
    ) {
        footing.moves = None;
        footing.shoves = [None; 2];
        footing.bump = None;
        footing.changes = false;
        let ducks = std::mem::take(&mut walk.ducks);
        let (Some(body), Some(own)) = (self.bodies.get(&entity), self.colliders.get(&entity))
        else {
            return;
        };
        let Some(collider) = self.world.colliders.get(own.handle) else {
            return;
        };
        let local = transform.translation;
        let start = self.inside(Position { sector, local });
        if !start.is_finite() {
            return;
        }
        let kind = self.world.bodies.get(body.handle).map(|b| b.body_type());
        if kind != Some(RULED) {
            // It has just become a character.
            footing.moves = Some(start);
            return;
        }
        footing.changes = match &own.tall {
            None => ducks && character.crouch < 1.0,
            Some(_) => !ducks && self.can_rise(others, body.handle, collider, footing.low),
        };
        let wish = walk.velocity.with_y(0.0);
        let wish = if wish.is_finite() { wish } else { Vec3::ZERO };
        walk.asks = (walk.asks.min(character.grace.max(delta)) - delta).max(-1.0);
        let asks = walk.asks > -delta * 0.5;
        let (climbs, flung) = (walk.climbs.take(), walk.flung.take());
        let slips = std::mem::take(&mut walk.slips) || climbs.is_some();
        let is_led = climbs.is_some() || flung.is_some();

        let ground = footing.ground.map(|(_, handle)| handle);
        let ground = ground.filter(|g| self.world.colliders.contains(*g));
        let carried = ground.map_or(Vec3::ZERO, |g| self.carries(g, start, delta));
        let is_still = wish == Vec3::ZERO && footing.speed == Vec3::ZERO && carried == Vec3::ZERO;
        footing.rests = footing.rests.wrapping_add(1);
        let is_turn = (footing.rests + entity.index_u32()).is_multiple_of(REST);
        if ground.is_some() && is_still && !asks && !is_led && footing.rests > REST && !is_turn {
            return;
        }
        if !is_still {
            footing.rests = 0;
        }

        let turn = transform.rotation;
        let turn = if turn.is_finite() && turn.length_squared() > 1e-6 {
            turn.normalize()
        } else {
            Quat::IDENTITY
        };
        let form = collider.position_wrt_parent().copied().unwrap_or_default();
        let groups = collider.collision_groups();
        let filter = r::QueryFilter::new()
            .groups(groups)
            .exclude_sensors()
            .exclude_rigid_body(body.handle);
        let shape = collider.shape();
        let around = shape.compute_aabb(&(r::Pose::from_rotation(turn) * form));
        let mut feet = Feet {
            physics: self,
            post: Post::new(own.handle, &around),
            posts: [None; NEAR],
            near: [None; NEAR],
            facets: [None; FACETS],
            around,
            without: None,
            shape,
            turn,
            filter,
            steep: character.slope.clamp(0.0, 89.0).to_radians().cos(),
            leg: -around.mins.y,
            form,
            step: character.step.max(0.0),
            slips,
        };
        let thrown = flung.map_or(0.0, Vec3::length) + climbs.map_or(0.0, f32::abs);
        let fast = footing.speed.length().max(wish.length()).max(thrown) + carried.length();
        let reach = (fast + 1.0) * delta + 0.1;
        let up = reach + feet.step + footing.speed.y.abs().max(walk.jump).max(thrown) * delta;
        feet.gather(others, start, Vec3::new(reach, up, reach));
        let mut at = start;
        feet.escape(&mut at);

        let gravity = self.gravity.y * character.gravity;
        let mut speed = footing.speed;
        let was_down = ground.is_some();
        if was_down {
            footing.falls = 0.0;
            footing.carried = carried;
        } else {
            footing.falls += delta;
        }
        // Once in the air, it has the speed of what it stood on as its own.
        let leaves = |speed: &mut Vec3, footing: &mut Footing| {
            *speed += std::mem::take(&mut footing.carried);
        };
        let mut is_down = was_down;
        let can_jump = was_down || (footing.falls <= character.grace && speed.y <= 0.0);
        let jumps = asks && can_jump && gravity < 0.0;
        if jumps {
            leaves(&mut speed, footing);
            // As high as asked for, although time goes in steps.
            let rise = (-2.0 * gravity * walk.jump).sqrt() - gravity * delta * 0.5;
            speed.y = speed.y.max(0.0) + rise;
            walk.asks = -1.0;
            footing.falls = character.grace + delta;
            is_down = false;
        }
        if let Some(thrown) = flung {
            leaves(&mut speed, footing);
            speed = thrown - Vec3::Y * (gravity * delta * 0.5);
            footing.falls = character.grace + delta;
            is_down = false;
        }
        if climbs.is_some() {
            footing.carried = Vec3::ZERO;
            // From a ladder one can jump.
            footing.falls = 0.0;
            speed = wish;
            is_down = false;
        }
        let level = speed.with_y(0.0);
        let quick = if is_down {
            character.quickness
        } else {
            character.air
        };
        // Without a wish, it flies on.
        let level = if is_down || wish != Vec3::ZERO {
            towards(level, wish, quick.max(0.0) * delta)
        } else {
            level
        };
        let before = at;
        let mut shoves = [None; 2];
        let mut first = None;
        let steep = feet.steep;
        let mut shove = |bump: &Bump| {
            let world = &self.world;
            if first.is_none()
                && bump.normal.y < steep
                && let Some(other) = world.colliders.get(bump.handle)
            {
                let at = Position::new(self.origin, bump.at);
                let fast = -level.dot(bump.normal);
                first = Some((entity_of(other.user_data), at, bump.normal, fast.max(0.0)));
            }
            let handle = world.colliders.get(bump.handle).and_then(|c| c.parent());
            let Some((handle, body)) = handle.and_then(|h| Some((h, world.bodies.get(h)?))) else {
                return;
            };
            let way = -bump.normal.with_y(0.0).normalize_or_zero();
            let more = (level - body.velocity_at_point(bump.at)).dot(way);
            if body.is_dynamic()
                && more > 0.0
                && let Some(free) = shoves.iter_mut().find(|s| s.is_none())
            {
                let most = character.strength.max(0.0) * delta;
                *free = Some((handle, bump.at, way * (more * body.mass()).min(most)));
            }
        };
        let mut landed = None;
        if is_down {
            let normal = footing.normal;
            let mut way = level * delta;
            if normal.y >= feet.steep {
                way.y = -(normal.x * way.x + normal.z * way.z) / normal.y;
            }
            feet.slide(&mut at, way, true, &mut shove);
            // Down steps and slopes it stays on the ground.
            let found = feet.look(at, Vec3::NEG_Y, feet.step + 2.0 * SKIN);
            landed = found.and_then(|b| Some((b, feet.stand(at, &b)?)));
            let went = (at - before).with_y(0.0) / delta;
            speed = if went.length_squared() < level.length_squared() * 0.999 {
                went
            } else {
                level
            };
            if landed.is_none() {
                leaves(&mut speed, footing);
            }
        } else {
            let falls = (speed.y + gravity * delta).max(-FASTEST);
            speed = level.with_y(climbs.unwrap_or(falls));
            let mut is_met = false;
            feet.slide(&mut at, speed * delta, false, |bump| {
                is_met = true;
                shove(bump);
            });
            if is_met {
                let went = (at - before) / delta;
                // Its rise ends at a ceiling, and its fall gets slower on a steep slope.
                speed.y = went.y.clamp(speed.y.min(0.0), speed.y.max(0.0));
                speed = went.with_y(speed.y);
            }
            if speed.y <= 0.0 {
                let found = feet.look(at, Vec3::NEG_Y, 2.0 * SKIN);
                landed = found.and_then(|b| Some((b, feet.stand(at, &b)?)));
            }
        }
        if let Some((bump, normal)) = landed {
            at.y -= bump.free;
            speed.y = 0.0;
            if !was_down {
                // It lands on something that moves, and goes on over it as fast as before.
                speed -= self.carries(bump.handle, at, delta).with_y(0.0);
            }
            let entity = self
                .world
                .colliders
                .get(bump.handle)
                .map(|c| entity_of(c.user_data));
            footing.ground = entity.map(|e| (e, bump.handle));
            footing.normal = normal;
            footing.falls = 0.0;
        } else {
            footing.ground = None;
            footing.normal = Vec3::ZERO;
        }
        // Its ground, and all else, was still where it is before this tick.
        if carried != Vec3::ZERO && !jumps && !is_led {
            feet.without = ground;
            feet.slide(&mut at, carried * delta, false, |_| {});
        }
        footing.speed = speed;
        footing.shoves = shoves;
        footing.bump = first;
        // Smaller ways are only rounding.
        if at.is_finite() && at.distance_squared(start) > 1e-10 {
            footing.moves = Some(at);
        }
    }
}

type Walking = (
    Entity,
    &'static Character,
    &'static mut Walk,
    &'static mut Footing,
    &'static mut Sector,
    &'static mut Transform,
);

/// Lets all characters walk. They see each other where they were after the last tick.
pub(crate) fn walk(
    mut physics: ResMut<Physics>,
    mut all: Query<Walking>,
    others: Query<(), With<Character>>,
    time: Res<TickTime>,
) {
    let count = others.iter().len();
    let delta = time.delta.as_secs_f32();
    if count == 0 || delta <= 0.0 {
        return;
    }
    let seen = &*physics;
    type One<'a> = <Walking as astra_engine::ecs::query::QueryData>::Item<'a, 'a>;
    let one = |(entity, character, mut walk, mut footing, sector, transform): One<'_>| {
        // Nobody waits for changes of what is only for this module.
        let walk = walk.bypass_change_detection();
        let footing = footing.bypass_change_detection();
        let place = (*sector, &*transform);
        seen.stride(&others, (entity, character, walk, footing), place, delta);
    };
    if count < FEW {
        all.iter_mut().for_each(one);
    } else {
        all.par_iter_mut().for_each(one);
    }

    let physics = &mut *physics;
    let gravity = physics.gravity.y;
    for (entity, character, _, mut footing, mut sector, mut transform) in &mut all {
        if footing.changes {
            let low = physics.resize(entity, character.crouch);
            footing.low = low;
        }
        for (body, at, push) in footing.shoves.iter().flatten() {
            if let Some(body) = physics.world.bodies.get_mut(*body) {
                body.apply_impulse_at_point(*push, *at, true);
                physics.stirred = STIR;
            }
        }
        let Some(at) = footing.moves else { continue };
        let Some(entry) = physics.bodies.get_mut(&entity) else {
            continue;
        };
        let new = Position::new(physics.origin, at);
        sector.set_if_neq(new.sector);
        transform.translation = new.local;
        entry.place = (new.sector, *transform);
        // What it stands on feels its weight.
        let ground = footing
            .ground
            .and_then(|(_, g)| physics.world.colliders.get(g));
        let mass = entry.mass;
        let handle = entry.handle;
        if let Some(body) = ground.and_then(|g| g.parent())
            && let Some(body) = physics.world.bodies.get_mut(body)
            && body.is_dynamic()
        {
            let weight = Vec3::Y * gravity * mass * delta;
            body.apply_impulse_at_point(weight, at.with_y(body.translation().y), true);
        }
        if let Some(body) = physics.world.bodies.get_mut(handle)
            && body.body_type() != RULED
        {
            body.set_body_type(RULED, true);
        }
        let turn = r::Pose::from_parts(at, transform.rotation);
        physics.led.push((handle, turn));
        physics.stirred = STIR;
    }
}
