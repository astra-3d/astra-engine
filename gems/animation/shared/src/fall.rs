//! Bodies that fall, lie on the ground and get up again.

use std::sync::Arc;

use ae_gem_physics::{
    Body, Character, Collider, Joint, Layers, Link, Look, Physics, Shape, Velocity,
};
use astra_engine::prelude::*;
use astra_engine::scene::Child;

use crate::touch::{at_rest, set_turn, spot};
use crate::{Figure, Motions, Spot};

/// The bodies of those who fall are in this layer. They do not touch each other, which keeps
/// thighs from pushing hips away.
pub const FALLING: u32 = 1 << 30;

/// On a character that physics moves, limb by limb. Insert it to let somebody fall, and use
/// [`Falls::get_up`] to end it. It needs a [`Figure`], and a model that is built like a
/// [person](crate::Build::is_person).
#[derive(Component, Clone, Debug, Default)]
pub struct Falls {
    kick: Vec3,
    parts: Vec<Part>,
    /// Who carries the model through the world, and what it had for that.
    carrier: Option<(Entity, Option<Character>, Option<Collider>)>,
    /// Seconds since nothing moves any more.
    rests: f32,
    /// Where the hips, the chest and all others were when that began.
    lies: Vec<(Position, Quat)>,
    calm: Calm,
    gets_up: Option<f32>,
}

/// A body of physics that stands for a joint.
#[derive(Clone, Copy, Debug)]
struct Part {
    entity: Entity,
    joint: usize,
    /// From the joint to the body: its height is along the bone.
    align: Quat,
}

impl Falls {
    /// Falls as it goes, and gets some speed in m/s in addition, such as from a blow.
    pub fn new(kick: Vec3) -> Self {
        Self {
            kick: if kick.is_finite() { kick } else { Vec3::ZERO },
            ..Self::default()
        }
    }

    /// Whether it lies still.
    pub fn is_at_rest(&self) -> bool {
        self.rests > 0.4
    }

    /// Gets up, and is back in its movement after some seconds.
    pub fn get_up(&mut self, seconds: f32) {
        self.gets_up = Some(if seconds.is_finite() {
            seconds.clamp(0.0, 10.0)
        } else {
            0.5
        });
    }

    /// The bodies of physics that stand for its limbs. Push one of them to push the limb.
    pub fn bodies(&self) -> impl Iterator<Item = Entity> + '_ {
        self.parts.iter().map(|p| p.entity)
    }
}

/// How quickly the limbs lose speed while they fall, and how quickly they turn less.
const LOOSE: [f32; 2] = [0.1, 2.5];
/// The same when hardly anything moves any more.
const CALM: [f32; 2] = [2.0, 14.0];
/// The same for somebody who lies still. A hand that is caught under the body trembles otherwise.
const STILL: [f32; 2] = [8.0, 50.0];

/// Somebody whose limbs have come this far still moves: in metres, and in radians.
const MOVES: [f32; 2] = [0.02, 0.15];
/// How slow limbs have to be to fall asleep in physics, in m/s, while somebody falls, hardly
/// moves, and lies. A hand under the body trembles and a leg sinks for seconds otherwise.
const AWAKE: f32 = 0.05;
const DROWSY: f32 = 0.3;
const ASLEEP: f32 = 1.0;

/// How much still moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Calm {
    #[default]
    Falls,
    Rolls,
    Lies,
}

/// How a limb is made for physics. Lengths are in metres of the model.
struct Limb {
    joint: usize,
    /// On which other one of the list it hangs.
    on: Option<usize>,
    align: Quat,
    shape: Shape,
    middle: Vec3,
    mass: f32,
    /// Where it hangs, seen from the body.
    pivot: Vec3,
    link: Link,
    axis: Vec3,
    /// How much of a blow it gets.
    kick: f32,
}

