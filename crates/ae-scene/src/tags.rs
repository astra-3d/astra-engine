//! Words on objects, by which others find them.

use std::collections::{HashMap, VecDeque};

use ae_ecs::lifecycle::HookContext;
use ae_ecs::prelude::*;
use ae_ecs::world::DeferredWorld;

/// The words on an entity, such as `enemy` and `boss`. The part [`TAGS`](crate::TAGS) of a scene
/// becomes this. [`Tagged`] finds all entities with a word, without looking at others. It has to be
/// there before them, as in every application with a [`SceneFileGem`](crate::SceneFileGem).
///
/// ```
/// use ae_ecs::prelude::*;
/// use ae_scene::{Tagged, Tags};
///
/// let mut world = World::new();
/// world.init_resource::<Tagged>();
/// let wolf = world.spawn(Tags::new(["enemy", "animal"])).id();
/// let hen = world.spawn(Tags::new(["animal"])).id();
/// let tagged = world.resource::<Tagged>();
/// assert!(tagged.all("animal").eq([wolf, hen]));
/// assert!(tagged.all("enemy").eq([wolf]));
/// ```
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
#[component(immutable, on_insert = add, on_discard = take)]
pub struct Tags(Vec<String>);

impl Tags {
    /// These words, without empty ones and none of them twice.
    pub fn new<T: Into<String>>(words: impl IntoIterator<Item = T>) -> Self {
        let mut tags = Self::default();
        for word in words {
            let word = word.into();
            let word = word.trim();
            if !word.is_empty() && !tags.has(word) {
                tags.0.push(word.into());
            }
        }
        tags
    }

    /// Whether a word is among them.
    pub fn has(&self, tag: &str) -> bool {
        self.0.iter().any(|t| t == tag)
    }

    /// All of them.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}

/// Which entities have which [`Tags`]. It is kept in step by itself.
#[derive(Resource, Debug, Default)]
pub struct Tagged(HashMap<String, VecDeque<Entity>>);

impl Tagged {
    /// All entities with a word, in the order in which they got it.
    pub fn all(&self, tag: &str) -> impl Iterator<Item = Entity> + '_ {
        self.0.get(tag).into_iter().flatten().copied()
    }
}

fn change(world: &mut DeferredWorld<'_>, entity: Entity, change: impl Fn(&mut VecDeque<Entity>)) {
    let Some(tags) = world.get::<Tags>(entity).cloned() else {
        return;
    };
    let Some(mut tagged) = world.get_resource_mut::<Tagged>() else {
        return;
    };
    for tag in tags.0 {
        change(tagged.0.entry(tag).or_default());
    }
}

fn add(mut world: DeferredWorld<'_>, context: HookContext) {
    let entity = context.entity;
    change(&mut world, entity, |all| all.push_back(entity));
}

fn take(mut world: DeferredWorld<'_>, context: HookContext) {
    let entity = context.entity;
    change(&mut world, entity, |all| {
        // From both ends, as either the oldest or the newest usually go first.
        let last = all.len().wrapping_sub(1);
        let near = (0..all.len().div_ceil(2)).find_map(|i| {
            let ends = [i, last - i];
            ends.into_iter().find(|at| all[*at] == entity)
        });
        if let Some(at) = near {
            all.remove(at);
        }
    });
}
