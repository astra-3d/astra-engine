//! Decides how hard a game is at a moment: it lets the tension rise, and gives a rest after it.

use std::sync::Arc;

use ae_gem_navigation::Paths;
use ae_gem_physics::{Look, Physics};
use astra_engine::ecs::entity::EntityHashMap;
use astra_engine::prelude::*;
use astra_engine::script::tell;

use crate::sense::{Memory, Side};

/// How often it counts who sees whom, in ticks.
const COUNT: u64 = 12;
/// How much one enemy close by adds in a second, and how much all of them do at most.
const EACH: f32 = 0.05;
const ALL: f32 = 0.25;
/// How much stress goes away in a second without enemies, and how soon that begins.
const EASES: f32 = 0.06;
const CALM: f32 = 2.0;
/// How long the worst goes on, in seconds.
const PEAK: f32 = 4.0;
/// A rest is only over when nobody has more stress than this.
const RESTED: f32 = 0.35;
/// How many places it looks at to find a hidden one.
const LOOKS: usize = 48;

/// How hard-pressed somebody is, from 0 to 1. Put it on players, so that a [`Director`] knows
/// how they are doing.
///
/// It rises with each enemy who has noticed them and is near, and falls when nobody has. Scripts
/// add to it with [`Directs::add_stress`], such as when they are hurt.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
#[require(Transform)]
pub struct Stress {
    level: f32,
    /// How much it rises in a second.
    rises: f32,
    /// How long nobody has been after them, in seconds.
    calm: f32,
}

impl Stress {
    /// How hard-pressed they are, from 0 to 1.
    pub fn level(&self) -> f32 {
        self.level
    }

    /// Adds some, or takes some away if it is less than 0.
    pub fn add(&mut self, amount: f32) {
        if amount.is_finite() {
            self.level = (self.level + amount).clamp(0.0, 1.0);
        }
    }
}

/// What a [`Director`] does at a moment. It says each new one to the scripts on its object, for
/// example for the music.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Phase {
    /// More and more enemies.
    #[default]
    Rise,
    /// The players have as much as they can stand.
    Peak,
    /// Nobody new comes.
    Rest,
}

/// Leads a game by how hard-pressed the players are, the ones with [`Stress`].
///
/// It makes no enemies. A script asks how many may come, and makes them:
///
/// ```
/// use ae_gem_ai::Directs;
/// use astra_engine::prelude::*;
///
/// script! {
///     /// Sends as many monsters as the director wants, from where nobody looks.
///     struct Lair {
///         monster: Pattern = Pattern::NONE,
///     }
/// }
///
/// impl Script for Lair {
///     fn start(&mut self, me: &mut Me) {
///         me.every(0.5, |lair: &mut Self, me| {
///             if me.room_for_more() == 0 {
///                 return;
///             }
///             if let Some(place) = me.hidden_place(12.0, 30.0) {
///                 me.spawn_pattern(&lair.monster, place.local + Vec3::Y);
///             }
///         });
///     }
/// }
/// ```
#[derive(Component, Clone, Debug, PartialEq)]
pub struct Director {
    side: Arc<str>,
    /// How many enemies there are at most at a time for players of usual skill. For good ones up
    /// to twice as many.
    pub most: u32,
    /// How long it takes until all of them may come, in seconds.
    pub rise: f32,
    /// How long nobody new comes after a peak, in seconds.
    pub rest: f32,
    /// How much stress is enough, from 0 to 1.
    pub enough: f32,
    /// It learns how good the players are, and makes it harder or easier.
    pub adapts: bool,
    phase: Phase,
    time: f32,
    skill: f32,
    alive: u32,
}

impl Director {
    /// One that counts everybody of a [`Side`] as an enemy of the players.
    pub fn new(side: &str) -> Self {
        Self {
            side: side.into(),
            most: 12,
            rise: 40.0,
            rest: 15.0,
            enough: 0.8,
            adapts: true,
            phase: Phase::Rise,
            time: 0.0,
            skill: 1.0,
            alive: 0,
        }
    }

    /// What it does now.
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// How good it thinks the players are: 1 as usual, from 0.5 to 2.
    pub fn skill(&self) -> f32 {
        self.skill
    }

    /// How many enemies there should be now.
    pub fn wanted(&self) -> u32 {
        let part = match self.phase {
            Phase::Rise => 0.3 + 0.7 * (self.time / self.rise.max(1e-3)).min(1.0),
            Phase::Peak | Phase::Rest => 0.0,
        };
        (self.most as f32 * part * self.skill).round() as u32
    }

    /// How many more may come now.
    pub fn room(&self) -> u32 {
        self.wanted().saturating_sub(self.alive)
    }

    fn turn(&mut self, phase: Phase) {
        (self.phase, self.time) = (phase, 0.0);
    }

    /// One tick. Tells whether something else begins.
    fn go_on(&mut self, stress: f32, delta: f32) -> bool {
        let before = self.phase;
        self.time += delta;
        match self.phase {
            Phase::Rise => {
                let rise = self.rise.max(1.0);
                if stress >= self.enough {
                    if self.adapts && self.time < rise * 0.6 {
                        self.skill = (self.skill * 0.85).max(0.5);
                    }
                    self.turn(Phase::Peak);
                } else if self.adapts && self.time > rise * 1.2 {
                    // They stand all that comes.
                    self.skill = (self.skill + 0.3 * delta / rise).min(2.0);
                }
            }
            Phase::Peak if self.time >= PEAK => self.turn(Phase::Rest),
            Phase::Rest if self.time >= self.rest && stress <= RESTED.min(self.enough) => {
                self.turn(Phase::Rise);
            }
            Phase::Peak | Phase::Rest => {}
        }
        before != self.phase
    }
}