/// The limbs of a person at rest. The parts of the body come from [`Build`](crate::Build), and
/// how thick they are from how tall it is.
fn limbs(motions: &Motions) -> Option<Vec<Limb>> {
    let build = &motions.build;
    let rest = |joint: usize| at_rest(motions, joint);
    let place = |joint: usize| rest(joint).translation;
    let (hips, head) = (build.hips?, build.head?);
    let ([Some(left_arm), Some(right_arm)], [Some(left_leg), Some(right_leg)]) =
        (build.arms, build.legs)
    else {
        return None;
    };
    let (first, chest) = (*build.spine.first()?, *build.spine.last()?);
    let tall = place(head).y / 1.55;
    if tall < 1e-3 {
        return None;
    }
    // Boxes stand as the model does.
    let trunk = |joint: usize, size: Vec3, middle: Vec3| {
        let align = rest(joint).rotation.inverse();
        (align, Shape::Box(size), middle - place(joint))
    };
    let wide = place(left_leg.upper).distance(place(right_leg.upper));
    let (from, to) = (place(first), place(build.neck.unwrap_or(head)));
    let high = (to.y - from.y).max(0.1 * tall);
    let across = place(left_arm.upper).distance(place(right_arm.upper));
    let size = Vec3::new(wide + 0.13 * tall, 0.18 * tall, 0.17 * tall);
    let (align, shape, middle) = trunk(hips, size, place(hips));
    let mut all = vec![Limb {
        joint: hips,
        on: None,
        align,
        shape,
        middle,
        mass: 12.0,
        pivot: Vec3::ZERO,
        link: Link::Fixed,
        axis: Vec3::Y,
        kick: 1.0,
    }];
    let size = Vec3::new((across * 0.8).max(0.15 * tall), high * 0.9, 0.18 * tall);
    let (align, shape, middle) = trunk(chest, size, (from + to) * 0.5);
    all.push(Limb {
        joint: chest,
        on: Some(0),
        align,
        shape,
        middle,
        mass: 26.0,
        pivot: from - place(chest),
        link: Link::Socket {
            swing: 40.0,
            twist: 30.0,
        },
        axis: Vec3::Y,
        kick: 1.3,
    });
    all.push(Limb {
        joint: head,
        on: Some(1),
        align: rest(head).rotation.inverse(),
        shape: Shape::Ball(0.1 * tall),
        middle: Vec3::Y * 0.09 * tall,
        mass: 5.0,
        pivot: Vec3::ZERO,
        link: Link::Socket {
            swing: 40.0,
            twist: 50.0,
        },
        axis: Vec3::Y,
        kick: 1.3,
    });
    let mut limb =
        |[joint, next]: [usize; 2], on, more: f32, thick: f32, mass, link, bends: Option<Vec3>| {
            let at = rest(joint);
            let way = place(next) - at.translation;
            let along = way.normalize_or(Vec3::NEG_Y);
            let within = at.rotation.inverse() * along;
            let align = Quat::from_rotation_arc(Vec3::Y, within);
            let length = way.length() + more * tall;
            let radius = thick * tall;
            // A knee turns around the axis that brings the bone to where it bends.
            let axis = bends.map_or(Vec3::Y, |to| {
                let axis = along.cross(to).normalize_or(Vec3::X);
                (at.rotation * align).inverse() * axis
            });
            all.push(Limb {
                joint,
                on: Some(on),
                align,
                shape: Shape::Capsule {
                    radius,
                    height: length.max(radius * 2.0),
                },
                middle: Vec3::Y * length * 0.5,
                mass,
                pivot: Vec3::ZERO,
                link,
                axis,
                kick: if bends.is_some() { 0.6 } else { 0.8 },
            });
            all.len() - 1
        };
    let hinge = |most: f32| Link::Hinge {
        range: Some([0.0, most]),
        motor: None,
    };
    for arm in [left_arm, right_arm] {
        let link = Link::Socket {
            swing: 85.0,
            twist: 45.0,
        };
        let upper = limb([arm.upper, arm.lower], 1, 0.0, 0.045, 2.5, link, None);
        let bends = Some(Vec3::NEG_Z);
        limb(
            [arm.lower, arm.end],
            upper,
            0.1,
            0.04,
            1.8,
            hinge(140.0),
            bends,
        );
    }
    for leg in [left_leg, right_leg] {
        let link = Link::Socket {
            swing: 65.0,
            twist: 20.0,
        };
        let upper = limb([leg.upper, leg.lower], 0, 0.0, 0.07, 9.0, link, None);
        let bends = Some(Vec3::Z);
        limb(
            [leg.lower, leg.end],
            upper,
            0.04,
            0.05,
            4.5,
            hinge(140.0),
            bends,
        );
    }
    Some(all)
}

