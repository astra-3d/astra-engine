//! Movements that somebody else gives the time for, such as a film.

use std::sync::Arc;

use astra_engine::prelude::*;

use crate::part::{find, wake};
use crate::{Animator, Face, Figure, Gait, Play, seconds};

/// What somebody does at a moment, see [`perform`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Performance<'a> {
    /// The name of the movement.
    pub motion: &'a str,
    /// How many seconds ago it began.
    pub at: f32,
    /// How fast it is.
    pub speed: f32,
    /// It takes so many seconds to go over to it.
    pub fade: f32,
    /// It begins again at its end.
    pub repeats: bool,
}

/// What it did before, for [`leave`].
#[derive(Component, Clone, Copy, Debug)]
struct Performs {
    motion: usize,
    /// The movement, how fast it was, and when it began.
    usual: (usize, f32, f64),
    gait: Option<Gait>,
}

/// It goes back so many seconds before a movement ends, so that nobody freezes there.
const BACK: f32 = 0.2;

/// Lets an entity do a movement at exactly this time of it. Call it in each tick before
/// [`Animate`](crate::Animate), and [`leave`] afterwards. A movement that does not repeat is left
/// at its end by itself. False if there is no such movement.
pub fn perform(world: &mut World, entity: Entity, does: Performance<'_>) -> bool {
    if !wake(world, entity) {
        return false;
    }
    let motions = world
        .get::<Animator>(entity)
        .map(|a| Arc::clone(a.motions()));
    let Some(motions) = motions else {
        return false;
    };
    let Some(motion) = find(world, entity, &motions, does.motion) else {
        return false;
    };
    let speed = if does.speed.is_finite() && does.speed > 1e-3 {
        does.speed
    } else {
        1.0
    };
    let length = motions.all[motion].length / speed;
    if !does.repeats && does.at >= (length - BACK).max(0.0) {
        leave(world, entity, BACK);
        return true;
    }
    let time = world.resource::<TickTime>();
    let (now, tick) = (seconds(time), time.delta.as_secs_f32());
    let known = world.get::<Performs>(entity).copied();
    let is_new = known.is_none_or(|k| k.motion != motion);
    // The same movement once more.
    let is_again = |late: f64| late > 0.25 && does.fade > 0.0;
    let before = world.get::<Animator>(entity);
    let before = before.map(|a| (a.motion(), a.speed(), a.start()));
    let has_graph = |f: &Figure| !f.plan().is_empty();
    if world.get::<Figure>(entity).is_some_and(has_graph) {
        if let Some(mut figure) = world.get_mut::<Figure>(entity) {
            if is_new || !figure.does(motion) {
                figure.play(Play {
                    motion,
                    joint: "",
                    speed,
                    fade: does.fade,
                    is_once: false,
                    travels: false,
                    ..Play::default()
                });
            }
            figure.set_speed(speed);
            figure.put_at(does.at, tick);
        }
    } else if let Some(mut animator) = world.get_mut::<Animator>(entity) {
        let start = now - f64::from(does.at);
        // Who does it in time already has nothing to tell.
        let late = (animator.start() - start).abs();
        let is_late = late > 0.002;
        if !is_new && is_again(late) {
            animator.begin(motion, now, speed, does.fade);
            animator.begin_at(start);
        } else if is_new || animator.speed() != speed || is_late {
            animator.repeat(motion, now, speed, does.fade);
            animator.begin_at(start);
        }
    }
    if is_new {
        let gait = known.map_or_else(|| world.get::<Gait>(entity).copied(), |k| k.gait);
        let usual = known.map(|k| k.usual);
        let usual = usual.or(before).unwrap_or((motion, 1.0, now));
        world.entity_mut(entity).remove::<Gait>().insert(Performs {
            motion,
            usual,
            gait,
        });
    }
    true
}

/// Lets an entity go back to what it did before [`perform`], in some seconds.
pub fn leave(world: &mut World, entity: Entity, fade: f32) {
    let Ok(mut own) = world.get_entity_mut(entity) else {
        return;
    };
    let Some(performs) = own.take::<Performs>() else {
        return;
    };
    let now = own.world().get_resource::<TickTime>().map_or(0.0, seconds);
    if let Some(gait) = performs.gait {
        own.insert(gait);
    }
    let figure = own.get_mut::<Figure>();
    if let Some(mut figure) = figure.filter(|f| !f.plan().is_empty()) {
        figure.stop();
    } else if let Some(mut animator) = own.get_mut::<Animator>() {
        let (motion, speed, start) = performs.usual;
        animator.repeat(motion, now, speed, fade);
        animator.begin_at(start);
    }
}

/// Lets only the face do a movement, whatever the body does, like [`perform`]. False if the model
/// has no shapes, or no such movement.
pub fn perform_face(world: &mut World, entity: Entity, does: Performance<'_>) -> bool {
    if !wake(world, entity) {
        return false;
    }
    let motions = world.get::<Face>(entity).map(|f| Arc::clone(f.motions()));
    let Some(motions) = motions else {
        return false;
    };
    let Some(motion) = find(world, entity, &motions, does.motion) else {
        return false;
    };
    let motion = &motions.all[motion];
    let part = does.at.max(0.0) * does.speed.max(1e-3) / motion.length.max(1e-3);
    let part = if does.repeats {
        part.fract()
    } else {
        part.min(1.0)
    };
    if let Some(mut face) = world.get_mut::<Face>(entity) {
        for (shape, curve) in &motion.shapes {
            face.put(*shape, curve.at(part), (does.fade - does.at).max(0.0));
        }
    }
    true
}

/// Gives the shapes of a movement back that only the face did, in some seconds.
pub fn leave_face(world: &mut World, entity: Entity, motion: &str, fade: f32) {
    if let Some(mut face) = world.get_mut::<Face>(entity) {
        let motions = Arc::clone(face.motions());
        let motion = motions.find(motion).map(|m| &motions.all[m]);
        for (shape, _) in motion.iter().flat_map(|m| &m.shapes) {
            face.free(&motions.shapes[*shape], fade);
        }
    }
}
