//! Seeing, hearing and remembering.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use ae_gem_physics::{Footing, Look, Physics};
use astra_engine::ecs::entity::Entities;
use astra_engine::ecs::tasks::{ComputeTaskPool, TaskPool};
use astra_engine::prelude::*;
use astra_engine::script::tell;

use crate::danger::Dangers;
use crate::relations::{Relation, Sides};

/// How often somebody looks around, in seconds.
const LOOK: f32 = 0.1;
/// The most that somebody remembers at a time.
const MOST: usize = 12;
/// The most others that somebody looks at closely each time.
const CLOSELY: usize = 6;
/// The side of a square in which others are looked up, in metres.
const SQUARE: f32 = 8.0;
/// Fewer than this many are looked at one by one.
const FEW: usize = 32;
/// After this many seconds, anger is half as much.
const COOLS: f32 = 10.0;
/// Less anger than this is none.
const CALM: f32 = 0.02;
/// The most noises of a tick.
const LOUDEST: usize = 256;

/// On whose side somebody is. Those with [`Senses`] notice whoever is on another side.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Transform)]
pub struct Side {
    name: Arc<str>,
    /// How well others see it: 1 as usual, 0.3 for somebody who sneaks, and 0 for nobody at all.
    pub visible: f32,
    id: u64,
}

impl Side {
    /// Somebody who is seen as usual.
    pub fn new(name: &str) -> Self {
        // FNV-1a, as everybody compares sides all the time.
        let id = name.bytes().fold(0xCBF2_9CE4_8422_2325, |id: u64, byte| {
            (id ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
        });
        Self {
            name: name.into(),
            visible: 1.0,
            id,
        }
    }

    /// The name of the side, such as "Monsters".
    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn id(&self) -> u64 {
        self.id
    }

    /// Whether both are on the same side.
    pub fn is_same(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

/// What somebody can see and hear. It fills their [`Memory`].
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Memory, Transform)]
pub struct Senses {
    /// How far it sees, in metres.
    pub sight: f32,
    /// How wide it sees, in degrees from the left to the right.
    pub angle: f32,
    /// Whoever comes this near is noticed at once and from behind too, unless a wall is between.
    pub near: f32,
    /// How high its eyes are above its middle, in metres.
    pub eyes: f32,
    /// How many seconds it takes until it is sure of somebody who stands right before it. Far
    /// away it takes up to three times as long.
    pub doubt: f32,
    /// How well it hears: 1 as usual, 0 for nothing.
    pub hearing: f32,
    /// For how many seconds it remembers somebody whom it no longer notices.
    pub memory: f32,
}

impl Default for Senses {
    fn default() -> Self {
        Self {
            sight: 20.0,
            angle: 110.0,
            near: 1.5,
            eyes: 0.7,
            doubt: 0.4,
            hearing: 1.0,
            memory: 10.0,
        }
    }
}

/// How somebody was noticed last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum How {
    /// With their own eyes.
    Seen,
    /// By a noise.
    Heard,
    /// By being hurt or touched, with [`Aware::notice`](crate::Aware::notice).
    Felt,
    /// From a friend.
    Told,
}

/// What somebody knows about another one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Known {
    /// Whom.
    pub who: Entity,
    /// Where they were noticed last.
    pub place: Position,
    /// How they moved then, in m/s. To search in the right direction, and to aim ahead.
    pub speed: Vec3,
    /// How sure it is, from 0 to 1. Only from 1 on it knows who that is. A noise gives a half.
    pub sure: f32,
    /// Whether it sees them at this moment.
    pub is_seen: bool,
    /// How it noticed them last.
    pub how: How,
    /// How many seconds ago that was.
    pub age: f32,
}

impl Known {
    /// Whether it knows who that is, and does not only suspect something.
    pub fn is_sure(&self) -> bool {
        self.sure >= 1.0
    }
}

/// What somebody with [`Senses`] knows about others.
#[derive(Component, Clone, Debug, Default)]
pub struct Memory {
    known: Vec<Known>,
    /// With whom it is angry, and how much.
    grudges: Vec<(Entity, f32)>,
    /// The danger that it has noticed.
    pub(crate) fear: Option<Entity>,
}

