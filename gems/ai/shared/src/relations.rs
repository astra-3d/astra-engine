//! What sides are to each other: enemies, friends, or neither.

use std::collections::HashMap;

use astra_engine::prelude::*;

use crate::sense::Side;

/// What two sides are to each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Relation {
    /// They notice and fight each other. So it is for sides about which nobody has said anything.
    #[default]
    Enemies,
    /// They leave each other alone, unless somebody makes one of them angry.
    Peace,
    /// Like one side.
    Friends,
}

/// Relations of sides that hold as long as this object is in the world.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct Relations(pub Vec<(String, String, Relation)>);

/// What all sides are to each other.
///
/// ```
/// use ae_gem_ai::{Relation, Side, Sides};
///
/// let mut sides = Sides::default();
/// sides.set("Villagers", "Guards", Relation::Friends);
/// let [guard, villager, wolf] = ["Guards", "Villagers", "Wolves"].map(Side::new);
/// assert_eq!(sides.of(&guard, &villager), Relation::Friends);
/// assert_eq!(sides.of(&guard, &wolf), Relation::Enemies);
/// ```
#[derive(Resource, Clone, Debug, Default)]
pub struct Sides {
    /// What objects say.
    given: HashMap<[u64; 2], Relation>,
    /// What scripts have changed since then.
    changed: HashMap<[u64; 2], Relation>,
}

fn key(a: u64, b: u64) -> [u64; 2] {
    [a.min(b), a.max(b)]
}

impl Sides {
    /// Changes what two sides are to each other, by their names. It holds for both.
    pub fn set(&mut self, one: &str, other: &str, relation: Relation) {
        let key = key(Side::new(one).id(), Side::new(other).id());
        self.changed.insert(key, relation);
    }

    /// What two are to each other. Those of the same side are friends.
    pub fn of(&self, one: &Side, other: &Side) -> Relation {
        self.between(one.id(), other.id())
    }

    pub(crate) fn between(&self, one: u64, other: u64) -> Relation {
        if one == other {
            return Relation::Friends;
        }
        if self.is_simple() {
            return Relation::Enemies;
        }
        let key = key(one, other);
        let said = self.changed.get(&key).or_else(|| self.given.get(&key));
        said.copied().unwrap_or_default()
    }

    /// Whether all are enemies.
    pub(crate) fn is_simple(&self) -> bool {
        self.changed.is_empty() && self.given.is_empty()
    }
}

/// Reads what objects say.
pub(crate) fn gather(
    mut sides: ResMut<Sides>,
    all: Query<(Entity, &Relations)>,
    changed: Query<(), Changed<Relations>>,
    mut removed: RemovedComponents<Relations>,
) {
    let is_removed = removed.read().count() > 0;
    if changed.is_empty() && !is_removed {
        return;
    }
    sides.given.clear();
    if is_removed && all.is_empty() {
        // Another scene has other sides.
        sides.changed.clear();
    }
    let mut all: Vec<_> = all.iter().collect();
    all.sort_unstable_by_key(|(entity, _)| *entity);
    for (one, other, relation) in all.into_iter().flat_map(|(_, relations)| &relations.0) {
        let key = key(Side::new(one.trim()).id(), Side::new(other.trim()).id());
        sides.given.insert(key, *relation);
    }
}