type Players = (
    Entity,
    &'static mut Stress,
    &'static Sector,
    &'static Transform,
);

/// Counts who is after the players.
pub(crate) fn strain(
    mut players: Query<Players>,
    minds: Query<(&Memory, &Sector, &Transform)>,
    time: Res<TickTime>,
) {
    if players.is_empty() {
        return;
    }
    let delta = time.delta.as_secs_f32();
    if time.tick.is_multiple_of(COUNT) {
        let mut sums: EntityHashMap<f32> = players.iter().map(|p| (p.0, 0.0)).collect();
        for (memory, sector, transform) in &minds {
            let seen = memory.all().iter().filter(|k| k.is_seen && k.is_sure());
            for known in seen {
                if let Some(sum) = sums.get_mut(&known.who) {
                    let at = Position::new(*sector, transform.translation);
                    *sum += EACH * 2.0 / (1.0 + (known.place - at).length() / 6.0);
                }
            }
        }
        for (who, mut stress, ..) in &mut players {
            stress.rises = sums.get(&who).copied().unwrap_or(0.0).min(ALL);
        }
    }
    for (_, mut stress, ..) in &mut players {
        if stress.rises > 0.0 {
            stress.calm = 0.0;
            let more = stress.rises * delta;
            stress.add(more);
        } else {
            stress.calm += delta;
            if stress.calm > CALM {
                stress.add(-EASES * delta);
            }
        }
    }
}

/// Lets every director go on, and tells its scripts what begins.
pub(crate) fn direct(world: &mut World) {
    let mut directors = world.query::<(Entity, &mut Director)>();
    if directors.iter(world).next().is_none() {
        return;
    }
    let delta = world.resource::<TickTime>().delta.as_secs_f32();
    let mut players = world.query::<&Stress>();
    let stress = players.iter(world).map(Stress::level);
    let stress = stress.fold(0.0, f32::max);
    let mut count: std::collections::HashMap<Arc<str>, u32> = std::collections::HashMap::new();
    for (_, director) in directors.iter(world) {
        count.insert(director.side.clone(), 0);
    }
    for side in world.query::<&Side>().iter(world) {
        if let Some(count) = count.get_mut(side.name()) {
            *count += 1;
        }
    }
    let mut news = Vec::new();
    for (entity, mut director) in directors.iter_mut(world) {
        director.alive = count.get(&director.side).copied().unwrap_or(0);
        if director.go_on(stress, delta) {
            news.push((entity, director.phase));
        }
    }
    for (entity, phase) in news {
        tell(world, Some(entity), phase);
    }
}

/// Leading a game, for [`Me`].
pub trait Directs {
    /// Adds to the [`Stress`] of this object, such as 0.2 for a hit.
    fn add_stress(&mut self, amount: f32);
    /// How hard-pressed this object is, from 0 to 1.
    fn stress(&self) -> f32;
    /// How many more enemies the [`Director`] on this object wants now.
    fn room_for_more(&self) -> u32;
    /// What the [`Director`] on this object does now.
    fn phase(&self) -> Option<Phase>;
    /// A place on the ground that no player sees, between two distances from them, up to 40 m, and
    /// from where one can walk to them. By chance another one each time. Nothing if none was
    /// found, such as in an open field, and as long as the ground is not known yet.
    ///
    /// Not for every tick: looking 40 m far takes about four times as long as 20 m.
    fn hidden_place(&mut self, near: f32, far: f32) -> Option<Position>;
}

impl Directs for Me<'_> {
    fn add_stress(&mut self, amount: f32) {
        if let Some(mut stress) = self.get_mut::<Stress>() {
            stress.add(amount);
        }
    }

    fn stress(&self) -> f32 {
        self.get::<Stress>().map_or(0.0, Stress::level)
    }

    fn room_for_more(&self) -> u32 {
        self.get::<Director>().map_or(0, Director::room)
    }

    fn phase(&self) -> Option<Phase> {
        self.get::<Director>().map(Director::phase)
    }

    fn hidden_place(&mut self, near: f32, far: f32) -> Option<Position> {
        let world = self.world();
        let mut players = world.query::<Players>();
        let players: Vec<(Entity, Position)> = players
            .iter(world)
            .map(|(who, _, sector, at)| (who, Position::new(*sector, at.translation)))
            .collect();
        if players.is_empty() {
            return None;
        }
        let one = (self.random() * players.len() as f32) as usize;
        let first = self.random();
        let world = self.peek();
        let (who, _) = players[one.min(players.len() - 1)];
        let all = world.get_resource::<Paths>()?.around(world, who, far)?;
        let physics = world.get_resource::<Physics>()?;
        let look = Look {
            only_still: true,
            ..Look::default()
        };
        let is_hidden = |place: Position| {
            players.iter().all(|(_, player)| {
                let eye = *player + Vec3::Y * 0.7;
                (place - *player).length() >= near
                    && [0.9, 1.7].iter().all(|up| {
                        let way = place + Vec3::Y * *up - eye;
                        physics.ray(eye, way, way.length(), &look).is_some()
                    })
            })
        };
        let good: Vec<Position> = all
            .into_iter()
            .filter(|n| players.iter().all(|(_, p)| (n.place - *p).length() >= near))
            .map(|n| n.place)
            .collect();
        // Steps that have no common pattern with the rows of places.
        let count = good.len();
        let start = (first * count as f32) as usize;
        let step = (count as f32 * 0.618) as usize + 1;
        (0..LOOKS.min(count))
            .map(|i| good[(start + i * step) % count])
            .find(|place| is_hidden(*place))
    }
}
