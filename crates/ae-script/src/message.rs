//! What scripts tell each other.

use std::any::{Any, TypeId};
use std::sync::Arc;

use ae_ecs::prelude::*;

use crate::run::{Live, call};
use crate::{Me, Script};

type Hear = Arc<dyn Fn(&mut World, Entity, &dyn Any) + Send + Sync>;

/// Whose ear it is.
#[derive(PartialEq)]
enum Of {
    Script(TypeId),
    /// Steps of a script, which hear it once.
    Steps(u64),
}

struct Ear {
    message: TypeId,
    of: Of,
    hear: Hear,
}

/// What the scripts of an entity listen to.
#[derive(Component, Default)]
pub(crate) struct Ears(Vec<Ear>);

struct Letter {
    /// None for everybody.
    to: Option<Entity>,
    what: Box<dyn Any + Send + Sync>,
}

/// What was said and not heard yet.
#[derive(Resource, Default)]
pub(crate) struct Post(Vec<Letter>);

/// A script that goes hears nothing any more.
pub(crate) fn deafen<S: Script>(world: &mut World, entity: Entity) {
    if let Some(mut ears) = world.get_mut::<Ears>(entity) {
        ears.0.retain(|e| e.of != Of::Script(TypeId::of::<S>()));
    }
}

fn put(world: &mut World, entity: Entity, ear: Ear) {
    let Ok(mut entity) = world.get_entity_mut(entity) else {
        return;
    };
    if !entity.contains::<Ears>() {
        entity.insert(Ears::default());
    }
    if let Some(mut ears) = entity.get_mut::<Ears>() {
        ears.0
            .retain(|e| e.message != ear.message || e.of != ear.of);
        ears.0.push(ear);
    }
}

/// Lets steps go on when they hear something, once.
pub(crate) fn prick<M: Send + Sync + 'static>(
    world: &mut World,
    entity: Entity,
    steps: u64,
    hear: impl Fn(&M) + Send + Sync + 'static,
) {
    let ear = Ear {
        message: TypeId::of::<M>(),
        of: Of::Steps(steps),
        hear: Arc::new(move |world, _, what| {
            if let Some(what) = what.downcast_ref::<M>() {
                hear(what);
                crate::steps::go(world, steps, None);
            }
        }),
    };
    put(world, entity, ear);
}

/// Steps that go on for another reason hear nothing any more.
pub(crate) fn plug(world: &mut World, entity: Entity, steps: u64) {
    if let Some(mut ears) = world.get_mut::<Ears>(entity) {
        ears.0.retain(|e| e.of != Of::Steps(steps));
    }
}

pub(crate) fn forget(world: &mut World) {
    world.resource_mut::<Post>().0.clear();
}

/// Tells everybody what was said since the last time. Answers come the next time, so that two
/// that answer each other do not stop the game.
pub(crate) fn deliver(world: &mut World, all: &mut QueryState<(Entity, &Ears)>) {
    if world.resource::<Post>().0.is_empty() {
        return;
    }
    let letters = std::mem::take(&mut world.resource_mut::<Post>().0);
    let mut heard: Vec<(Entity, Hear)> = Vec::new();
    for Letter { to, what } in letters {
        let kind = (*what).type_id();
        let mut add = |(entity, ears): (Entity, &Ears)| {
            let own = ears.0.iter().filter(|e| e.message == kind);
            heard.extend(own.map(|e| (entity, Arc::clone(&e.hear))));
        };
        match to {
            Some(to) => {
                if let Some(ears) = world.get::<Ears>(to) {
                    add((to, ears));
                }
            }
            None => all.iter(world).for_each(add),
        }
        for (entity, hear) in heard.drain(..) {
            hear(world, entity, &*what);
        }
    }
}

impl Me<'_> {
    /// Hears everything of a type that is said to the object, from now on. Do it in
    /// [`start`](Script::start). Any type of your own can be a message.
    ///
    /// ```
    /// use ae_script::{Me, Script, script};
    ///
    /// /// Something hurts.
    /// pub struct Damage(pub f32);
    ///
    /// script! {
    ///     /// Can be hurt.
    ///     pub struct Health {
    ///         /// How much it stands.
    ///         #[range(1.0..=1000.0)]
    ///         life: f32 = 100.0,
    ///     }
    /// }
    ///
    /// impl Health {
    ///     fn hurt(&mut self, me: &mut Me, damage: &Damage) {
    ///         self.life -= damage.0;
    ///         if self.life <= 0.0 {
    ///             me.destroy();
    ///         }
    ///     }
    /// }
    ///
    /// impl Script for Health {
    ///     fn start(&mut self, me: &mut Me) {
    ///         me.listen(Self::hurt);
    ///     }
    /// }
    /// ```
    ///
    /// Another script says `me.send(enemy, Damage(10.0))`, and need not know who listens.
    pub fn listen<S: Script, M: Send + Sync + 'static>(
        &mut self,
        hear: impl Fn(&mut S, &mut Me<'_>, &M) + Send + Sync + 'static,
    ) {
        let entity = self.entity();
        let world = self.world();
        if world.get::<Live<S>>(entity).is_none() {
            return;
        }
        let ear = Ear {
            message: TypeId::of::<M>(),
            of: Of::Script(TypeId::of::<S>()),
            hear: Arc::new(move |world, entity, what| {
                if let Some(what) = what.downcast_ref::<M>() {
                    call::<S>(world, entity, true, "listen", |s, me| hear(s, me, what));
                }
            }),
        };
        put(world, entity, ear);
    }

    /// Says something to all scripts of an object that [listen](Self::listen) to it. They hear
    /// it in the same step, once all scripts have run.
    pub fn send<M: Send + Sync + 'static>(&mut self, to: Entity, message: M) {
        self.say(Some(to), message);
    }

    /// Says something to everybody who listens to it, such as that the game is won.
    pub fn send_all<M: Send + Sync + 'static>(&mut self, message: M) {
        self.say(None, message);
    }

    fn say<M: Send + Sync + 'static>(&mut self, to: Option<Entity>, message: M) {
        tell(self.world(), to, message);
    }
}

/// Says something to the scripts of an object, or to those of all objects, for gems. Scripts
/// [listen](Me::listen) to it as to what other scripts say, and hear it once the scripts have
/// run the next time. Nothing happens without scripts.
pub fn tell<M: Send + Sync + 'static>(world: &mut World, to: Option<Entity>, message: M) {
    if let Some(mut post) = world.get_resource_mut::<Post>() {
        let what = Box::new(message);
        post.0.push(Letter { to, what });
    }
}
