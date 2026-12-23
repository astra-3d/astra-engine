//! The replicated entity identifies one start for the duration of its life.
use super::*;
use ae_gem_replication::Known;
use std::collections::HashMap;

#[derive(Resource)]
pub(super) struct Mirror {
    newest: u64,
    received_at: u64,
    // Keep even an expired or evicted start until its entity goes away.
    seen: HashMap<Entity, Option<Handle>>,
}

impl Default for Mirror {
    fn default() -> Self {
        Self {
            newest: 0,
            received_at: 0,
            seen: HashMap::with_capacity(2 * CAPACITY),
        }
    }
}

impl Mirror {
    fn clock(&mut self, time: &TickTime, server: u64, playback: &mut Playback) -> bool {
        let changed_world = server < self.newest;
        if server != self.newest {
            self.newest = server;
            self.received_at = time.tick;
        }
        let lag = time.tick.saturating_sub(self.received_at);
        let live = server > 0 && lag < hz(time);
        if changed_world || !live {
            for (_, handle) in self.seen.drain() {
                if let Some(handle) = handle {
                    playback.cancel(handle);
                }
            }
            playback.remote.tick = 0;
        }
        if live {
            // Fill gaps between datagrams without rewinding a running effect.
            playback.remote.tick = (server + lag).max(playback.remote.tick);
        }
        live
    }
}

pub(super) fn sync(
    link: Option<Res<ClientLink>>,
    known: Res<Known>,
    time: Res<TickTime>,
    rules: Res<Rules>,
    mut mirror: ResMut<Mirror>,
    mut playback: ResMut<Playback>,
    cues: Query<(Entity, &Cue, &Sector, &Transform), With<Replicated>>,
) {
    let server = link.map_or(0, |_| u64::from(known.server_tick()));
    if server == 0 && mirror.newest == 0 {
        return;
    }
    if !mirror.clock(&time, server, &mut playback) {
        return;
    }
    let now = playback.remote.tick;
    mirror.seen.retain(|&entity, handle| {
        let keep = cues.get(entity).is_ok_and(|(_, cue, _, _)| {
            rules
                .get(EffectId(cue.id))
                .is_some_and(|rule| now < u64::from(cue.tick) + u64::from(rule.ticks))
        });
        if !keep && let Some(old) = handle.take() {
            playback.cancel(old);
        }
        keep
    });
    for (entity, cue, sector, pose) in cues.iter().take(MAX_ACTIVE) {
        if mirror.seen.len() == MAX_ACTIVE {
            break;
        }
        let id = EffectId(cue.id);
        let tick = u64::from(cue.tick);
        if now < tick || mirror.seen.contains_key(&entity) {
            continue;
        }
        let Some(rule) = rules.get(id) else { continue };
        if now - tick >= u64::from(rule.ticks) {
            continue;
        }
        let at = Position {
            sector: *sector,
            local: pose.translation,
        };
        let Some(parameters) = cue.check(at, rule) else {
            continue;
        };
        let handle = playback.spawn(Start { id, at, tick }, rule.priority);
        if let Some(h) = handle {
            playback.remote.seeds[h.slot as usize] = Some(cue.seed);
            playback.settings[h.slot as usize].parameters = parameters;
        }
        mirror.seen.insert(entity, handle);
    }
}
