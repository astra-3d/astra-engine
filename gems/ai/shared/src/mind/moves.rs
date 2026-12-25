//! Tasks for the gem for animations: movements, and values of their graphs.

use ae_gem_animation::{Act, Animated, Animator};
use astra_engine::prelude::*;
use astra_engine::scene::Inside;

use super::kinds::{AddMind, Job, Setting, Takes, TaskKind};
use crate::Does;

const MOVE: &str = "Movements";
/// How long it waits for a model that is not there yet, in seconds.
const LOADS: f32 = 2.0;

/// The object that has the model: itself, or the first one inside of it.
fn body(world: &World, who: Entity) -> Option<Entity> {
    let mut next = vec![who];
    while let Some(entity) = next.pop() {
        if world.get::<Animator>(entity).is_some() {
            return Some(entity);
        }
        let inside = world.get::<Inside>(entity);
        let first = next.len();
        next.extend(inside.into_iter().flat_map(Inside::iter));
        next[first..].reverse();
    }
    None
}

fn on_body<R>(me: &mut Me<'_>, act: impl FnOnce(&mut Me<'_>) -> R) -> Option<R> {
    let body = body(me.peek(), me.entity())?;
    Some(act(&mut Me::of(me.world(), body)))
}

/// Does a movement again and again.
pub(crate) fn begin(me: &mut Me<'_>, movement: &str) {
    on_body(me, |me| me.animate(movement));
}

/// Ends a movement, unless it already does something else.
pub(crate) fn end(me: &mut Me<'_>, movement: &str) {
    on_body(me, |me| {
        if me.is_animating(movement) {
            me.walk_again();
        }
    });
}

/// Whether its model is not there yet.
fn waits(me: &One<'_>, job: &Job<'_>) -> bool {
    job.seconds() < LOADS && body(me.peek(), me.entity()).is_none()
}

pub(crate) fn add(app: &mut App) {
    app.add_task(
        TaskKind::alone(
            "animate",
            "Does a movement of its model, such as Wave.",
            const {
                &[
                    Setting::new(
                        "movement",
                        "Movement",
                        "Its name in the file of the model.",
                        Takes::Text("Wave"),
                    ),
                    Setting::new(
                        "once",
                        "Once",
                        "The task is over with it. Otherwise it goes on until the state ends.",
                        Takes::Switch(true),
                    ),
                ]
            },
            |me, job| {
                let (movement, is_once) = (job.text("movement").to_owned(), job.is_on("once"));
                let has_time = job.seconds() < LOADS;
                let has_begun = job.memo::<bool>();
                let does = on_body(me, |me| {
                    if !*has_begun {
                        let act = if is_once {
                            Act::once(&*movement)
                        } else {
                            Act::new(&*movement)
                        };
                        *has_begun = me.animate(act);
                        // Its model may still load.
                        let goes = *has_begun || has_time;
                        return if goes { Does::Busy } else { Does::Failed };
                    }
                    let is_over = is_once && !me.is_animating(&movement);
                    if is_over { Does::Done } else { Does::Busy }
                });
                does.unwrap_or(Does::Failed)
            },
        )
        .on_leave(|me, job| {
            let movement = job.text("movement").to_owned();
            me.later(move |me| end(me, &movement));
        })
        .in_group(MOVE),
    )
    .add_task(
        TaskKind::new(
            "set animation",
            "Sets a value of the graph of its movements, such as how much it is afraid.",
            const {
                &[
                    Setting::new("name", "Name", "A value of the graph.", Takes::Text("fear")),
                    Setting::number("to", "To", "", 1.0, (-1e9, 1e9), ""),
                    Setting::new(
                        "follows",
                        "Follows",
                        "Sets it again whenever the number changes, as long as the state lasts.",
                        Takes::Switch(false),
                    ),
                ]
            },
            |me, job| {
                let to = job.number("to");
                if waits(me, job) {
                    return Does::Busy;
                }
                let last = job.memo::<Option<f32>>();
                if last.is_none_or(|last| (last - to).abs() > 1e-3) {
                    *last = Some(to);
                    let name = job.text("name").to_owned();
                    me.later(move |me| {
                        on_body(me, |me| me.set_animation_value(&name, to));
                    });
                }
                if job.is_on("follows") {
                    Does::Busy
                } else {
                    Does::Done
                }
            },
        )
        .in_group(MOVE),
    )
    .add_task(
        TaskKind::new(
            "fire animation",
            "Tells the graph of its movements that something happens now, such as a jump.",
            const {
                &[Setting::new(
                    "name",
                    "Name",
                    "A value of the graph.",
                    Takes::Text("jump"),
                )]
            },
            |me, job| {
                if waits(me, job) {
                    return Does::Busy;
                }
                let name = job.text("name").to_owned();
                me.later(move |me| {
                    on_body(me, |me| me.fire_animation(&name));
                });
                Does::Done
            },
        )
        .in_group(MOVE),
    );
}
