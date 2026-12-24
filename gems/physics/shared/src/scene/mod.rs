//! Bodies and colliders in scenes, in the editor and in scripts.

mod cast;
mod joints;
mod outline;
mod parts;
mod physical;
#[cfg(test)]
mod tests;

use astra_engine::math::{Affine3A, Quat};
use astra_engine::prelude::*;
use astra_engine::scene::{Child, Follow, Loose};
use astra_engine::script::{
    Answers, Bumps, Meeting, Meetings, Pointed, Reactions, Scripts, Touching, pointer_ray,
};

use crate::{Body, Character, Collider, Footing, Joint, Look, Moves, PartOf, Physics, Simulate};

pub use cast::{Cast, Casts};
pub use joints::JOINT;
pub use parts::{BODY, CHARACTER, COLLIDER};
pub use physical::{Physical, PhysicalOne};

pub(crate) fn add(app: &mut App) {
    parts::add(app);
    joints::add(app);
    app.init_resource::<Meetings>()
        .init_resource::<Touching>()
        .init_resource::<Bumps>()
        .init_resource::<Pointed>()
        .add_systems(Update, point.before(Answers))
        .configure_sets(
            FixedUpdate,
            (Scripts, Prepare, Simulate, Follow, Reactions).chain(),
        )
        .add_systems(
            FixedUpdate,
            (parts::fit, joints::fasten, settle, attach)
                .chain()
                .in_set(Prepare),
        )
        .add_systems(
            FixedUpdate,
            (tell, tell_bumps).after(Simulate).before(Reactions),
        );
}

/// What scenes say becomes what physics needs.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
struct Prepare;

type Parts = (
    Or<(With<Collider>, With<Joint>)>,
    Without<Body>,
    Or<(With<Child>, With<Attached>)>,
);

/// On an entity whose [`PartOf`] comes from the object that it is inside of, and not from a game.
#[derive(Component)]
struct Attached;

/// Finds the body to which each collider and each joint belongs.
fn attach(
    colliders: Query<(Entity, Option<&PartOf>), Parts>,
    children: Query<&Child>,
    bodies: Query<&Transform, With<Body>>,
    mut commands: Commands,
) {
    for (entity, now) in &colliders {
        let (mut at, mut way) = (entity, Affine3A::IDENTITY);
        let found = loop {
            let Ok(child) = children.get(at) else {
                break None;
            };
            way = child.local() * way;
            at = child.parent();
            if let Ok(body) = bodies.get(at) {
                let (_, turn, place) =
                    (Affine3A::from_scale(body.scale) * way).to_scale_rotation_translation();
                break Some(PartOf {
                    body: at,
                    place,
                    turn: Quat::from_array(turn.to_array()).normalize(),
                });
            }
        };
        let is_same = match (now, &found) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                let is_near = a.place.distance(b.place) < 1e-4;
                a.body == b.body && is_near && a.turn.dot(b.turn).abs() > 1.0 - 1e-6
            }
            _ => false,
        };
        if is_same {
            continue;
        }
        match found {
            Some(found) => commands.entity(entity).insert((found, Attached)),
            None => commands.entity(entity).remove::<(PartOf, Attached)>(),
        };
    }
}

type Settling = (
    Entity,
    &'static Body,
    Has<Character>,
    Has<Smooth>,
    Has<Loose>,
);

/// Bodies are drawn between ticks, and free ones do not follow the object above them.
fn settle(
    new: Query<Settling, Changed<Body>>,
    mut gone: RemovedComponents<Body>,
    mut commands: Commands,
) {
    for entity in gone.read() {
        if let Ok(mut entity) = commands.get_entity(entity) {
            entity.remove::<Loose>();
        }
    }
    for (entity, body, walks, is_smooth, is_loose) in &new {
        let mut entity = commands.entity(entity);
        if !is_smooth {
            entity.insert(Smooth::default());
        }
        match (walks || body.moves == Moves::Freely, is_loose) {
            (true, false) => _ = entity.insert(Loose),
            (false, true) => _ = entity.remove::<Loose>(),
            _ => {}
        }
    }
}

/// Passes on what characters walk against.
fn tell_bumps(all: Query<(Entity, &Footing)>, parts: Query<&PartOf>, mut bumps: ResMut<Bumps>) {
    let bumps = &mut bumps.bypass_change_detection().0;
    bumps.clear();
    bumps.extend(all.iter().filter_map(|(entity, footing)| {
        let (part, place, normal, speed) = footing.bump()?;
        let hit = Collision {
            other: parts.get(part).map_or(part, |p| p.body),
            part,
            place,
            normal,
            speed,
        };
        Some((entity, hit))
    }));
}

/// Finds what is under the pointer, for scripts that want to know about the mouse.
fn point(world: &mut World) {
    /// In metres from the camera.
    const REACH: f32 = 10_000.0;
    let ray = pointer_ray(world);
    let physics = world.get_resource::<Physics>();
    let hit = ray
        .zip(physics)
        .and_then(|((from, way), physics)| physics.ray(from, way, REACH, &Look::default()));
    let now = Pointed(hit.map(|h| h.entity));
    world.resource_mut::<Pointed>().set_if_neq(now);
}

/// Passes touches on to scripts, on the object with the collider and on that with the body.
fn tell(
    physics: Res<Physics>,
    parts: Query<&PartOf>,
    mut meetings: ResMut<Meetings>,
    mut touching: ResMut<Touching>,
) {
    touching.go_on();
    let is_quiet = physics.touches().is_empty() && physics.broken().is_empty();
    if is_quiet && meetings.0.is_empty() {
        return;
    }
    meetings.0.clear();
    let whole = |entity| parts.get(entity).map_or(entity, |part| part.body);
    for &entity in physics.broken() {
        meetings.0.push((entity, Meeting::Broke));
        if whole(entity) != entity {
            meetings.0.push((whole(entity), Meeting::Broke));
        }
    }
    for touch in physics.touches() {
        let [a, b] = touch.entities;
        let wholes = [whole(a), whole(b)];
        let wholes = if touch.begins {
            touching.begin(touch.entities, wholes, touch.is_trigger);
            wholes
        } else {
            // One that is gone does not know any more what it was a part of.
            touching.end(touch.entities).unwrap_or(wholes)
        };
        let [x, y] = wholes;
        for (own, own_whole, part, other, normal) in
            [(a, x, b, y, touch.normal), (b, y, a, x, -touch.normal)]
        {
            let meeting = match (touch.is_trigger, touch.begins) {
                (true, true) => Meeting::Entered(other),
                (true, false) => Meeting::Exited(other),
                (false, false) => Meeting::Left(other),
                (false, true) => Meeting::Hit(Collision {
                    other,
                    part,
                    place: touch.place.unwrap_or_default(),
                    normal,
                    speed: touch.speed,
                }),
            };
            meetings.0.push((own, meeting));
            if own_whole != own {
                meetings.0.push((own_whole, meeting));
            }
        }
    }
}