impl Memory {
    /// Everybody it knows something about, in no order.
    pub fn all(&self) -> &[Known] {
        &self.known
    }

    /// What it knows about somebody.
    pub fn of(&self, who: Entity) -> Option<&Known> {
        self.known.iter().find(|k| k.who == who)
    }

    /// How angry it is with somebody, from 0 on.
    pub fn anger(&self, who: Entity) -> f32 {
        let own = self.grudges.iter().find(|(other, _)| *other == who);
        own.map_or(0.0, |(_, much)| *much)
    }

    /// Makes it more angry with somebody, or less with a number below 0. Of its own, anger halves
    /// every 10 seconds.
    pub fn provoke(&mut self, who: Entity, much: f32) {
        let new = (self.anger(who) + much).clamp(0.0, 1e6);
        self.grudges.retain(|(other, _)| *other != who);
        if new.is_nan() || new < CALM {
            return;
        }
        if self.grudges.len() >= MOST {
            // The smallest grudge makes room.
            let all = self.grudges.iter().enumerate();
            let least = all.min_by(|a, b| a.1.1.total_cmp(&b.1.1)).map(|(i, _)| i);
            self.grudges.swap_remove(least.unwrap_or(0));
        }
        self.grudges.push((who, new));
    }

    /// The enemy that matters most: one it is sure of, better seen than remembered, and the
    /// nearest of them to a place. With an anger of 1, somebody matters like one who is half as
    /// far away, with 2 like one a third as far away, and so on.
    pub fn foe(&self, from: Position) -> Option<&Known> {
        let sure = self.known.iter().filter(|k| k.is_sure());
        sure.min_by(|a, b| {
            let far = |k: &Known| (k.place - from).length() / (1.0 + self.anger(k.who));
            let seen = b.is_seen.cmp(&a.is_seen);
            seen.then(far(a).total_cmp(&far(b)))
        })
    }

    /// What it has noticed last without being sure, such as a noise. Worth a look.
    pub fn suspicion(&self) -> Option<&Known> {
        let unsure = self.known.iter().filter(|k| !k.is_sure());
        unsure.min_by(|a, b| a.age.total_cmp(&b.age).then(b.sure.total_cmp(&a.sure)))
    }

    /// Forgets somebody, for example when nobody is where they were seen last.
    pub fn forget(&mut self, who: Entity) {
        self.known.retain(|k| k.who != who);
    }

    /// Learns something. What it is sure of stays so.
    pub fn learn(&mut self, new: Known) {
        if let Some(old) = self.known.iter_mut().find(|k| k.who == new.who) {
            // What it sees itself is better than what it hears or is told.
            if old.is_seen && !new.is_seen || old.is_sure() && new.age > old.age {
                old.sure = old.sure.max(new.sure);
                return;
            }
            *old = Known {
                sure: old.sure.max(new.sure),
                ..new
            };
            return;
        }
        if self.known.len() >= MOST {
            // The least sure one makes room, or the one that was noticed longest ago.
            let worth = |k: &Known| (k.is_seen, k.is_sure(), -k.age);
            let least = (0..self.known.len()).min_by(|a, b| {
                let (a, b) = (worth(&self.known[*a]), worth(&self.known[*b]));
                a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal)
            });
            self.known.swap_remove(least.unwrap_or(0));
        }
        self.known.push(new);
    }
}

/// Said to the scripts of somebody who is now sure of an enemy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Noticed(pub Entity);

/// Said to the scripts of somebody who has forgotten an enemy that it was sure of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Forgotten(pub Entity);

/// Something that can be heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise {
    /// Who made it.
    pub who: Entity,
    /// Where.
    pub place: Position,
    /// How far away it is heard, in metres. Behind walls it is half as far.
    pub reach: f32,
}

/// The noises of this tick. They are heard in the next one.
#[derive(Resource, Clone, Debug, Default)]
pub struct Noises(pub Vec<Noise>);

/// Somebody who can be noticed.
struct Someone {
    who: Entity,
    /// Seen from the base.
    at: Vec3,
    visible: f32,
}

