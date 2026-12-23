//! Remember the source once per simulation step, even if no picture is drawn.
//! The ring covers the longest live interval and one slow game tick.
use super::*;
use vfx_spark::Inputs;

#[derive(Clone, Copy, Default)]
struct Sample {
    shift: [f32; 3],
    turn: [f32; 4],
}

#[derive(Clone, Copy, Default)]
struct Interval {
    serial: u64,
    first: u32,
    last: u32,
}

pub(super) struct Replay {
    slot: usize,
    step: u32,
    end: u32,
    local: bool,
    fallback: Inputs,
}

pub(super) struct History {
    samples: Vec<Sample>,
    intervals: Vec<Interval>,
    length: usize,
    lives: Vec<Option<u32>>,
    pub replay: Vec<Replay>,
}

impl History {
    pub fn new(plans: &[std::sync::Arc<vfx_plan::Plan>]) -> Self {
        let mut longest = 0;
        let lives = plans
            .iter()
            .map(|plan| {
                let p = plan.frame(0);
                let life = p.particles.first()?.end(0);
                longest = longest.max(life);
                plan.constant_inputs().then_some(life)
            })
            .collect();
        let length = if longest == 0 {
            0
        } else {
            (longest.min(601) + 61) as usize
        };
        Self {
            samples: vec![Sample::default(); length * CAPACITY],
            intervals: vec![Interval::default(); CAPACITY],
            length,
            lives,
            replay: Vec::with_capacity(CAPACITY),
        }
    }

    pub fn begin(&mut self, request: Instance, previous: u32, local: bool, fallback: Inputs) {
        let slot = request.slot as usize;
        let span = self.intervals[slot];
        if span.serial != request.serial {
            return;
        }
        let oldest = self.lives[request.asset as usize]
            .map_or(0, |life| request.target.saturating_sub(life));
        self.replay.push(Replay {
            slot,
            step: previous.max(oldest),
            end: request.target,
            local,
            fallback,
        });
    }

    pub fn apply(&mut self, inputs: &mut [Inputs]) {
        for r in &mut self.replay {
            if r.step >= r.end {
                continue;
            }
            r.step += 1;
            let span = self.intervals[r.slot];
            let at = r.step.clamp(span.first, span.last);
            let sample = self.samples[r.slot * self.length + at as usize % self.length];
            let input = if r.local {
                r.fallback.ground(sample.shift, sample.turn)
            } else {
                r.fallback.source(sample.shift, sample.turn)
            };
            inputs[r.slot] = input.unwrap_or(r.fallback);
        }
    }
}

pub(super) fn record(
    player: Option<ResMut<Player>>,
    playback: Res<Playback>,
    time: Res<TickTime>,
    parents: follow::Parents,
) {
    if !playback.has_attachments() {
        return;
    }
    let Some(mut player) = player else {
        return;
    };
    let p = &mut *player;
    for (handle, start, _) in playback.requests() {
        let Some(socket) = playback.controls(handle).and_then(|c| c.attachment) else {
            continue;
        };
        let Ok(asset) = p.assets.binary_search_by_key(&start.id.0, |a| a.0.0) else {
            continue;
        };
        if p.bolts[asset] || (socket.space == Space::Local && !p.collide[asset]) {
            continue;
        }
        let Some(first) = step_at(start.tick, &time, 0.) else {
            continue;
        };
        let Some(end) = step_at(start.tick, &time, 1.) else {
            continue;
        };
        let Ok((&sector, &pose, _)) = parents.get(socket.entity) else {
            continue;
        };
        let Some(source) = follow::socket_position(socket, sector, pose) else {
            continue;
        };
        let shift = match socket.space {
            Space::Local => {
                let Some(origin) = p.ground else {
                    continue;
                };
                source - origin
            }
            Space::World => source - start.at,
        };
        let sample = Sample {
            shift: shift.to_array(),
            turn: pose.rotation.to_array(),
        };
        let h = &mut p.history;
        let slot = handle.slot() as usize;
        let span = &mut h.intervals[slot];
        // Keep the first sample when several game ticks fall in one solver step.
        for step in first
            ..end
                .max(first.saturating_add(1))
                .min(first.saturating_add(60))
        {
            if span.serial != handle.serial()
                || step > span.last.saturating_add(1)
                || step < span.first
            {
                *span = Interval {
                    serial: handle.serial(),
                    first: step,
                    last: step,
                };
            } else if step <= span.last {
                continue;
            }
            span.last = step;
            span.first = span.first.max(step.saturating_sub(h.length as u32 - 1));
            h.samples[slot * h.length + step as usize % h.length] = sample;
        }
    }
}