fn begin(world: &mut World, entity: Entity, kick: Vec3) -> Option<Vec<Part>> {
    let figure = world.get::<Figure>(entity)?;
    let motions = Arc::clone(figure.plan().motions());
    let limbs = limbs(&motions)?;
    let [before, now] = figure.poses().map(<[Spot]>::to_vec);
    let speed = figure.velocity();
    let tick = world.resource::<TickTime>().delta.as_secs_f32().max(1e-4);
    let (sector, transform) = (
        *world.get::<Sector>(entity)?,
        *world.get::<Transform>(entity)?,
    );
    let size = transform.scale.y.abs();
    let mut parts: Vec<Part> = Vec::with_capacity(limbs.len());
    for limb in &limbs {
        let at = spot(&now, &motions, limb.joint);
        let was = spot(&before, &motions, limb.joint);
        let swings = (at.translation - was.translation) / tick;
        let swings = swings.clamp_length_max(8.0);
        let place = Position::new(sector, transform.translation)
            + transform.rotation * (at.translation * transform.scale);
        let turn = (transform.rotation * at.rotation * limb.align).normalize();
        let scale = |v: f32| v * size;
        let shape = match limb.shape {
            Shape::Box(sides) => Shape::Box(sides * size),
            Shape::Capsule { radius, height } => Shape::Capsule {
                radius: scale(radius),
                height: scale(height),
            },
            _ => Shape::Ball(0.1 * size),
        };
        let body = Body {
            mass: limb.mass * size.powi(3),
            // Muscles and skin do not swing for long.
            drag: LOOSE[0],
            spin_drag: LOOSE[1],
            ..Body::default()
        };
        let collider = Collider {
            middle: limb.middle * size,
            friction: 0.8,
            layers: Layers {
                own: FALLING,
                meets: !FALLING,
            },
            ..Collider::new(shape)
        };
        let velocity = Velocity {
            linear: speed + transform.rotation * (swings * transform.scale) + kick * limb.kick,
            angular: Vec3::ZERO,
        };
        let mut own = Transform::at(place.local);
        own.rotation = turn;
        let part = world.spawn((body, collider, velocity, own));
        let part = part.id();
        world.entity_mut(part).insert(place.sector);
        if let Some(on) = limb.on {
            let rest = |limb: &Limb| at_rest(&motions, limb.joint).rotation * limb.align;
            let joint = Joint {
                rest: Some((rest(&limbs[on]).inverse() * rest(limb)).normalize()),
                ..Joint::new(Some(parts[on].entity), limb.link)
                    .at(limb.pivot * size)
                    .around(limb.axis)
            };
            world.entity_mut(part).insert(joint);
        }
        parts.push(Part {
            entity: part,
            joint: limb.joint,
            align: limb.align,
        });
    }
    Some(parts)
}

/// The one above the model that walks for it, or the model itself.
fn carrier(world: &World, entity: Entity) -> Entity {
    let mut at = entity;
    loop {
        if world.get::<Character>(at).is_some() {
            return at;
        }
        match world.get::<Child>(at) {
            Some(child) => at = child.parent(),
            None => return entity,
        }
    }
}

