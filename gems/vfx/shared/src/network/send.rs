//! Rate and lifetime belong to the server. Never trust a claimed player ID.
use super::*;
use ae_gem_net::PlayerId;

const BURST: u64 = 16;
const RATE: u64 = 8;

struct Bucket {
    id: PlayerId,
    last: u64,
    credit: u64,
}

struct Live {
    entity: Entity,
    owner: Option<PlayerId>,
    end: u64,
    priority: u8,
}

#[derive(Resource)]
pub(super) struct Sources {
    buckets: Vec<Bucket>,
    live: Vec<Live>,
}

impl Default for Sources {
    fn default() -> Self {
        Self {
            buckets: Vec::with_capacity(CAPACITY),
            live: Vec::with_capacity(MAX_ACTIVE),
        }
    }
}

impl Sources {
    fn admit(&mut self, sender: Option<PlayerId>, now: u64, second: u64) -> bool {
        let Some(id) = sender else { return true };
        if self
            .live
            .iter()
            .filter(|entry| entry.owner == sender)
            .count()
            >= BURST as usize
        {
            return false;
        }
        // One token is worth one second of ticks. Keep fractions at any rate.
        let full = second * BURST;
        if let Some(b) = self.buckets.iter_mut().find(|b| b.id == id) {
            let earned = now.saturating_sub(b.last).saturating_mul(RATE);
            b.credit = b.credit.saturating_add(earned).min(full);
            b.last = now;
            if b.credit < second {
                return false;
            }
            b.credit -= second;
        } else {
            if self.buckets.len() >= CAPACITY {
                return false;
            }
            self.buckets.push(Bucket {
                id,
                last: now,
                credit: full - second,
            });
        }
        true
    }
}

/// Start a stationary effect after the game authorizes an action. Pass the
/// authenticated player for any player action. Reserve None for world events.
/// Despawn the returned server entity to stop early. Its start is immutable.
pub fn start(
    world: &mut World,
    sender: Option<PlayerId>,
    id: EffectId,
    at: Position,
    seed: u32,
    params: Parameters,
) -> Option<Entity> {
    if !world.contains_resource::<ServerLink>() {
        return None;
    }
    let rule = world.get_resource::<Rules>()?.get(id)?;
    let time = *world.resource::<TickTime>();
    let tick = u32::try_from(time.tick).ok()?;
    let end = tick.checked_add(rule.ticks)?;
    if !allowed(at, params, rule) {
        return None;
    }
    let mut sources = world.get_resource_mut::<Sources>()?;
    let replace = if sources.live.len() == MAX_ACTIVE {
        let (index, _) = sources
            .live
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.priority < rule.priority)
            .min_by_key(|(_, entry)| entry.priority)?;
        Some(index)
    } else {
        None
    };
    if !sources.admit(sender, time.tick, hz(&time)) {
        return None;
    }
    if let Some(index) = replace {
        let old = sources.live.swap_remove(index);
        world.despawn(old.entity);
    }
    let (colour, strength) = params.multipliers();
    let cue = Cue {
        id: id.0,
        tick,
        seed,
        colour,
        strength,
        size: params.size(),
        target: params
            .target()
            .map(|p| ([p.sector.x, p.sector.z], p.local.to_array())),
    };
    let entity = world
        .spawn((Replicated, at.sector, Transform::at(at.local), cue))
        .id();
    world.resource_mut::<Sources>().live.push(Live {
        entity,
        owner: sender,
        end: u64::from(end),
        priority: rule.priority,
    });
    Some(entity)
}

pub(super) fn expire(
    time: Res<TickTime>,
    mut sources: ResMut<Sources>,
    cues: Query<(), With<Cue>>,
    mut commands: Commands,
) {
    sources.live.retain(|entry| {
        let Live { entity, end, .. } = *entry;
        if !cues.contains(entity) {
            return false;
        }
        if time.tick >= end {
            commands.entity(entity).despawn();
            return false;
        }
        true
    });
    let refill = (hz(&time) * BURST).div_ceil(RATE);
    sources
        .buckets
        .retain(|b| time.tick.saturating_sub(b.last) < refill);
}
