//! Lets a film happen.

use std::sync::Arc;

use ae_gem_animation::{Performance, at, leave, leave_face, perform, perform_face};
use astra_engine::ecs::name::Name;
use astra_engine::look::Hidden;
use astra_engine::prelude::*;
use astra_engine::scene::{self, PartKinds, Value};
use astra_engine::script::{Waits, tell};

use crate::reel::is_on;
use crate::{Actor, Cue, FilmEnded, Reel, SEEN, Take, Who};

/// The part of [`FixedLast`] in which films move their objects.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Filming;

/// A film that an entity plays. It goes when the film is over.
#[derive(Component, Clone, Debug)]
pub struct Film {
    reel: Arc<Reel>,
    time: f64,
    runs: bool,
    /// Its first moment was not seen yet.
    is_fresh: bool,
    /// It has gone to another time, and not in the usual way.
    jumps: bool,
    /// How often it has done that.
    jumped: u32,
    /// Marks up to here were told.
    told: f64,
    /// It waits at its end.
    stays: bool,
    /// It was skipped, and does not begin again.
    skips: bool,
    stand: Stand,
}

/// Everything that a film holds.
#[derive(Clone, Debug, Default)]
struct Stand {
    /// For each actor.
    cast: Vec<Role>,
    /// Those whose scripts wait because of it.
    waits: Vec<Entity>,
    is_cast: bool,
    /// Another film, whose people these are not.
    old: Option<Arc<Reel>>,
}

#[derive(Clone, Debug, Default)]
struct Role {
    entity: Option<Entity>,
    /// Which movements its body and its face do.
    does: [Option<usize>; 2],
    place: Option<(Sector, Transform)>,
    settings: Vec<Option<Value>>,
}

impl Who {
    /// The entity of the object, for a film that `from` plays.
    pub fn find(&self, world: &mut World, from: Entity) -> Option<Entity> {
        let numbered = self.object.and_then(|id| scene::entity_of(world, from, id));
        let is_named = |entity| {
            let name = world.get::<Name>(entity);
            name.is_some_and(|n| n.as_str() == self.name)
        };
        if self.name.is_empty() || numbered.is_some_and(is_named) {
            return numbered;
        }
        let mut all = world.query::<(Entity, &Name)>();
        let mut all = all.iter(world);
        let named = all.find(|(_, name)| name.as_str() == self.name);
        named.map(|(entity, _)| entity).or(numbered)
    }
}

impl Film {
    /// A film from its beginning.
    pub fn new(reel: Arc<Reel>) -> Self {
        Self {
            reel,
            time: 0.0,
            runs: true,
            is_fresh: true,
            jumps: true,
            jumped: 0,
            told: -1.0,
            stays: false,
            skips: false,
            stand: Stand::default(),
        }
    }

    /// What is in it.
    pub fn reel(&self) -> &Arc<Reel> {
        &self.reel
    }

    /// At which second it is.
    pub fn time(&self) -> f32 {
        self.time as f32
    }

    /// Which second is seen between two ticks, where `fraction` of the time to the next one has
    /// passed. Things that move smoothly are there too.
    pub fn seen(&self, fraction: f32, tick: f32) -> f32 {
        let late = if self.runs && !self.is_fresh {
            (1.0 - fraction) * tick
        } else {
            0.0
        };
        (self.time as f32 - late).max(0.0)
    }

    /// Whether time goes on in it.
    pub fn runs(&self) -> bool {
        self.runs
    }

    /// Lets time go on, or stand still.
    pub fn run(&mut self, runs: bool) {
        self.runs = runs;
    }

    /// Lets it stand still at its end, instead of being over. That is for tools.
    pub fn stay(&mut self, stays: bool) {
        self.stays = stays;
    }

    /// Goes to a time. No marks are told on the way.
    pub fn seek(&mut self, seconds: f32) {
        if seconds.is_finite() {
            self.time = f64::from(seconds.clamp(0.0, self.reel.seconds));
            self.told = self.time - 1e-6;
            self.jump();
            // It is seen before it goes on.
            self.is_fresh = true;
        }
    }

    /// Goes to the end, and tells all marks on the way.
    pub fn skip(&mut self) {
        self.time = f64::from(self.reel.seconds);
        self.runs = true;
        (self.skips, self.is_fresh) = (true, false);
        self.jump();
    }

    fn jump(&mut self) {
        self.jumps = true;
        self.jumped = self.jumped.wrapping_add(1);
    }

    /// Goes up whenever time has jumped, so that sounds have to begin again.
    pub fn jumped(&self) -> u32 {
        self.jumped
    }

    /// Goes on with another film at the same time, as while somebody works on it. What the old
    /// one has moved goes back first.
    pub fn change(&mut self, reel: Arc<Reel>) {
        let old = std::mem::replace(&mut self.reel, reel);
        if self.stand.is_cast {
            self.stand.old.get_or_insert(old);
        }
        self.time = self.time.min(f64::from(self.reel.seconds));
        self.jump();
        self.is_fresh = true;
    }

