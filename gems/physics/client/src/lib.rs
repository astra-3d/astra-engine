//! Bodies and colliders of [`ae_gem_physics`] in scenes, in the editor and in scripts.
//!
//! # Owns
//!
//! - The parts `Body`, `Collider`, `Character` and `Joint`, so that a scene can have them. New
//!   shapes get a collider by themselves.
//! - A collider or a joint belongs to the body of the nearest object above it that has one.
//! - Scripts are told when their object touches another one, and [`Physical`] gives them speed,
//!   pushes and rays.
//! - Bodies are drawn between ticks, so that they move smoothly.
//!
//! ```
//! use ae_gem_physics_client::{Physical, PhysicsClientGem};
//! use astra_engine_client::prelude::*;
//!
//! script! {
//!     /// Jumps, and dies in lava.
//!     pub struct Hero {
//!         #[unit("m")]
//!         jump: f32 = 1.2,
//!     }
//! }
//!
//! impl Script for Hero {
//!     fn update(&mut self, me: &mut Me) {
//!         let ahead = f32::from(u8::from(me.key(KeyCode::KeyW)));
//!         me.go(Vec3::NEG_Z * ahead * 4.0);
//!         if me.key_pressed(KeyCode::Space) {
//!             me.jump(self.jump);
//!         }
//!     }
//!
//!     fn on_trigger_enter(&mut self, me: &mut Me, other: Entity) {
//!         if me.other(other).name() == "Lava" {
//!             me.destroy();
//!         }
//!     }
//! }
//!
//! let mut app = App::new();
//! app.add_gem(PhysicsClientGem).add_script::<Hero>();
//! ```
//!
//! A game for one player is best with 60 ticks in a second
//! ([`App::set_tick_rate`]), because keys then reach bodies sooner.
//!
//! # Network
//!
//! Nothing. See [`ae_gem_physics`].

mod joints;
mod outline;
mod parts;
mod physical;
#[cfg(test)]
mod tests;

pub use ae_gem_physics::*;
use astra_engine_client::math::{Affine3A, Quat};
use astra_engine_client::prelude::*;
use astra_engine_client::scene::{Child, Follow, Loose};
use astra_engine_client::script::{Meeting, Meetings, Reactions, Scripts};

pub use joints::JOINT;
pub use parts::{BODY, CHARACTER, COLLIDER};
pub use physical::{Physical, PhysicalOne};

/// [`PhysicsGem`], with everything that scenes, the editor and scripts need. It takes its place.
#[derive(Clone, Copy, Debug, Default)]
pub struct PhysicsClientGem;

impl Gem for PhysicsClientGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        PhysicsGem.build(app);
        parts::add(app);
        joints::add(app);
        app.init_resource::<Meetings>()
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
            .add_systems(FixedUpdate, tell.after(Simulate).before(Reactions));
    }
}

/// What scenes say becomes what physics needs.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
struct Prepare;

type Parts = (
    Or<(With<Collider>, With<Joint>)>,
    Without<Body>,
    Or<(With<Child>, With<PartOf>)>,
);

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
            Some(found) => commands.entity(entity).insert(found),
            None => commands.entity(entity).remove::<PartOf>(),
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

/// Passes touches on to scripts, on the object with the collider and on that with the body.
fn tell(physics: Res<Physics>, parts: Query<&PartOf>, mut meetings: ResMut<Meetings>) {
    if physics.touches().is_empty() && meetings.0.is_empty() {
        return;
    }
    meetings.0.clear();
    let whole = |entity| parts.get(entity).map_or(entity, |part| part.body);
    for touch in physics.touches() {
        let [a, b] = touch.entities;
        for (own, part, normal) in [(a, b, touch.normal), (b, a, -touch.normal)] {
            let other = whole(part);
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
            if whole(own) != own {
                meetings.0.push((whole(own), meeting));
            }
        }
    }
}

/// The code in the manual has to work.
#[cfg(doctest)]
mod manual {
    #[doc = include_str!("../../../../docs/manual/scripts.md")]
    struct Scripts;
    #[doc = include_str!("../../../../docs/manual/physics.md")]
    struct Physics;
}
