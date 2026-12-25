//! What happens when a script fails.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

use ae_core::log;
use ae_ecs::name::Name;
use ae_ecs::prelude::*;

use crate::run::Live;
use crate::{Me, One, Script};

/// What happens when a script fails, which is when it panics: with an `unwrap` of nothing, or a
/// place in a list that there is not.
///
/// ```
/// use ae_app::App;
/// use ae_script::Failing;
///
/// App::new().insert_resource(Failing::Rests);
/// ```
///
/// Programs that are built with `panic = "abort"` always end.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Failing {
    /// The game ends, and the editor stops playing and says why. This finds mistakes, so it is the
    /// default.
    #[default]
    Stops,
    /// Only this one script does nothing any more, with its timers and steps, and everything else
    /// goes on. For finished games, as a door that does not open is better than a lost evening.
    /// The console says it.
    Rests,
}

fn rests(world: &World) -> bool {
    world.get_resource() == Some(&Failing::Rests)
}

/// Says which object it was, which the message of a panic does not, and goes on with the panic if
/// it has to.
pub(crate) fn failed(world: &World, entity: Entity, what: &str, panic: Box<dyn Any + Send>) {
    let object = world.get::<Name>(entity).map_or("?", Name::as_str);
    log::error!("{what} on \"{object}\" failed");
    if !rests(world) {
        resume_unwind(panic);
    }
}

/// [`Script::crowd_update`] of one of many. If it fails and may, the others go on.
pub(crate) fn crowd_update<S: Script>(script: &mut S, me: &mut One<'_>) {
    if !rests(me.peek()) {
        return script.crowd_update(me);
    }
    let done = catch_unwind(AssertUnwindSafe(|| script.crowd_update(me)));
    if let Err(panic) = done {
        // The scripts are back in the world by then.
        me.later(move |me| {
            let entity = me.entity();
            let world = me.world();
            if let Some(mut live) = world.get_mut::<Live<S>>(entity) {
                live.script = None;
            }
            me.cancel_all::<S>();
            let what = format!("{}::crowd_update", S::NAME);
            failed(me.peek(), entity, &what, panic);
        });
    }
}

/// Forgets what a script that is out of the world still wanted to do.
pub(crate) fn silence<S: Script>(world: &mut World, entity: Entity) {
    Me::of(world, entity).cancel_all::<S>();
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use ae_app::App;
    use ae_scene::SceneFileGem;
    use ae_world::Transform;

    use super::*;
    use crate::{AddScript, Saves, script};

    script! {
        /// Fails in the way that it is told.
        struct Clumsy {
            /// How.
            how: u32 = 0,
            count: u32,
        }
    }

    impl Script for Clumsy {
        fn start(&mut self, me: &mut Me<'_>) {
            assert_ne!(self.how, 1);
            let how = self.how;
            me.every(0.1, move |_: &mut Self, _| assert_ne!(how, 2));
            me.steps(move |it: crate::Steps<Self>| async move {
                it.wait(0.1).await;
                assert_ne!(how, 5);
                it.act(move |_, _| assert_ne!(how, 3)).await;
            });
        }

        fn fixed_update(&mut self, _: &mut Me<'_>) {
            self.count += 1;
        }

        fn crowd_update(&mut self, _: &mut One<'_>) {
            assert_ne!(self.how, 4);
        }
    }

    static ENDS: AtomicU32 = AtomicU32::new(0);

    script! {
        /// Asks others.
        struct Asker {
            who: Option<Entity>,
            count: u32,
        }
    }

    impl Script for Asker {
        fn fixed_update(&mut self, me: &mut Me<'_>) {
            if let Some(who) = self.who {
                let asked = me.other(who).ask(|c: &mut Clumsy, _| assert!(c.count == 0));
                self.count += u32::from(asked.is_none());
            }
        }

        fn on_destroy(&mut self, _: &mut Me<'_>) {
            ENDS.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn app(failing: Failing) -> App {
        let mut app = App::new();
        app.add_gem(SceneFileGem::default());
        app.insert_resource(Saves::nowhere())
            .insert_resource(failing);
        app.add_script::<Clumsy>().add_script::<Asker>();
        app.run_ticks(0).unwrap();
        app
    }

    fn clumsy(app: &mut App, how: u32) -> Entity {
        let entity = app.world_mut().spawn(Transform::IDENTITY).id();
        let mut me = Me::of(app.world_mut(), entity);
        me.add::<Clumsy>();
        me.ask(|c: &mut Clumsy, _| c.how = how);
        entity
    }

    #[test]
    fn one_that_fails_does_not_take_the_others_along() {
        let mut app = app(Failing::Rests);
        let all: Vec<Entity> = (0..6).map(|how| clumsy(&mut app, how)).collect();
        app.run_ticks(60).unwrap();
        for (how, entity) in all.iter().enumerate() {
            let mut me = Me::of(app.world_mut(), *entity);
            let count = me.script::<Clumsy>().map(|c| c.count);
            // A mistake between two steps ends only the steps.
            let is_there = how == 0 || how == 5;
            assert_eq!(count, is_there.then_some(60), "{how}");
        }
        // One that is asked and fails gives no answer, and the one that asked goes on.
        let asker = app.world_mut().spawn(Transform::IDENTITY).id();
        let mut me = Me::of(app.world_mut(), asker);
        me.add::<Asker>();
        me.ask(|a: &mut Asker, _| a.who = Some(all[0]));
        app.run_ticks(5).unwrap();
        let mut me = Me::of(app.world_mut(), asker);
        assert_eq!(me.script::<Asker>().unwrap().count, 5);
        // And it can be taken away like any other.
        crate::end(app.world_mut());
        assert_eq!(ENDS.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn otherwise_the_game_ends() {
        for how in 1..=5 {
            let mut app = app(Failing::Stops);
            clumsy(&mut app, how);
            let run = AssertUnwindSafe(|| _ = app.run_ticks(60));
            assert!(catch_unwind(run).is_err(), "{how}");
        }
    }
}