    /// Ends the film of an entity where it is.
    pub fn end(world: &mut World, entity: Entity) {
        let film = world.get_entity_mut(entity).ok();
        if let Some(mut film) = film.and_then(|mut e| e.take::<Self>()) {
            let reel = film.stand.old.take().unwrap_or(film.reel);
            film.stand.release(world, &reel, reel.goes_back);
        }
    }
}

/// Everything about one moment.
#[derive(Clone, Copy)]
struct Now {
    time: f32,
    jumps: bool,
}

impl Stand {
    fn cast(&mut self, world: &mut World, reel: &Reel, from: Entity) {
        self.is_cast = true;
        self.cast.clear();
        for actor in &reel.actors {
            let entity = actor.who.find(world, from);
            let mut role = Role {
                entity,
                ..Role::default()
            };
            if let Some(entity) = entity {
                let own = world.entity(entity);
                let place = own.get_components::<(&Sector, &Transform)>().ok();
                role.place = place.map(|(s, t)| (*s, *t));
                let settings = actor.settings.iter();
                let now = |s: &crate::Setting| setting(world, entity, &s.part, &s.key);
                role.settings = settings.map(now).collect();
                if actor.waits {
                    for entity in scene::with_inside(world, entity) {
                        if world.get::<Waits>(entity).is_none() {
                            world.entity_mut(entity).insert(Waits);
                            self.waits.push(entity);
                        }
                    }
                }
            } else {
                log::warn!("the film has nobody for {:?}", actor.who.name);
            }
            self.cast.push(role);
        }
    }

    fn release(&mut self, world: &mut World, reel: &Reel, goes_back: bool) {
        for entity in self.waits.drain(..) {
            if let Ok(mut entity) = world.get_entity_mut(entity) {
                entity.remove::<Waits>();
            }
        }
        for (role, actor) in self.cast.drain(..).zip(&reel.actors) {
            let Some(entity) = role.entity.filter(|e| world.get_entity(*e).is_ok()) else {
                continue;
            };
            if let Some(take) = role.does[0].and_then(|i| actor.takes.get(i)) {
                leave(world, entity, take.fade);
            }
            if let Some(take) = role.does[1].and_then(|i| actor.faces.get(i)) {
                leave_face(world, entity, &take.motion, take.fade);
            }
            if !goes_back {
                continue;
            }
            if let Some(place) = role.place.filter(|_| actor.moves()) {
                world
                    .entity_mut(entity)
                    .insert((place.0, place.1, Smooth::default()));
            }
            for (old, set) in role.settings.into_iter().zip(&actor.settings) {
                if let Some(old) = old {
                    put(world, entity, (&set.part, &set.key), old);
                }
            }
        }
        self.is_cast = false;
    }

    fn act(&mut self, world: &mut World, reel: &Reel, now: Now) {
        for (role, actor) in self.cast.iter_mut().zip(&reel.actors) {
            let Some(entity) = role.entity else { continue };
            if world.get_entity(entity).is_err() {
                role.entity = None;
                continue;
            }
            if actor.moves() {
                actor.go(world, entity, now);
            }
            for set in &actor.settings {
                if let Some(value) = set.at(now.time) {
                    put(world, entity, (&set.part, &set.key), value);
                }
            }
            role.perform(world, entity, actor, now);
        }
    }
}

impl Role {
    fn perform(&mut self, world: &mut World, entity: Entity, actor: &Actor, now: Now) {
        for (i, takes) in [&actor.takes, &actor.faces].into_iter().enumerate() {
            let on = takes.iter().enumerate();
            let on = on.filter(|(_, t)| is_on(now.time, t.at, t.long));
            let on = on.max_by(|a, b| a.1.at.total_cmp(&b.1.at));
            let before = std::mem::replace(&mut self.does[i], on.map(|(i, _)| i));
            let is_other = before != self.does[i];
            if let Some(old) = before.and_then(|b| takes.get(b)).filter(|_| is_other) {
                let next = on.map(|(_, take)| &take.motion);
                let fade = if now.jumps { 0.0 } else { old.fade };
                if i == 1 && next != Some(&old.motion) {
                    leave_face(world, entity, &old.motion, fade);
                } else if i == 0 && on.is_none() {
                    leave(world, entity, fade);
                }
            }
            let Some((_, take)) = on else { continue };
            let does = take.at(now);
            if i == 0 {
                perform(world, entity, does);
            } else {
                perform_face(world, entity, does);
            }
        }
    }
}

impl Take {
    fn at(&self, now: Now) -> Performance<'_> {
        Performance {
            motion: &self.motion,
            at: now.time - self.at,
            speed: self.speed,
            fade: if now.jumps { 0.0 } else { self.fade },
            repeats: self.repeats,
        }
    }
}

