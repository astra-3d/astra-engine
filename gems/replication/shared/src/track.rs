//! Smooth movement on a client, from updates that come at uneven times.

use std::collections::VecDeque;

use astra_engine::prelude::*;
use astra_engine::world::Position;

use crate::client::Known;

/// How a client shows what it gets.
#[derive(Resource, Clone, Copy, Debug)]
pub struct ClientSettings {
    /// Moves entities evenly between the places that arrive, a little behind the server.
    /// Without it they jump to each new place, which is enough for a simulated client.
    pub smooth: bool,
}

impl Default for ClientSettings {
    fn default() -> Self {
        Self { smooth: true }
    }
}

/// Further than this between two updates, it was moved and did not walk.
const JUMP: f32 = 256.0;

/// Ticks that an update can be late without a stop.
const RESERVE: f32 = 1.0;

/// No entity is shown further behind than this many ticks.
const MOST: f32 = 40.0;

/// How much faster or slower than real an entity moves while its delay changes.
const ADJUST: f32 = 0.2;

#[derive(Clone, Copy, Debug)]
struct Sample {
    tick: u32,
    at: Position,
    rotation: Quat,
    scale: Vec3,
}

/// The last places of an entity from the server.
///
/// Each entity has a delay of its own. What is near gets updates often and is shown almost
/// at once; what is far away gets few, and has to wait for the next one to know where to go.
#[derive(Component, Debug)]
pub struct Track {
    samples: VecDeque<Sample>,
    /// The most ticks between two updates lately. Not the usual number, because now and then
    /// one gets lost.
    gap: f32,
    /// How many ticks behind the server it is shown.
    delay: f32,
    /// Where to go on when it had nowhere to go until an update came.
    resume: Option<u32>,
}

impl Track {
    pub fn new(tick: u32, sector: Sector, transform: &Transform) -> Self {
        let mut track = Self {
            samples: VecDeque::new(),
            gap: 2.0,
            delay: 2.0 + RESERVE,
            resume: None,
        };
        track.samples.push_back(sample(tick, sector, transform));
        track
    }

    /// Takes in a place. Each has to be newer than the last.
    pub fn push(&mut self, tick: u32, sector: Sector, transform: &Transform) {
        let new = sample(tick, sector, transform);
        let last = *self.samples.back().expect("there is always one");
        let gap = tick.saturating_sub(last.tick) as f32;
        let was_waiting = self.samples.len() == 1;
        if gap > 3.0 * self.gap + 4.0 {
            // It stood still, and nothing was sent. It began to move just now.
            let start = tick - self.gap.ceil() as u32;
            self.samples.push_back(Sample {
                tick: start,
                ..last
            });
        } else {
            // It waits longer at once, and is slow to trust that it got better.
            self.gap = gap.max(self.gap + (gap - self.gap) * 0.03);
        }
        if was_waiting {
            self.resume = self.samples.back().map(|sample| sample.tick);
        }
        self.samples.push_back(new);
    }

    /// Goes on by a tick. Returns where it is, or none if it stands still.
    fn step(&mut self, now: f32, base: u32) -> Option<(Position, Quat, Vec3)> {
        // Small numbers, so that they stay exact after days.
        let ticks = |tick: u32| (i64::from(tick) - i64::from(base)) as f32;
        let at = |sample: &Sample| ticks(sample.tick);
        let wanted = (self.gap + RESERVE).min(MOST);
        self.delay += (wanted - self.delay).clamp(-ADJUST, ADJUST);
        if let Some(tick) = self.resume.take() {
            // It has stood there and goes on from there. To catch up at once would be a jump.
            self.delay = self.delay.max(now - ticks(tick)).min(MOST);
        }
        let time = now - self.delay;
        let mut has_passed = false;
        while self.samples.len() > 1 && at(&self.samples[1]) <= time {
            self.samples.pop_front();
            has_passed = true;
        }
        let from = self.samples[0];
        let Some(to) = self.samples.get(1) else {
            return has_passed.then_some((from.at, from.rotation, from.scale));
        };
        let way = to.at - from.at;
        if way.length() > JUMP {
            return has_passed.then_some((from.at, from.rotation, from.scale));
        }
        let part = (time - at(&from)) / (at(to) - at(&from));
        if part <= 0.0 {
            return has_passed.then_some((from.at, from.rotation, from.scale));
        }
        Some((
            from.at + way * part,
            from.rotation.slerp(to.rotation, part),
            from.scale.lerp(to.scale, part),
        ))
    }
}

fn sample(tick: u32, sector: Sector, transform: &Transform) -> Sample {
    Sample {
        tick,
        at: Position::new(sector, transform.translation),
        rotation: transform.rotation,
        scale: transform.scale,
    }
}

/// The time on the server, as far as it is known here. It runs evenly, while ticks arrive
/// late, twice or not at all.
#[derive(Debug, Default)]
pub struct Clock {
    /// The tick, and how far it is into the next.
    tick: u32,
    part: f32,
}

impl Clock {
    fn step(&mut self, newest: u32) {
        let behind = (i64::from(newest) - i64::from(self.tick)) as f32 - self.part;
        if behind.abs() > 20.0 {
            (self.tick, self.part) = (newest, 0.0);
            return;
        }
        // One tick has passed here as well.
        self.part += 1.0 + ((behind - 1.0) * 0.1).clamp(-0.1, 0.1);
        let whole = self.part.floor();
        self.tick += whole as u32;
        self.part -= whole;
    }
}

pub fn follow(
    known: Res<Known>,
    mut clock: Local<Clock>,
    mut tracks: Query<(&mut Track, &mut Sector, &mut Transform)>,
) {
    clock.step(known.server_tick());
    for (mut track, mut sector, mut transform) in &mut tracks {
        let Some((at, rotation, scale)) = track.step(clock.part, clock.tick) else {
            continue;
        };
        sector.set_if_neq(at.sector);
        transform.set_if_neq(Transform {
            translation: at.local,
            rotation,
            scale,
        });
    }
}
