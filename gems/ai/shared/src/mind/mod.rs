//! What somebody or something does when, as a designer draws it: states inside of states, ways
//! between them, values, and tasks.
//!
//! A [`Behaviour`] is a file, which the editor shows as cards and arrows. The part "Behaviour"
//! of an object says which one it follows, and becomes a [`Brain`]. It is for characters, and as
//! good for doors, quests and the rounds of a match.
//!
//! What can be done and asked comes from gems and scripts, see [`TaskKind`], [`Fact`] and
//! [`AddMind`]. Scripts read and change what a behaviour knows with [`Minds`].
//!
//! # Order
//!
//! In each tick, a behaviour first goes along a way if it can. Ways that begin in every state are
//! asked first, then those of the outer states, and within each in the order of the file. Then
//! all states in which it is do their tasks, the outer ones first. Whatever happens in between
//! is seen in the next tick.

mod brain;
mod file;
mod kinds;
#[cfg(feature = "animation")]
mod moves;
mod part;
mod ready;
mod tasks;
#[cfg(test)]
mod tests;

use ae_gem_navigation::Calls;
use astra_engine::ecs::query::QueryState;
use astra_engine::prelude::*;
use astra_engine::script::{
    Crowd, Meeting, Meetings, Notes, Reactions, Scripts, Waits, note, tell,
};

pub use brain::{Brain, Entered, Kept, Minds, MindsOne, Shared, Step};
pub use file::{
    Begins, Behaviour, DEEPEST, Holds, MindError, Much, Own, Score, Set, State, Task, Test, Way,
    Whose,
};
pub use kinds::{Abilities, AddMind, Fact, Job, MOST_SETTINGS, Setting, Takes, TaskKind, Thing};
pub use part::{BEHAVIOUR, change_behaviour, load};
pub use ready::{INNER, Ready};
pub use tasks::Asked;

use crate::{Sense, Squad};
use brain::Mind;

/// The part of [`FixedUpdate`] in which behaviours go on. It comes after
/// [`Sense`] and before all scripts.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Think;

pub(crate) fn add(app: &mut App) {
    part::add(app);
    tasks::add(app);
    #[cfg(feature = "animation")]
    moves::add(app);
    app.add_scripting()
        .init_resource::<Shared>()
        .configure_sets(FixedUpdate, Think.after(Sense).before(Scripts))
        .add_systems(
            FixedUpdate,
            (part::wake, called, think).chain().in_set(Think),
        )
        .add_systems(FixedUpdate, touched.after(Reactions));
}

type Found = (
    Entity,
    &'static mut Brain,
    Option<&'static Squad>,
    &'static Sector,
    &'static Transform,
);

fn think(
    world: &mut World,
    found: &mut QueryState<Found, Without<Waits>>,
    mut crowd: Local<Crowd<Box<Mind>>>,
    mut alone: Local<Vec<Entity>>,
    mut new: Local<Vec<Entity>>,
) {
    let delta = world.resource::<TickTime>().delta.as_secs_f32();
    let mut shared = std::mem::take(&mut *world.resource_mut::<Shared>());
    shared.begin();
    for (entity, mut brain, squad, sector, transform) in found.iter_mut(world) {
        let brain = brain.bypass_change_detection();
        if !brain.plan.shared.is_empty() {
            shared.tell(brain, squad, delta);
        }
        if let Some(mind) = brain.mind.take() {
            crowd.add(entity, *sector, *transform, mind);
        }
    }
    let back = |world: &mut World, entity: Entity, mut mind: Box<Mind>| {
        if mind.waits {
            alone.push(entity);
        }
        if std::mem::take(&mut mind.is_new) {
            new.push(entity);
        }
        let squad = world.get::<Squad>(entity).cloned();
        let Some(mut brain) = world.get_mut::<Brain>(entity) else {
            return;
        };
        let brain = brain.bypass_change_detection();
        brain.mind = Some(mind);
        if !brain.plan.shared.is_empty() {
            shared.learn(brain, squad.as_ref());
        }
    };
    crowd.run(world, "a behaviour", |mind, me| mind.think(me), back);
    *world.resource_mut::<Shared>() = shared;
    for entity in alone.drain(..) {
        // It may be gone, as others who ran alone can do anything.
        let Some(mut brain) = world.get_mut::<Brain>(entity) else {
            continue;
        };
        let brain = brain.bypass_change_detection();
        let (plan, Some(mut mind)) = (std::sync::Arc::clone(&brain.plan), brain.mind.take()) else {
            continue;
        };
        mind.alone(&plan, &mut Me::of(world, entity));
        if let Some(mut brain) = world.get_mut::<Brain>(entity) {
            let brain = brain.bypass_change_detection();
            // Unless it has got another one in the meantime.
            if brain.mind.is_none() {
                brain.mind = Some(mind);
            }
        }
    }
    for entity in new.drain(..) {
        let entered = world.get::<Brain>(entity).and_then(Brain::entered);
        if let Some(entered) = entered {
            tell(world, Some(entity), entered);
        }
    }
}

/// Lets doors and lifts know that somebody waits for them.
fn called(calls: Option<Res<Calls>>, mut brains: Query<&mut Brain>) {
    for (object, wanted) in calls.iter().flat_map(|c| &c.0) {
        if let Ok(mut brain) = brains.get_mut(*object) {
            brain.fire_by("wanted", wanted.who);
        }
    }
}

/// Lets things know who touches them.
fn touched(meetings: Res<Meetings>, mut brains: Query<&mut Brain>) {
    for (object, meeting) in &meetings.0 {
        let (event, who) = match meeting {
            Meeting::Hit(hit) => ("touched", hit.other),
            Meeting::Entered(who) => ("touched", *who),
            Meeting::Left(who) | Meeting::Exited(who) => ("left", *who),
            Meeting::Broke => continue,
        };
        if let Ok(mut brain) = brains.get_mut(*object) {
            brain.fire_by(event, who);
        }
    }
}

/// Shows what somebody does, for whoever watches.
pub(crate) fn think_aloud(world: &World) {
    let Some(notes) = world.get_resource::<Notes>() else {
        return;
    };
    for who in notes.watched() {
        let Some(brain) = world.get::<Brain>(*who) else {
            continue;
        };
        let path = brain.path().join(" / ");
        let seconds = brain.state().map_or(0.0, |s| brain.seconds_in(s));
        note(world, *who, "state", format!("{path}, {seconds:.1} s"));
        note(world, *who, "does", brain.tasks().join(", "));
        let values = brain.values();
        if values.is_empty() {
            continue;
        }
        let values = values.iter().map(|(name, thing)| match thing {
            Thing::Nothing => format!("{name}: none"),
            Thing::Number(number) => format!("{name}: {number:.1}"),
            Thing::Place(_) => format!("{name}: a place"),
            Thing::Object(who) => {
                let object = world.get::<astra_engine::ecs::name::Name>(*who);
                format!("{name}: {}", object.map_or("somebody", |n| n.as_str()))
            }
        });
        let values: Vec<_> = values.collect();
        note(world, *who, "values", values.join(", "));
    }
}