/// All of one side, by their place.
#[derive(Default)]
struct Team {
    all: Vec<Someone>,
    squares: HashMap<[i32; 2], Vec<u32>>,
}

fn square(at: Vec3) -> [i32; 2] {
    [at.x, at.z].map(|v| (v / SQUARE).floor() as i32)
}

impl Team {
    /// Looks at everybody up to some distance.
    fn near<'t>(&'t self, at: Vec3, reach: f32, mut each: impl FnMut(&'t Someone, f32)) {
        let mut look = |one: &'t Someone| {
            let far = one.at.distance_squared(at);
            if far <= reach * reach {
                each(one, far);
            }
        };
        let [low, high] = [-reach, reach].map(|r| square(at + Vec3::new(r, 0.0, r)));
        let count = (i64::from(high[0]) - i64::from(low[0]) + 1).max(1)
            * (i64::from(high[1]) - i64::from(low[1]) + 1).max(1);
        if self.squares.is_empty() || count >= self.squares.len() as i64 {
            self.all.iter().for_each(look);
            return;
        }
        for z in low[1]..=high[1] {
            for x in low[0]..=high[0] {
                let some = self.squares.get(&[x, z]);
                for i in some.into_iter().flatten() {
                    look(&self.all[*i as usize]);
                }
            }
        }
    }
}

/// The nearest few of many.
struct Few<'t> {
    all: [Option<(f32, &'t Someone)>; CLOSELY],
}

impl<'t> Few<'t> {
    fn add(&mut self, worth: f32, one: &'t Someone) {
        let mut new = Some((worth, one));
        for old in &mut self.all {
            let is_nearer = |old: &(f32, _)| new.as_ref().is_some_and(|n| n.0 < old.0);
            if old.as_ref().is_none_or(is_nearer) {
                std::mem::swap(old, &mut new);
            }
            if new.is_none() {
                return;
            }
        }
    }
}

type Others = (Entity, &'static Side, &'static Sector, &'static Transform);
type Minds = (
    Entity,
    Ref<'static, Senses>,
    &'static mut Memory,
    Option<&'static Side>,
    Option<&'static Footing>,
    &'static Sector,
    &'static Transform,
);

/// What scripts have to be told: who, about whom, and whether it is noticed or forgotten.
#[derive(Resource, Default)]
pub(crate) struct News(Mutex<Vec<(Entity, Entity, bool)>>);

/// Looks at the world with the eyes of one.
struct Looks<'a> {
    physics: Option<&'a Physics>,
    own: Entity,
    eye: Position,
}

impl Looks<'_> {
    /// Whether nothing that stays is between its eye and a place.
    fn is_clear(&self, to: Position, who: Entity) -> bool {
        let Some(physics) = self.physics else {
            return true;
        };
        let way = to - self.eye;
        let look = Look {
            only_still: true,
            ..Look::except(self.own)
        };
        let hit = physics.ray(self.eye, way, way.length(), &look);
        hit.is_none_or(|hit| hit.entity == who)
    }

    /// Whether it sees the middle or the head of somebody.
    fn sees(&self, middle: Position, who: Entity) -> bool {
        self.is_clear(middle, who) || {
            let bounds = self.physics.and_then(|p| p.bounds(who));
            bounds.is_some_and(|[_, high]| {
                let up = (high - middle).y - 0.1;
                up > 0.1 && self.is_clear(middle + Vec3::Y * up, who)
            })
        }
    }
}

#[derive(Default)]
pub(crate) struct Teams(HashMap<u64, Team>);

impl Teams {
    fn sort(&mut self, base: Position, others: &Query<'_, '_, Others>) {
        for team in self.0.values_mut() {
            team.all.clear();
            if team.squares.len() > 4096 {
                team.squares.clear();
            }
            team.squares.values_mut().for_each(Vec::clear);
        }
        for (who, side, sector, transform) in others {
            let visible = side.visible.clamp(0.0, 1.0);
            let at = Position::new(*sector, transform.translation) - base;
            if visible > 0.0 && at.is_finite() {
                let team = self.0.entry(side.id).or_default();
                team.all.push(Someone { who, at, visible });
            }
        }
        for team in self.0.values_mut() {
            if team.all.len() < FEW {
                team.squares.clear();
                continue;
            }
            for (i, one) in team.all.iter().enumerate() {
                let square = team.squares.entry(square(one.at)).or_default();
                square.push(i as u32);
            }
        }
    }
}