/// The pose that the bodies have now, and where the hips are.
fn read(world: &World, entity: Entity, parts: &[Part], pose: &mut [Spot]) -> Option<Position> {
    let motions = world.get::<Figure>(entity)?.plan().motions();
    let transform = world.get::<Transform>(entity)?;
    let here = Position::new(*world.get::<Sector>(entity)?, transform.translation);
    let back = transform.rotation.inverse();
    let mut hips = None;
    for (i, part) in parts.iter().enumerate() {
        let own = world.get::<Transform>(part.entity)?;
        let turn = back * own.rotation * part.align.inverse();
        if i == 0 {
            let place = Position::new(*world.get::<Sector>(part.entity)?, own.translation);
            hips = Some(place);
            let at = back * (place - here) / transform.scale;
            let above = motions.joints[part.joint].parent;
            let above = above.map_or(Spot::IDENTITY, |a| spot(pose, motions, a));
            pose[part.joint].translation =
                above.rotation.inverse() * (at - above.translation) / above.scale.max(1e-6);
        }
        if i == 1 {
            // The back bends evenly between hips and chest.
            let spine = &motions.build.spine;
            let from = spot(pose, motions, parts[0].joint).rotation;
            let start = at_rest(motions, parts[0].joint).rotation;
            let end = at_rest(motions, part.joint).rotation;
            let bend = (turn * end.inverse()) * (from * start.inverse()).inverse();
            let bend = if bend.w < 0.0 { -bend } else { bend };
            for (k, &joint) in spine.iter().enumerate() {
                let share = (k + 1) as f32 / spine.len() as f32;
                let rest = at_rest(motions, joint).rotation;
                let own = Quat::IDENTITY.slerp(bend, share) * from * start.inverse() * rest;
                set_turn(pose, motions, joint, own);
            }
        }
        set_turn(pose, motions, part.joint, turn);
    }
    hips
}

/// Moves the one who carries the model to where its body lies. Otherwise cameras and rules
/// would look at the place where it fell.
fn come_along(world: &mut World, entity: Entity, carrier: Entity, hips: Position) {
    let (Some(transform), Some(&sector)) = (
        world.get::<Transform>(entity).copied(),
        world.get::<Sector>(entity),
    ) else {
        return;
    };
    let ground = world.get_resource::<Physics>().and_then(|physics| {
        let look = Look {
            only_still: true,
            ..Look::default()
        };
        physics.ray(hips, Vec3::NEG_Y, 3.0, &look)
    });
    let to = ground.map_or(hips + Vec3::NEG_Y * transform.scale.y.abs(), |hit| {
        hit.place
    });
    let way = to - Position::new(sector, transform.translation);
    // Hips that tremble on the ground do not shake a camera.
    if way.length() < 0.004 {
        return;
    }
    // A model inside of a carrier follows it by itself in the next tick.
    if let Some(mut transform) = world.get_mut::<Transform>(carrier) {
        transform.translation += way;
    }
}