impl Actor {
    /// Whether the film says where it is.
    fn moves(&self) -> bool {
        !(self.place.is_empty() && self.turn.is_empty() && self.size.is_empty())
    }

    fn go(&self, world: &mut World, entity: Entity, now: Now) {
        let mut own = world.entity_mut(entity);
        let Some(mut transform) = own.get::<Transform>().copied() else {
            return;
        };
        let before = (own.get::<Sector>().copied(), transform);
        let mut sector = before.0.unwrap_or_default();
        if let Some(place) = at(&self.place, now.time, None) {
            let place = Position::new(Sector::ORIGIN, place);
            (sector, transform.translation) = (place.sector, place.local);
        }
        if let Some(turn) = at(&self.turn, now.time, None) {
            transform.rotation = turn;
        }
        if let Some(size) = at(&self.size, now.time, None) {
            transform.scale = size;
        }
        if before != (Some(sector), transform) {
            own.insert((sector, transform));
        }
        // What moves in ticks is drawn between them, but not on the way of a jump.
        if now.jumps || !own.contains::<Smooth>() {
            own.insert(Smooth::default());
        }
    }
}

/// What a setting of an entity is now.
fn setting(world: &World, entity: Entity, part: &str, key: &str) -> Option<Value> {
    if (part, key) == SEEN {
        return Some(world.get::<Hidden>(entity).is_none().into());
    }
    let own = scene::part(world, entity, part)?;
    let own = own.settings.get(key).cloned();
    own.or_else(|| {
        let kind = world.get_resource::<PartKinds>()?.get(part)?;
        Some(kind.property(key)?.holds.default_value())
    })
}

fn put(world: &mut World, entity: Entity, (part, key): (&str, &str), value: Value) {
    if (part, key) == SEEN {
        let is_seen = value == Value::Switch(true);
        if world.get::<Hidden>(entity).is_none() == is_seen {
            return;
        }
        for entity in scene::with_inside(world, entity) {
            let mut entity = world.entity_mut(entity);
            if is_seen {
                entity.remove::<Hidden>();
            } else {
                entity.insert(Hidden);
            }
        }
        return;
    }
    let is_same =
        scene::part(world, entity, part).is_none_or(|own| own.settings.get(key) == Some(&value));
    if !is_same {
        scene::set(world, entity, part, key, value);
    }
}

/// Lets all films go on by a tick.
pub(crate) fn step(
    world: &mut World,
    films: &mut QueryState<Entity, With<Film>>,
    mut all: Local<Vec<Entity>>,
) {
    let tick = world.resource::<TickTime>().delta.as_secs_f64();
    all.extend(films.iter(world));
    for entity in all.drain(..) {
        // Its objects are in the same world.
        let Some(mut film) = world.get_mut::<Film>(entity) else {
            continue;
        };
        let mut stand = std::mem::take(&mut film.stand);
        let is_over = film.go_on(tick);
        let now = Now {
            time: film.time as f32,
            jumps: std::mem::take(&mut film.jumps),
        };
        let reel = Arc::clone(&film.reel);
        let marks = film.marks(is_over);
        if let Some(old) = stand.old.take() {
            stand.release(world, &old, true);
        }
        if !stand.is_cast {
            stand.cast(world, &reel, entity);
        }
        stand.act(world, &reel, now);
        for [from, to] in marks.into_iter().flatten() {
            let is_now = |at: f32| f64::from(at) > from && f64::from(at) <= to;
            for mark in reel.marks.iter().filter(|m| is_now(m.at)) {
                let name = mark.name.clone();
                tell(world, None, Cue { name, film: entity });
            }
        }
        if let Some(mut film) = world.get_mut::<Film>(entity) {
            film.stand = stand;
        }
        if is_over {
            Film::end(world, entity);
            tell(world, None, FilmEnded { film: entity });
        }
    }
}

impl Film {
    /// True if it is over then.
    fn go_on(&mut self, tick: f64) -> bool {
        if !self.runs {
            return false;
        }
        if std::mem::take(&mut self.is_fresh) {
            return false;
        }
        self.time += tick;
        let whole = f64::from(self.reel.seconds);
        if self.time < whole {
            return false;
        }
        if self.reel.repeats && !self.skips {
            self.time %= whole;
            self.jump();
            return false;
        }
        self.time = whole;
        if self.stays {
            self.runs = false;
        }
        !self.stays
    }

    /// The times whose marks are told now. Two if it has begun again.
    fn marks(&mut self, is_over: bool) -> [Option<[f64; 2]>; 2] {
        if !self.runs && !is_over {
            return [None; 2];
        }
        let before = std::mem::replace(&mut self.told, self.time);
        if self.time < before {
            let whole = f64::from(self.reel.seconds);
            return [Some([before, whole]), Some([-1.0, self.time])];
        }
        [Some([before, self.time]), None]
    }
}