#[expect(clippy::too_many_arguments, reason = "a system asks for what it needs")]
pub(crate) fn sense(
    others: Query<'_, '_, Others>,
    mut minds: Query<'_, '_, Minds>,
    physics: Option<Res<Physics>>,
    mut noises: ResMut<Noises>,
    entities: &Entities,
    time: Res<TickTime>,
    news: Res<News>,
    (dangers, sides): (Res<Dangers>, Res<Sides>),
    mut teams: Local<Teams>,
) {
    let delta = time.delta.as_secs_f32();
    if minds.is_empty() || delta <= 0.0 {
        noises.0.clear();
        return;
    }
    let base = others.iter().next();
    let base = base.map_or(Position::default(), |(.., sector, at)| {
        Position::new(*sector, at.translation)
    });
    teams.sort(base, &others);
    let teams = &*teams;
    let physics = physics.as_deref();
    noises.0.truncate(LOUDEST);
    let whose = |who| others.get(who).ok().map(|(_, side, ..)| side.id);
    let loud: Vec<(Noise, Option<u64>)> = noises.0.drain(..).map(|n| (n, whose(n.who))).collect();
    // Everybody has a turn of their own, so that no tick has more to do than others.
    let turns = (LOOK / delta).round().max(1.0) as u64;
    let step = turns as f32 * delta;
    let cools = 0.5_f32.powf(step / COOLS);
    let sides = &*sides;
    // Whether it fights somebody of a side. In peace, it is only against those who made it angry.
    let fights = |own: Option<u64>, other: u64, who: Option<Entity>, memory: &Memory| {
        let Some(own) = own else { return true };
        match sides.between(own, other) {
            Relation::Enemies => true,
            Relation::Friends => false,
            Relation::Peace => {
                who.map_or(!memory.grudges.is_empty(), |who| memory.anger(who) > 0.0)
            }
        }
    };
    ComputeTaskPool::get_or_init(TaskPool::default);
    minds.par_iter_mut().for_each(
        |(own, senses, mut memory, side, footing, sector, transform)| {
            // Physics learns only at the end of this tick about walls that came with it.
            if senses.is_added() {
                return;
            }
            let middle = Position::new(*sector, transform.translation);
            let looks = Looks {
                physics,
                own,
                eye: middle + Vec3::Y * (senses.eyes - footing.map_or(0.0, Footing::low)),
            };
            let side = side.map(|s| s.id);
            for (noise, whose) in &loud {
                let far = (noise.place - middle).length();
                let reach = noise.reach * senses.hearing;
                let is_heard = noise.who != own
                    && whose.is_none_or(|whose| fights(side, whose, Some(noise.who), &memory))
                    && far <= reach
                    && (far <= reach / 2.0 || looks.is_clear(noise.place, noise.who));
                if is_heard {
                    memory.learn(Known {
                        who: noise.who,
                        place: noise.place,
                        speed: Vec3::ZERO,
                        sure: 0.5,
                        is_seen: false,
                        how: How::Heard,
                        age: 0.0,
                    });
                }
            }
            if u64::from(own.index_u32()) % turns != time.tick % turns {
                return;
            }
            if !dangers.0.is_empty() || memory.fear.is_some() {
                let fear = dangers.noticed(memory.fear, middle, |threat| {
                    let near = threat.reach.min(4.0);
                    (threat.place - middle).length() < near
                        || looks.is_clear(threat.place, threat.who)
                });
                memory.fear = fear;
            }
            let mut few = Few {
                all: [None; CLOSELY],
            };
            let ahead = (transform.rotation * Vec3::NEG_Z).with_y(0.0);
            let ahead = ahead.normalize_or(Vec3::NEG_Z);
            let wide = (senses.angle.clamp(0.0, 360.0) / 2.0).to_radians().cos();
            let own_at = middle - base;
            let reach = senses.sight.max(senses.near);
            let foes = teams
                .0
                .iter()
                .filter(|(id, _)| fights(side, **id, None, &memory));
            for (id, team) in foes {
                let is_peace = side.is_some_and(|own| sides.between(own, *id) != Relation::Enemies);
                team.near(own_at, reach, |one, far| {
                    if is_peace && memory.anger(one.who) <= 0.0 {
                        return;
                    }
                    let is_near = far <= senses.near * senses.near;
                    let sight = senses.sight * one.visible;
                    let way = (one.at - own_at).with_y(0.0);
                    let is_ahead = way.dot(ahead) >= wide * way.length();
                    if one.who == own || !is_near && !(far <= sight * sight && is_ahead) {
                        return;
                    }
                    // It keeps an eye on those that it knows.
                    let is_known = memory.of(one.who).is_some();
                    few.add(if is_known { far - 1e9 } else { far }, one);
                });
            }
            if !memory.grudges.is_empty() {
                memory.grudges.retain_mut(|(who, much)| {
                    *much *= cools;
                    *much >= CALM && entities.contains(*who)
                });
            }
            if memory.known.is_empty() && few.all[0].is_none() {
                return;
            }
            let say = |who, is_new| {
                let mut news = news.0.lock().unwrap_or_else(PoisonError::into_inner);
                news.push((own, who, is_new));
            };
            for known in &mut memory.known {
                known.is_seen = false;
                known.age += step;
                if !known.is_sure() {
                    known.sure -= step / senses.memory.max(step) * 0.5;
                }
            }
            for (_, one) in few.all.into_iter().flatten() {
                let place = base + one.at;
                if !looks.sees(place, one.who) {
                    continue;
                }
                let far = one.at.distance(own_at);
                let quick = 1.0 - 2.0 / 3.0 * (far / senses.sight.max(1e-3)).min(1.0);
                let more = if far <= senses.near || senses.doubt <= 0.0 {
                    1.0
                } else {
                    step / senses.doubt * quick * one.visible
                };
                let old = memory.of(one.who).copied();
                let sure = old.map_or(0.0, |k| k.sure.max(0.0));
                let speed = old.filter(|k| k.how == How::Seen && k.age <= step * 1.5);
                let speed = speed.map_or(Vec3::ZERO, |k| (place - k.place) / k.age);
                memory.learn(Known {
                    who: one.who,
                    place,
                    speed,
                    sure: (sure + more).min(1.0),
                    is_seen: true,
                    how: How::Seen,
                    age: 0.0,
                });
                if sure < 1.0 && sure + more >= 1.0 {
                    say(one.who, true);
                }
            }
            if !sides.is_simple() {
                // Whoever is no longer an enemy is left alone.
                let Memory { known, grudges, .. } = &mut *memory;
                known.retain(|k| {
                    let (Some(own), Some(other)) = (side, whose(k.who)) else {
                        return true;
                    };
                    let stays = match sides.between(own, other) {
                        Relation::Enemies => true,
                        Relation::Friends => false,
                        Relation::Peace => grudges.iter().any(|(who, _)| *who == k.who),
                    };
                    if !stays && k.is_sure() {
                        say(k.who, false);
                    }
                    stays
                });
            }
            memory.known.retain(|k| {
                // A noise can be of something that is gone, and is still worth a look.
                let is_there = k.how == How::Heard && !k.is_sure() || entities.contains(k.who);
                let stays = is_there && k.age <= senses.memory && k.sure > 0.0;
                if !stays && k.is_sure() {
                    say(k.who, false);
                }
                stays
            });
        },
    );
}

/// Tells the scripts whom they have noticed.
pub(crate) fn spread(world: &mut World) {
    let mut news = world.resource_mut::<News>();
    let news = news.0.get_mut().unwrap_or_else(PoisonError::into_inner);
    if news.is_empty() {
        return;
    }
    let mut all = std::mem::take(news);
    // Threads have written it in any order.
    all.sort_unstable();
    for (own, who, is_new) in all {
        if is_new {
            tell(world, Some(own), Noticed(who));
        } else {
            tell(world, Some(own), Forgotten(who));
        }
    }
}
