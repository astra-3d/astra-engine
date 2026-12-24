//! What scripts tell about themselves, for whoever watches them.

use std::fmt::Display;
use std::sync::{Mutex, PoisonError};

use ae_ecs::entity::EntityHashMap;
use ae_ecs::prelude::*;

use crate::{Me, One};

/// What objects say about themselves with [`Me::note`]. It is only there if somebody watches, as
/// the editor does. Otherwise notes cost next to nothing, and their text is not even made.
#[derive(Resource, Debug, Default)]
pub struct Notes {
    /// Whom to listen to. Empty for nobody.
    watched: Vec<Entity>,
    // Scripts of a crowd write at the same time.
    said: Mutex<EntityHashMap<Vec<(String, String)>>>,
}

impl Notes {
    /// Listens to these objects from now on, and forgets what others have said.
    pub fn watch(&mut self, who: Vec<Entity>) {
        let said = self.said.get_mut().unwrap_or_else(PoisonError::into_inner);
        said.retain(|entity, _| who.contains(entity));
        self.watched = who;
    }

    /// The objects to which somebody listens. Gems look here for whom to describe.
    pub fn watched(&self) -> &[Entity] {
        &self.watched
    }

    /// Whether anybody listens to an object.
    pub fn is_watched(&self, who: Entity) -> bool {
        self.watched.contains(&who)
    }

    /// What an object has said last under each name, in the order in which the names came.
    pub fn of(&self, who: Entity) -> Vec<(String, String)> {
        let said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        said.get(&who).cloned().unwrap_or_default()
    }

    fn add(&self, who: Entity, name: &str, text: &str) {
        let mut said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        let own = said.entry(who).or_default();
        match own.iter_mut().find(|(known, _)| known == name) {
            Some((_, old)) => {
                old.clear();
                old.push_str(text);
            }
            None => own.push((name.to_owned(), text.to_owned())),
        }
    }
}

/// Notes something about an object, if somebody watches it. For gems.
pub fn note(world: &World, who: Entity, name: &str, text: impl Display) {
    if let Some(notes) = world.get_resource::<Notes>()
        && notes.is_watched(who)
    {
        notes.add(who, name, &text.to_string());
    }
}

impl Me<'_> {
    /// Says something about this object, such as `me.note("fear", self.fear)`. The editor shows
    /// the last of each name while the game runs and the object is selected.
    pub fn note(&self, name: &str, text: impl Display) {
        note(self.peek(), self.entity(), name, text);
    }
}

impl One<'_> {
    /// Says something about this object, as [`Me::note`] does.
    pub fn note(&self, name: &str, text: impl Display) {
        note(self.peek(), self.entity(), name, text);
    }
}
