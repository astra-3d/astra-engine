//! Groups that share what they know, take turns, and give everybody a place of their own.

use std::collections::HashMap;
use std::f32::consts::TAU;

use astra_engine::prelude::*;

use crate::sense::{How, Known, Memory, Side};

/// How often a squad tells each other what it knows, in seconds.
const TELL: f32 = 0.25;
/// What somebody asked for ends if they do not ask again for this long, in seconds.
const ASKED: f32 = 0.25;
/// How long somebody may attack as long as others wait, in seconds.
const TURN: f32 = 3.0;
/// How often those who surround somebody get new places, in seconds.
const RING: f32 = 0.5;

/// This much room is between two of a squad at places that they choose, in metres.
pub(crate) const ROOM: f32 = 1.6;

/// A group that works together: whoever has the same name in it.
///
/// They tell each other whom they see, as far as they hear each other. Scripts ask with
/// [`Tactics`](crate::Tactics).
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Transform)]
pub struct Squad {
    team: Side,
    /// How far they hear each other, in metres.
    pub voice: f32,
}

impl Squad {
    /// The squad with a name.
    pub fn new(name: &str) -> Self {
        Self {
            team: Side::new(name),
            voice: 40.0,
        }
    }

    /// Its name.
    pub fn name(&self) -> &str {
        self.team.name()
    }

    pub(crate) fn id(&self) -> u64 {
        self.team.id()
    }
}

/// How a group walks behind its leader.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Formation {
    /// Beside each other, to both sides of the leader.
    Line,
    /// One behind the other.
    Column,
    /// Like geese, to both sides behind the leader.
    #[default]
    Wedge,
    /// All around the leader, such as to guard them.
    Circle,
}

impl Formation {
    /// The place of a seat, seen from the leader, who looks along -z.
    pub(crate) fn place(self, seat: u16, of: u16, gap: f32) -> Vec3 {
        let i = f32::from(seat);
        // The first to the right, the second to the left, and so on.
        let row = f32::from(seat / 2 + 1);
        let side = if seat.is_multiple_of(2) { 1.0 } else { -1.0 };
        match self {
            Self::Line => Vec3::new(side * row * gap, 0.0, 0.0),
            Self::Column => Vec3::new(0.0, 0.0, (i + 1.0) * gap),
            Self::Wedge => Vec3::new(side * row * gap, 0.0, row * gap),
            Self::Circle => {
                let of = f32::from(of.max(1));
                let radius = gap.max(gap * of / TAU);
                let (sin, cos) = ((i + 0.5) / of * TAU).sin_cos();
                Vec3::new(sin * radius, 0.0, cos * radius)
            }
        }
    }
}

/// Wants to attack somebody, and is told whether it may.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Attack {
    pub who: Entity,
    pub most: u16,
    /// Seconds since it asked.
    pub asked: f32,
    pub may: bool,
    /// How long it may, or how long it waits.
    pub since: f32,
}

/// Wants to stand around somebody.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Ring {
    pub who: Entity,
    pub asked: f32,
    /// The direction of its place, from there. Nothing until it has one.
    pub angle: Option<f32>,
}

/// Walks behind somebody.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Rank {
    pub who: Entity,
    pub asked: f32,
    pub seat: Option<u16>,
    pub of: u16,
}

/// Who is in which squad.
#[derive(Resource, Debug, Default)]
pub(crate) struct Squads {
    all: HashMap<u64, Vec<(Entity, Position)>>,
}

impl Squads {
    pub fn members(&self, squad: &Squad) -> &[(Entity, Position)] {
        self.all.get(&squad.id()).map_or(&[], Vec::as_slice)
    }
}