/// Lets those fall who have begun, and gives all of them the pose that physics has found.
pub(crate) fn fall(
    world: &mut World,
    falling: &mut QueryState<Entity, With<Falls>>,
    mut all: Local<Vec<Entity>>,
    mut pose: Local<Vec<Spot>>,
) {
    all.clear();
    all.extend(falling.iter(world));
    let tick = world.resource::<TickTime>().delta.as_secs_f32();
    for &entity in all.iter() {
        let Some(mut falls) = world
            .get_mut::<Falls>(entity)
            .map(|mut f| std::mem::take(&mut *f))
        else {
            continue;
        };
        if falls.parts.is_empty() {
            let parts = begin(world, entity, falls.kick);
            let Some(parts) = parts else {
                log::warn!(%entity, "only a model that is built like a person can fall");
                world.entity_mut(entity).remove::<Falls>();
                continue;
            };
            falls.parts = parts;
            let carrier = carrier(world, entity);
            let mut own = world.entity_mut(carrier);
            // It must not stand in its own way.
            falls.carrier = Some((carrier, own.take::<Character>(), own.take::<Collider>()));
        }
        if let Some(figure) = world.get::<Figure>(entity) {
            pose.clear();
            pose.extend_from_slice(figure.poses()[0]);
        }
        let hips = read(world, entity, &falls.parts, &mut pose);
        let gets_up = falls.gets_up;
        if (falls.rests <= 1.0 || gets_up.is_some())
            && let Some(mut figure) = world.get_mut::<Figure>(entity)
        {
            figure.lie(&pose, gets_up);
        }
        let Some((hips, _)) = hips.zip(Some(()).filter(|()| gets_up.is_none())) else {
            stand(world, falls);
            world.entity_mut(entity).remove::<Falls>();
            continue;
        };
        let speeds = falls
            .parts
            .iter()
            .filter_map(|p| world.get::<Velocity>(p.entity));
        let most = speeds.fold(0.0, |most, v| v.linear.length().max(most));
        // How fast a limb is says little about who lies: one that is caught trembles on the spot.
        // So it counts how far they have come.
        let places = falls.parts.iter().filter_map(|p| {
            let own = world.get::<Transform>(p.entity)?;
            let sector = *world.get::<Sector>(p.entity)?;
            Some((Position::new(sector, own.translation), own.rotation))
        });
        let places: Vec<_> = places.collect();
        let [far, turned] = MOVES;
        let is_same = places.len() == falls.lies.len()
            && std::iter::zip(&places, &falls.lies)
                .all(|(a, b)| (a.0 - b.0).length() < far && a.1.angle_between(b.1) < turned);
        if is_same {
            falls.rests += tick;
        } else {
            falls.rests = 0.0;
            falls.lies = places;
        }
        // Real bodies come to rest. These would go on to roll a little for a long time.
        let calm = if falls.is_at_rest() {
            Calm::Lies
        } else if most < 0.7 {
            Calm::Rolls
        } else {
            Calm::Falls
        };
        if calm != falls.calm {
            falls.calm = calm;
            let ([drag, spin_drag], sleeps_below) = match calm {
                Calm::Falls => (LOOSE, AWAKE),
                Calm::Rolls => (CALM, DROWSY),
                Calm::Lies => (STILL, ASLEEP),
            };
            for part in &falls.parts {
                if let Some(mut body) = world.get_mut::<Body>(part.entity) {
                    (body.drag, body.spin_drag) = (drag, spin_drag);
                    body.sleeps_below = sleeps_below;
                }
            }
        }
        // Who has been lying for a moment is shown as before, without that trembling.
        let is_shown = falls.rests > 1.0;
        if let Some((carrier, ..)) = falls.carrier.as_ref().filter(|_| !is_shown) {
            let carrier = *carrier;
            come_along(world, entity, carrier, hips);
            // The pose is seen from the model, which is somewhere else now.
            if read(world, entity, &falls.parts, &mut pose).is_some()
                && let Some(mut figure) = world.get_mut::<Figure>(entity)
            {
                figure.lie(&pose, None);
            }
        }
        if let Some(mut own) = world.get_mut::<Falls>(entity) {
            *own = falls;
        }
    }
}

/// Takes the bodies away, and lets the character walk again.
fn stand(world: &mut World, falls: Falls) {
    for part in falls.parts {
        world.despawn(part.entity);
    }
    if let Some((entity, character, collider)) = falls.carrier
        && let Ok(mut entity) = world.get_entity_mut(entity)
    {
        // Somebody may have given it new ones in the meantime.
        if let Some(collider) = collider.filter(|_| !entity.contains::<Collider>()) {
            entity.insert(collider);
        }
        if let Some(character) = character.filter(|_| !entity.contains::<Character>()) {
            entity.insert(character);
        }
    }
}

/// Nothing stays behind when somebody goes who falls.
pub(crate) fn clear(gone: On<Remove<Falls>>, all: Query<&Falls>, mut commands: Commands) {
    if let Ok(falls) = all.get(gone.entity) {
        for part in &falls.parts {
            if let Ok(mut part) = commands.get_entity(part.entity) {
                part.try_despawn();
            }
        }
    }
}
