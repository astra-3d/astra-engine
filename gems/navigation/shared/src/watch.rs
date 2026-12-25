//! Notices when the ground changes.

use ae_gem_physics::{Body, Character, Collider, Moves, PartOf, Physics};
use astra_engine::ecs::entity::EntityHashMap;
use astra_engine::prelude::*;

use crate::Paths;
use crate::air::Air;

/// For how many ticks something has to lie still until the ground around it is measured again.
const REST: u64 = 12;

type Changed3 = Or<(Changed<Transform>, Changed<Sector>, Changed<Collider>)>;
type One = (Entity, &'static Collider, Option<&'static PartOf>);

/// Things that others have to walk round.
#[derive(Default)]
pub(crate) struct Watched {
    known: EntityHashMap<[Position; 2]>,
    /// Those that changed, and when that was.
    changed: EntityHashMap<u64>,
}

pub(crate) fn watch(
    (mut paths, mut air): (ResMut<Paths>, ResMut<Air>),
    physics: Res<Physics>,
    changed: Query<One, (Changed3, Without<Character>)>,
    bodies: Query<(&Body, Has<Character>)>,
    mut gone: RemovedComponents<Collider>,
    mut watched: Local<Watched>,
) {
    paths.tick += 1;
    let tick = paths.tick;
    let Watched {
        known,
        changed: moved,
    } = &mut *watched;
    for entity in gone.read() {
        moved.remove(&entity);
        if let Some(area) = known.remove(&entity) {
            air.forget(area);
            forget(&mut paths, area);
        }
    }
    // Physics has the ones of this tick only in the next one, so these are looked at first.
    moved.retain(|entity, since| {
        let is_new = !known.contains_key(entity);
        if tick - *since < if is_new { 1 } else { REST } {
            return true;
        }
        let Some(area) = physics.bounds(*entity) else {
            // One without a size never gets there.
            return tick - *since < REST;
        };
        if let Some(before) = known.insert(*entity, area) {
            air.forget(before);
            forget(&mut paths, before);
        }
        air.forget(area);
        forget(&mut paths, area);
        false
    });
    for (entity, collider, part) in &changed {
        let body = bodies.get(part.map_or(entity, |p| p.body)).ok();
        let is_loose = body.is_some_and(|(b, walks)| walks || b.moves == Moves::Freely);
        if is_loose || collider.is_trigger {
            moved.remove(&entity);
            if let Some(area) = known.remove(&entity) {
                air.forget(area);
                forget(&mut paths, area);
            }
            continue;
        }
        moved.insert(entity, tick);
    }
}

pub(crate) fn forget(paths: &mut Paths, [low, high]: [Position; 2]) {
    paths.forget(|tile| {
        let corner = tile.corner();
        let side = tile.size.tile();
        // A tile knows the cells around it too.
        let more = tile.size.radius() + tile.size.cell() * 2.0 + tile.size.leaps();
        let (from, to) = (low - corner, high - corner);
        let meets = |from: f32, to: f32| from < side + more && to > -more;
        meets(from.x, to.x) && meets(from.z, to.z)
    });
}