type Member = (Entity, &'static Squad, &'static Sector, &'static Transform);

pub(crate) fn gather(mut squads: ResMut<Squads>, members: Query<Member>) {
    let all = &mut squads.all;
    all.values_mut().for_each(Vec::clear);
    for (entity, squad, sector, transform) in &members {
        let place = Position::new(*sector, transform.translation);
        all.entry(squad.id()).or_default().push((entity, place));
    }
    all.retain(|_, members| !members.is_empty());
}

/// Lets friends know whom one of them sees.
pub(crate) fn share(
    squads: Res<Squads>,
    who: Query<&Squad>,
    mut memories: Query<&mut Memory, With<Squad>>,
    time: Res<TickTime>,
    mut ticks: Local<u64>,
) {
    *ticks += 1;
    let every = (TELL / time.delta.as_secs_f32().max(1e-3)).round().max(1.0) as u64;
    // For each enemy, whoever knows the most.
    let mut news: Vec<(Known, Position)> = Vec::new();
    for (id, members) in &squads.all {
        // Not all in the same tick.
        if members.len() < 2 || !(*ticks + id % every).is_multiple_of(every) {
            continue;
        }
        news.clear();
        for (entity, place) in members {
            let Ok(memory) = memories.get(*entity) else {
                continue;
            };
            for known in memory.all().iter().filter(|k| k.is_sure()) {
                match news.iter_mut().find(|(n, _)| n.who == known.who) {
                    Some(best) if best.0.age <= known.age => {}
                    Some(best) => *best = (*known, *place),
                    None => news.push((*known, *place)),
                }
            }
        }
        if news.is_empty() {
            continue;
        }
        for (entity, place) in members {
            let voice = who.get(*entity).map_or(0.0, |s| s.voice);
            let Ok(mut memory) = memories.get_mut(*entity) else {
                continue;
            };
            for (known, from) in &news {
                let own = memory.of(known.who);
                let is_new = own.is_none_or(|own| !own.is_sure() || own.age > known.age + TELL);
                if is_new && (*from - *place).length() <= voice {
                    memory.learn(Known {
                        is_seen: false,
                        how: How::Told,
                        ..*known
                    });
                }
            }
        }
    }
}

type Key = (u64, Entity);

/// Puts everybody who asked for the same into one group, in the order of their entities.
fn group<T>(all: impl Iterator<Item = (Key, Entity, T)>) -> Vec<(Key, Entity, T)> {
    let mut all: Vec<_> = all.collect();
    all.sort_unstable_by_key(|(key, entity, _)| (*key, *entity));
    all
}

/// Decides whose turn it is to attack.
pub(crate) fn turns(
    mut commands: Commands,
    mut all: Query<(Entity, &Squad, &mut Attack)>,
    time: Res<TickTime>,
) {
    if all.is_empty() {
        return;
    }
    let delta = time.delta.as_secs_f32();
    for (entity, _, mut attack) in &mut all {
        attack.asked += delta;
        attack.since += delta;
        if attack.asked > ASKED {
            commands.entity(entity).remove::<Attack>();
        }
    }
    let asks = all.iter().filter(|(.., a)| a.asked <= ASKED);
    let asks = group(asks.map(|(entity, squad, a)| ((squad.id(), a.who), entity, *a)));
    for group in asks.chunk_by(|a, b| a.0 == b.0) {
        let most = group.iter().map(|(.., a)| a.most).max().unwrap_or(1);
        let mut free = most;
        let mut waits: Vec<_> = group.iter().filter(|(.., a)| !a.may).collect();
        // Whoever has waited the longest is the next.
        waits.sort_by(|a, b| b.2.since.total_cmp(&a.2.since));
        let mut left = waits.len();
        let mut set = |entity: Entity, may: bool| {
            if let Ok((_, _, mut attack)) = all.get_mut(entity) {
                (attack.may, attack.since) = (may, 0.0);
            }
        };
        for (_, entity, attack) in group.iter().filter(|(.., a)| a.may) {
            if free == 0 || (attack.since > TURN && left > 0) {
                set(*entity, false);
                left = left.saturating_sub(1);
            } else {
                free -= 1;
            }
        }
        for (_, entity, _) in waits.iter().take(usize::from(free)) {
            set(*entity, true);
        }
    }
}

/// Gives those who surround somebody places with the same room between them.
pub(crate) fn rings(
    mut commands: Commands,
    mut all: Query<(Entity, &Squad, &mut Ring, &Sector, &Transform)>,
    places: Query<(&Sector, &Transform)>,
    time: Res<TickTime>,
    mut wait: Local<f32>,
) {
    if all.is_empty() {
        return;
    }
    let delta = time.delta.as_secs_f32();
    let mut is_new = false;
    for (entity, _, mut ring, ..) in &mut all {
        ring.asked += delta;
        is_new |= ring.angle.is_none();
        if ring.asked > ASKED {
            commands.entity(entity).remove::<Ring>();
            is_new = true;
        }
    }
    *wait -= delta;
    if *wait > 0.0 && !is_new {
        return;
    }
    *wait = RING;
    let asks = all.iter().filter(|(_, _, r, ..)| r.asked <= ASKED);
    let asks = asks.filter_map(|(entity, squad, ring, sector, transform)| {
        let (there, at) = places.get(ring.who).ok()?;
        let way = sector.way_from(*there) + transform.translation - at.translation;
        Some(((squad.id(), ring.who), entity, way.x.atan2(way.z)))
    });
    let mut asks = group(asks);
    for group in asks.chunk_by_mut(|a, b| a.0 == b.0) {
        // Everybody takes the place that is the nearest without crossing others.
        group.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.1.cmp(&b.1)));
        let each = TAU / group.len() as f32;
        let ways = group.iter().enumerate();
        let sum = ways.fold(Vec2::ZERO, |sum, (i, (.., angle))| {
            sum + Vec2::from_angle(angle - each * i as f32)
        });
        let first = if sum.length_squared() > 1e-6 {
            sum.to_angle()
        } else {
            group[0].2
        };
        for (i, (_, entity, _)) in group.iter().enumerate() {
            if let Ok((_, _, mut ring, ..)) = all.get_mut(*entity) {
                ring.angle = Some(first + each * i as f32);
            }
        }
    }
}

/// Gives those who walk behind somebody a place, and closes gaps.
pub(crate) fn ranks(
    mut commands: Commands,
    mut all: Query<(Entity, Option<&Squad>, &mut Rank)>,
    time: Res<TickTime>,
) {
    if all.is_empty() {
        return;
    }
    let delta = time.delta.as_secs_f32();
    for (entity, _, mut rank) in &mut all {
        rank.asked += delta;
        if rank.asked > ASKED {
            commands.entity(entity).remove::<Rank>();
        }
    }
    let asks = all.iter().filter(|(.., r)| r.asked <= ASKED);
    // Whoever follows the same leader is in the same formation, in a squad or not.
    let asks = asks.map(|(entity, _, r)| ((0, r.who), entity, r.seat.unwrap_or(u16::MAX)));
    let mut asks = group(asks);
    for group in asks.chunk_by_mut(|a, b| a.0 == b.0) {
        group.sort_by_key(|(_, entity, seat)| (*seat, *entity));
        for (i, (_, entity, _)) in group.iter().enumerate() {
            if let Ok((.., mut rank)) = all.get_mut(*entity) {
                (rank.seat, rank.of) = (Some(i as u16), group.len() as u16);
            }
        }
    }
}
