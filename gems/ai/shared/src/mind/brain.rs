//! Somebody who follows a behaviour: in which states it is, and what it does there.

use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

use super::file::{Begins, DEEPEST, Whose};
use super::kinds::{Acts, Job, MOST_SETTINGS, Now, Taken, Thing, place_of};
use super::ready::{Check, Read, Ready, ReadyWay, Set2};
use crate::plans::{Does, rise};

/// How much better another state has to be, so that nobody wavers between two.
const LOYALTY: f32 = 1.15;
/// How much a state without scores matters.
const USUAL: f32 = 0.5;
/// How often it looks whether another state is better, in seconds.
const RETHINK: f32 = 0.25;
/// The most ways that are gone in one tick, through states that do nothing.
const STEPS: usize = 4;
/// How many ways it remembers for whoever watches.
const TRAIL: usize = 12;

/// How a value is changed.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Change {
    To(Thing),
    By(f32),
}

impl Change {
    fn of(self, old: Thing) -> Thing {
        match self {
            Self::To(new) => new,
            Self::By(more) => (old.number() + more).into(),
        }
    }
}

/// What tasks can change.
#[derive(Debug, Default)]
pub(crate) struct Core {
    pub values: Vec<Thing>,
    /// What has happened since the last tick, as bits.
    fired: u64,
    /// What had happened when this tick began.
    heard: u64,
    who: Thing,
    home: Option<Position>,
    /// What a script has said about the task that it was asked to do.
    pub answer: Option<Does>,
    /// What has to change for others too.
    changes: Vec<(u16, Change)>,
}

fn limited(plan: &Ready, value: u16, thing: Thing) -> Thing {
    let own = &plan.values[usize::from(value)];
    match thing {
        Thing::Number(mut number) => {
            if let Some(low) = own.low {
                number = number.max(low);
            }
            if let Some(high) = own.high {
                number = number.min(high);
            }
            number.into()
        }
        thing => thing,
    }
}

impl Core {
    pub fn change(&mut self, plan: &Ready, value: u16, change: Change) {
        let old = &mut self.values[usize::from(value)];
        *old = limited(plan, value, change.of(*old));
        if plan.values[usize::from(value)].whose != Whose::Own {
            self.changes.push((value, change));
        }
    }

    pub fn fire(&mut self, plan: &Ready, name: &str, who: Thing) -> bool {
        let Some(event) = plan.events.iter().position(|e| **e == *name) else {
            return false;
        };
        self.fired |= 1 << event;
        self.who = who;
        true
    }
}

/// A task that goes on.
#[derive(Default)]
struct Run {
    seconds: f32,
    is_begun: bool,
    is_over: bool,
    memo: Option<Box<dyn Any + Send + Sync>>,
    /// For one that runs alone: what it is set to now, and what came of it the last time.
    waits: Option<Box<[Taken; MOST_SETTINGS]>>,
    result: Option<Does>,
}

/// What a state does.
#[derive(Default)]
struct Deck {
    at: usize,
    over: Option<Does>,
    runs: Vec<Run>,
}

/// A way that was gone.
#[derive(Clone, Copy, Debug)]
struct Gone {
    from: Option<u16>,
    to: u16,
    way: Option<u16>,
    when: f64,
}

pub(crate) struct Mind {
    /// That of its brain. None while it is used, as each count of an [`Arc`] would be a wait for
    /// all threads.
    plan: Option<Arc<Ready>>,
    pub core: Core,
    /// The states in which it is, from the outside to the inside.
    path: [u16; DEEPEST],
    /// How many of them there are. None before the first tick.
    count: usize,
    seconds: [f32; DEEPEST],
    /// Where it was before it came into each of them.
    before: [Option<u16>; DEEPEST],
    decks: [Deck; DEEPEST],
    /// In which state of each it was last, if that is of any use.
    last: Vec<u16>,
    wish: Option<u16>,
    rest: f32,
    time: f64,
    trail: Vec<Gone>,
    pub is_new: bool,
    /// Something waits to run alone.
    pub waits: bool,
}

impl Mind {
    fn new(plan: &Arc<Ready>) -> Self {
        Self {
            plan: Some(Arc::clone(plan)),
            core: Core {
                values: plan.first(),
                ..Core::default()
            },
            path: [0; DEEPEST],
            count: 0,
            seconds: [0.0; DEEPEST],
            before: [None; DEEPEST],
            decks: Default::default(),
            last: Vec::new(),
            wish: None,
            rest: 0.0,
            time: 0.0,
            trail: Vec::new(),
            is_new: false,
            waits: false,
        }
    }

    fn now(&self) -> Option<u16> {
        self.count.checked_sub(1).map(|i| self.path[i])
    }

    fn is_in(&self, plan: &Ready, state: u16) -> bool {
        let depth = usize::from(plan.states[usize::from(state)].depth);
        depth < self.count && self.path[depth] == state
    }

    /// Whether everything that the state at a depth does is over.
    fn over(&self, plan: &Ready, depth: usize) -> Option<Does> {
        let deck = &self.decks[depth];
        if depth + 1 >= self.count {
            return deck.over;
        }
        // What never ends only goes along with the states inside.
        let state = &plan.states[usize::from(self.path[depth])];
        let own = deck.over.or_else(|| {
            let last = state.does[deck.at..].iter().find(|t| !t.with_next);
            last.is_some_and(|t| t.kind.is_endless)
                .then_some(Does::Done)
        })?;
        let inner = &plan.states[usize::from(self.path[depth + 1])];
        let goes_on = matches!(state.begins, Begins::Best | Begins::Random);
        if own == Does::Failed || !inner.ways.is_empty() || goes_on {
            return (own == Does::Failed).then_some(own);
        }
        self.over(plan, depth + 1)
    }

    fn read(&self, plan: &Ready, depth: usize, read: Read, me: &mut One<'_>) -> Thing {
        let over = |is: fn(Does) -> bool| Thing::from(self.over(plan, depth).is_some_and(is));
        let there = |thing: Thing| match thing {
            Thing::Object(who) if me.get_of::<Transform>(who).is_none() => Thing::Nothing,
            thing => thing,
        };
        match read {
            Read::Fixed(number) => Thing::Number(number),
            Read::Own(value) => there(self.core.values[usize::from(value)]),
            Read::Fact(fact) => (plan.facts[usize::from(fact)].ask)(me),
            Read::Seconds => Thing::Number(self.seconds[depth]),
            Read::Over => over(|_| true),
            Read::Done => over(|does| does == Does::Done),
            Read::Failed => over(|does| does == Does::Failed),
            Read::Home => self.core.home.into(),
            Read::Nothing => Thing::Nothing,
            Read::Who => there(self.core.who),
        }
    }

    fn number(&self, plan: &Ready, depth: usize, read: Read, me: &mut One<'_>) -> f32 {
        self.read(plan, depth, read, me).number()
    }

    fn is_so(&self, plan: &Ready, depth: usize, check: &Check, me: &mut One<'_>) -> bool {
        match check {
            Check::Above(a, b) => {
                self.number(plan, depth, *a, me) > self.number(plan, depth, *b, me)
            }
            Check::Below(a, b) => {
                self.number(plan, depth, *a, me) < self.number(plan, depth, *b, me)
            }
            Check::On(it) => self.read(plan, depth, *it, me).is_on(),
            Check::Off(it) => !self.read(plan, depth, *it, me).is_on(),
            Check::Fired(event) => self.core.heard & (1 << event) != 0,
            Check::Any(all) => all.iter().any(|c| self.is_so(plan, depth, c, me)),
            Check::All(all) => all.iter().all(|c| self.is_so(plan, depth, c, me)),
            Check::None(all) => !all.iter().any(|c| self.is_so(plan, depth, c, me)),
        }
    }

    /// How much a state matters now.
    fn score(&self, plan: &Ready, state: u16, me: &mut One<'_>) -> f32 {
        let state = &plan.states[usize::from(state)];
        if state.score.is_empty() {
            return USUAL;
        }
        // It is asked before the state is on, so there are no seconds in it yet.
        let depth = usize::from(state.depth).min(self.count.saturating_sub(1));
        let parts = state.score.iter();
        parts.fold(1.0, |all, (of, from, to)| {
            all * rise(self.number(plan, depth, *of, me), *from, *to)
        })
    }

    fn best(
        &self,
        plan: &Ready,
        all: &[u16],
        me: &mut One<'_>,
        worth: impl Fn(u16, f32) -> f32,
    ) -> Option<u16> {
        let mut best = None;
        for state in all {
            let score = worth(*state, self.score(plan, *state, me));
            if score > 0.0 && best.is_none_or(|(_, most)| score > most) {
                best = Some((*state, score));
            }
        }
        best.map(|(state, _)| state)
    }

    fn choose(
        &self,
        plan: &Ready,
        all: &[u16],
        (begins, outer): (Begins, usize),
        me: &mut One<'_>,
    ) -> u16 {
        match begins {
            Begins::First => all[0],
            Begins::Best => self.best(plan, all, me, |_, s| s).unwrap_or(all[0]),
            Begins::Random => any(all, me),
            Begins::Last => {
                let last = self.last.get(outer).copied();
                last.filter(|l| *l != u16::MAX).unwrap_or(all[0])
            }
        }
    }

    /// Runs a task of a state, or only what comes at its end.
    fn act(
        &mut self,
        plan: &Ready,
        depth: usize,
        task: usize,
        run: &mut Run,
        leaves: bool,
        me: &mut One<'_>,
    ) -> Does {
        let task = &plan.states[usize::from(self.path[depth])].does[task];
        if leaves && task.kind.leaves.is_none() {
            return Does::Done;
        }
        if let (Acts::Alone(_), false) = (&task.kind.acts, leaves)
            && let Some(result) = run.result.take()
            && result != Does::Busy
        {
            return result;
        }
        let mut taken = [Now::NONE; MOST_SETTINGS];
        for (now, set) in taken.iter_mut().zip(&task.set) {
            *now = match set {
                Set2::Fixed(fixed) => Now::Fixed(fixed),
                Set2::Number(read, low, high) => {
                    let number = self.number(plan, depth, *read, me);
                    Now::Read(number.clamp(*low, *high).into(), None)
                }
                Set2::Target(read) => {
                    let thing = self.read(plan, depth, *read, me);
                    Now::Read(thing, place_of(me, thing))
                }
            };
        }
        if let (Acts::Alone(_), false) = (&task.kind.acts, leaves) {
            run.waits = Some(Box::new(taken.map(Now::keep)));
            self.waits = true;
            return Does::Busy;
        }
        let mut job = Job {
            settings: task.kind.settings,
            taken,
            core: &mut self.core,
            names: plan,
            memo: &mut run.memo,
            seconds: run.seconds,
            is_first: !run.is_begun,
        };
        if leaves {
            if let Some(leave) = &task.kind.leaves {
                leave(me, &mut job);
            }
            return Does::Done;
        }
        let Acts::Crowd(act) = &task.kind.acts else {
            return Does::Busy;
        };
        let does = act(me, &mut job);
        run.is_begun = true;
        does
    }

    /// Ends the tasks of a state that go on.
    fn end(&mut self, plan: &Ready, depth: usize, me: &mut One<'_>) {
        let mut runs = std::mem::take(&mut self.decks[depth].runs);
        let first = self.decks[depth].at;
        for (i, run) in runs.iter_mut().enumerate() {
            if run.is_begun && !run.is_over {
                self.act(plan, depth, first + i, run, true, me);
            }
        }
        runs.clear();
        self.decks[depth].runs = runs;
    }

    /// Goes on with what a state does.
    fn work(&mut self, plan: &Ready, depth: usize, delta: f32, me: &mut One<'_>) {
        let state = &plan.states[usize::from(self.path[depth])];
        // Several short ones can come in one tick, but nothing goes round for ever.
        for _ in 0..state.does.len() {
            let deck = &mut self.decks[depth];
            if deck.over.is_some() {
                return;
            }
            let first = deck.at;
            let last = state.does[first..].iter().position(|t| !t.with_next);
            let last = last.map_or(state.does.len() - 1, |i| first + i);
            let mut runs = std::mem::take(&mut deck.runs);
            runs.resize_with(last - first + 1, Run::default);
            let mut does = Does::Busy;
            for (i, run) in runs.iter_mut().enumerate() {
                if run.is_over {
                    continue;
                }
                let result = self.act(plan, depth, first + i, run, false, me);
                run.seconds += delta;
                if result != Does::Busy {
                    run.is_over = true;
                    if first + i == last {
                        // It ends like one that is interrupted.
                        self.act(plan, depth, last, run, true, me);
                        does = result;
                    }
                }
            }
            self.decks[depth].runs = runs;
            if does == Does::Busy {
                return;
            }
            self.end(plan, depth, me);
            let deck = &mut self.decks[depth];
            deck.at = last + 1;
            if does == Does::Failed {
                (deck.at, deck.over) = (0, Some(does));
            } else if deck.at >= state.does.len() {
                deck.at = 0;
                if state.again {
                    return;
                }
                deck.over = Some(does);
            }
        }
    }

    /// Goes to a state, and into the first of those inside of it. States that are around both are
    /// neither left nor entered, but at least as many are as `anew` says.
    fn go(&mut self, plan: &Ready, to: u16, way: Option<u16>, anew: usize, me: &mut One<'_>) {
        let mut path = [0; DEEPEST];
        let mut count = usize::from(plan.states[usize::from(to)].depth) + 1;
        let mut at = Some(to);
        for i in (0..count).rev() {
            if let Some(state) = at {
                path[i] = state;
                at = plan.states[usize::from(state)].outer;
            }
        }
        let same = path[..count].iter().zip(&self.path[..self.count]);
        let same = same.take_while(|(a, b)| a == b).count().min(anew);
        let from = self.now();
        for depth in (same..self.count).rev() {
            self.end(plan, depth, me);
            let state = self.path[depth];
            let outer = depth.checked_sub(1).map(|d| self.path[d]);
            let (begins, slot) = match outer {
                Some(outer) => (plan.states[usize::from(outer)].begins, usize::from(outer)),
                None => (plan.begins, plan.states.len()),
            };
            if begins == Begins::Last {
                self.last.resize(plan.states.len() + 1, u16::MAX);
                self.last[slot] = state;
            }
        }
        self.count = self.count.min(same);
        loop {
            let state = &plan.states[usize::from(path[count - 1])];
            if state.inner.is_empty() || count >= DEEPEST {
                break;
            }
            let outer = usize::from(path[count - 1]);
            path[count] = self.choose(plan, &state.inner, (state.begins, outer), me);
            count += 1;
        }
        for (depth, state) in path.iter().enumerate().take(count).skip(same) {
            self.path[depth] = *state;
            self.seconds[depth] = 0.0;
            self.before[depth] = from;
            let does = &plan.states[usize::from(*state)].does;
            let deck = &mut self.decks[depth];
            deck.at = 0;
            deck.over = does.is_empty().then_some(Does::Done);
        }
        self.count = count;
        self.rest = RETHINK;
        if self.trail.len() >= TRAIL {
            self.trail.remove(0);
        }
        self.trail.push(Gone {
            from,
            to: path[count - 1],
            way,
            when: self.time,
        });
        self.is_new = true;
    }

    /// Goes the first way that can be gone. True if there was one.
    fn leave(&mut self, plan: &Ready, me: &mut One<'_>) -> bool {
        if let Some(wish) = self.wish.take()
            && !self.is_in(plan, wish)
        {
            self.go(plan, wish, None, DEEPEST, me);
            return true;
        }
        let deepest = self.count - 1;
        for way in &plan.every {
            let Some(to) = self
                .end_of(way, deepest)
                .filter(|to| !self.is_in(plan, *to))
            else {
                continue;
            };
            if way.when.iter().all(|c| self.is_so(plan, deepest, c, me)) {
                self.go(plan, to, Some(way.number), DEEPEST, me);
                return true;
            }
        }
        for depth in 0..self.count {
            for way in &plan.states[usize::from(self.path[depth])].ways {
                let Some(to) = self.end_of(way, depth) else {
                    continue;
                };
                let end = usize::from(plan.states[usize::from(to)].depth);
                // Back into itself or into what is around it, it begins anew.
                if end > depth && self.is_in(plan, to) {
                    continue;
                }
                let is_free = if way.when.is_empty() {
                    self.over(plan, depth).is_some()
                } else {
                    way.when.iter().all(|c| self.is_so(plan, depth, c, me))
                };
                if is_free {
                    let anew = if self.is_in(plan, to) { end } else { DEEPEST };
                    self.go(plan, to, Some(way.number), anew, me);
                    return true;
                }
            }
        }
        self.rethink(plan, me)
    }

    fn end_of(&self, way: &ReadyWay, depth: usize) -> Option<u16> {
        let before = way.back.then(|| self.before[depth]).flatten();
        before.or(way.to)
    }

    /// Looks whether another state is better, where the best one is chosen, and chooses again
    /// when one is over.
    fn rethink(&mut self, plan: &Ready, me: &mut One<'_>) -> bool {
        let is_time = self.rest <= 0.0;
        if is_time {
            self.rest = RETHINK;
        }
        for depth in 0..self.count {
            let (all, begins) = match depth.checked_sub(1) {
                None => (&plan.outermost, plan.begins),
                Some(outer) => {
                    let outer = &plan.states[usize::from(self.path[outer])];
                    (&outer.inner, outer.begins)
                }
            };
            if !matches!(begins, Begins::Best | Begins::Random) {
                continue;
            }
            let now = self.path[depth];
            let has_ways = !plan.states[usize::from(now)].ways.is_empty();
            let over = self.over(plan, depth).filter(|_| !has_ways);
            let next = match (begins, over) {
                (Begins::Random, None) => continue,
                (Begins::Random, Some(_)) => Some(any(all, me)),
                (_, None) if !is_time => continue,
                (_, over) => self.best(plan, all, me, |state, score| match over {
                    _ if state != now => score,
                    None => score * LOYALTY,
                    Some(Does::Failed) => 0.0,
                    Some(_) => score,
                }),
            };
            // At once again only if something was done in it, or it would never rest.
            let is_same = next == Some(now);
            if let Some(next) = next
                && !(is_same && (over.is_none() || self.seconds[depth] <= 0.0))
            {
                let anew = if is_same { depth } else { DEEPEST };
                self.go(plan, next, None, anew, me);
                return true;
            }
        }
        false
    }

    /// One tick.
    pub fn think(&mut self, me: &mut One<'_>) {
        if let Some(plan) = self.plan.take() {
            self.step(&plan, me);
            self.plan = Some(plan);
        }
    }

    fn step(&mut self, plan: &Ready, me: &mut One<'_>) {
        let delta = me.delta();
        self.time += f64::from(delta);
        self.rest -= delta;
        self.core.heard = std::mem::take(&mut self.core.fired);
        self.core.home.get_or_insert(me.place());
        for value in &plan.drifts {
            let own = &plan.values[usize::from(*value)];
            // What others have too is seen to by those who share it.
            if own.whose == Whose::Own {
                let change = Change::By(own.drifts * delta);
                self.core.change(plan, *value, change);
            }
        }
        if self.count == 0 {
            let first = self.wish.take();
            let outermost = plan.states.len();
            let first = first.unwrap_or_else(|| {
                self.choose(plan, &plan.outermost, (plan.begins, outermost), me)
            });
            self.go(plan, first, None, DEEPEST, me);
        } else {
            for seconds in &mut self.seconds[..self.count] {
                *seconds += delta;
            }
        }
        for _ in 0..STEPS {
            if !self.leave(plan, me) {
                break;
            }
            // What has happened leads only once somewhere.
            self.core.heard = 0;
            let now = self.path[self.count - 1];
            if !plan.states[usize::from(now)].does.is_empty() {
                break;
            }
        }
        for depth in 0..self.count {
            self.work(plan, depth, delta, me);
        }
    }

    /// Runs what has to be alone.
    pub fn alone(&mut self, plan: &Ready, me: &mut Me<'_>) {
        self.waits = false;
        for depth in 0..self.count {
            let first = self.decks[depth].at;
            for i in 0..self.decks[depth].runs.len() {
                let run = &mut self.decks[depth].runs[i];
                let Some(taken) = run.waits.take() else {
                    continue;
                };
                let task = &plan.states[usize::from(self.path[depth])].does[first + i];
                let Acts::Alone(act) = &task.kind.acts else {
                    continue;
                };
                let mut now = [Now::NONE; MOST_SETTINGS];
                for (now, taken) in now.iter_mut().zip(taken.iter()) {
                    *now = Now::Fixed(taken);
                }
                let mut job = Job {
                    settings: task.kind.settings,
                    taken: now,
                    core: &mut self.core,
                    names: plan,
                    memo: &mut run.memo,
                    seconds: run.seconds,
                    is_first: !run.is_begun,
                };
                run.result = Some(act(me, &mut job));
                run.is_begun = true;
            }
        }
    }
}

fn any(all: &[u16], me: &mut One<'_>) -> u16 {
    all[((me.random() * all.len() as f32) as usize).min(all.len() - 1)]
}

/// Lets an object do what a [`Behaviour`](super::Behaviour) says. The part "Behaviour" of a scene
/// adds it.
#[derive(Component)]
#[require(Transform)]
pub struct Brain {
    file: Arc<str>,
    pub(crate) plan: Arc<Ready>,
    /// None while it thinks, together with all others.
    pub(crate) mind: Option<Box<Mind>>,
}

impl std::fmt::Debug for Brain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Brain({})", self.path().join(" / "))
    }
}

/// A way that somebody has gone.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The innermost state that it left. None if it only began.
    pub from: Option<String>,
    /// The innermost state to which it came.
    pub to: String,
    /// Which one of [`Behaviour::ways`](super::Behaviour::ways) it was. None if it was sent
    /// there, or chose it by its score.
    pub way: Option<usize>,
    /// How many seconds ago that was.
    pub ago: f32,
}

/// What a [`Brain`] knows, to go on with it at another time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    /// The innermost state.
    pub state: String,
    /// All numbers that are its own.
    pub values: std::collections::BTreeMap<String, f32>,
}

impl Brain {
    /// Somebody who follows a behaviour. `file` is a name for it, usually its path.
    pub fn new(file: &str, plan: Arc<Ready>) -> Self {
        let mind = Mind::new(&plan);
        Self {
            file: file.into(),
            plan,
            mind: Some(Box::new(mind)),
        }
    }

    /// The path of its file.
    pub fn file(&self) -> &str {
        &self.file
    }

    fn name(&self, state: u16) -> &str {
        &self.plan.states[usize::from(state)].name
    }

    /// The states in which it is, from the outside to the inside. Empty before its first tick.
    pub fn path(&self) -> Vec<&str> {
        let mind = self.mind.iter();
        let states = mind.flat_map(|m| &m.path[..m.count]);
        states.map(|state| self.name(*state)).collect()
    }

    /// The innermost state in which it is. Nothing before its first tick.
    pub fn state(&self) -> Option<&str> {
        self.mind.as_ref()?.now().map(|state| self.name(state))
    }

    /// Whether it is in a state, or in one inside of it.
    pub fn is_in(&self, state: &str) -> bool {
        let state = self.plan.state(state);
        state.is_some_and(|s| self.mind.as_ref().is_some_and(|m| m.is_in(&self.plan, s)))
    }

    /// For how many seconds it has been in a state, or in those inside of it. 0 if it is not.
    pub fn seconds_in(&self, state: &str) -> f32 {
        let Some(at) = self.plan.state(state).filter(|_| self.is_in(state)) else {
            return 0.0;
        };
        let depth = usize::from(self.plan.states[usize::from(at)].depth);
        self.mind.as_ref().map_or(0.0, |m| m.seconds[depth])
    }

    /// The names of the tasks that go on now, those of the outer states first.
    pub fn tasks(&self) -> Vec<&'static str> {
        let Some(mind) = &self.mind else {
            return Vec::new();
        };
        let mut names = Vec::new();
        for depth in 0..mind.count {
            let deck = &mind.decks[depth];
            let does = &self.plan.states[usize::from(mind.path[depth])].does;
            let runs = deck.runs.iter().enumerate();
            let runs = runs.filter(|(_, run)| !run.is_over);
            names.extend(runs.map(|(i, _)| does[deck.at + i].kind.name));
        }
        names
    }

    /// The last ways that it has gone, the oldest first.
    pub fn trail(&self) -> Vec<Step> {
        let Some(mind) = &self.mind else {
            return Vec::new();
        };
        let step = |gone: &Gone| Step {
            from: gone.from.map(|s| self.name(s).to_owned()),
            to: self.name(gone.to).to_owned(),
            way: gone.way.map(usize::from),
            ago: (mind.time - gone.when) as f32,
        };
        mind.trail.iter().map(step).collect()
    }

    /// What a value is. Nothing if there is none with this name.
    pub fn value(&self, name: &str) -> Thing {
        let value = self.plan.value(name);
        let known = value.zip(self.mind.as_ref());
        known.map_or(Thing::Nothing, |(value, mind)| {
            mind.core.values[usize::from(value)]
        })
    }

    /// All values with their names.
    pub fn values(&self) -> Vec<(&str, Thing)> {
        let names = self.plan.value_names();
        let values = self.mind.iter().flat_map(|m| &m.core.values);
        names.zip(values.copied()).collect()
    }

    fn change(&mut self, name: &str, change: Change) -> bool {
        let Some(value) = self.plan.value(name) else {
            return false;
        };
        if let Some(mind) = &mut self.mind {
            mind.core.change(&self.plan, value, change);
        }
        true
    }

    /// Changes a value. False if there is none with this name.
    pub fn set(&mut self, name: &str, to: impl Into<Thing>) -> bool {
        self.change(name, Change::To(to.into()))
    }

    /// Adds to a number. False if there is none with this name.
    pub fn add(&mut self, name: &str, more: f32) -> bool {
        self.change(name, Change::By(more))
    }

    /// Tells it that something has happened. Ways that wait for it are gone in the next tick, and
    /// after that it is forgotten. False if none ever waits for it.
    pub fn fire(&mut self, name: &str) -> bool {
        self.fire_by(name, Thing::Nothing)
    }

    /// The same, with who was behind it. Behaviours know them as `who`.
    pub fn fire_by(&mut self, name: &str, who: impl Into<Thing>) -> bool {
        let mind = self.mind.as_mut();
        mind.is_some_and(|m| m.core.fire(&self.plan, name, who.into()))
    }

    /// Goes to a state in the next tick, wherever it is. False if there is none.
    pub fn go(&mut self, state: &str) -> bool {
        let wish = self.plan.state(state);
        if let (Some(mind), Some(_)) = (&mut self.mind, wish) {
            mind.wish = wish;
        }
        wish.is_some()
    }

    pub(crate) fn answer(&mut self, does: Does) {
        if let Some(mind) = &mut self.mind {
            mind.core.answer = Some(does);
        }
    }

    /// Goes on with another behaviour, such as the same one after somebody has changed it. It
    /// stays in the state with the same name, where its tasks begin anew, and values with the
    /// same name stay as they are.
    pub fn follow(&mut self, plan: Arc<Ready>) {
        let kept = self.values();
        let kept: Vec<_> = kept.iter().map(|(n, v)| ((*n).to_owned(), *v)).collect();
        let state = self.state().and_then(|name| plan.state(name));
        let home = self.mind.as_ref().and_then(|m| m.core.home);
        let old = std::mem::replace(&mut self.plan, plan);
        let mut mind = Mind::new(&self.plan);
        mind.wish = state;
        mind.core.home = home;
        for (name, thing) in kept {
            let was = old.value(&name).map(|v| old.values[usize::from(v)].first);
            let Some(value) = self.plan.value(&name) else {
                continue;
            };
            let is = self.plan.values[usize::from(value)].first;
            // Who changes where it begins wants to see that.
            if was == Some(is) || thing != Thing::Number(was.unwrap_or(is)) {
                mind.core.values[usize::from(value)] = limited(&self.plan, value, thing);
            }
        }
        self.mind = Some(Box::new(mind));
    }

    /// What it has to know to go on at another time, such as in a saved game. Objects and places
    /// are not in it.
    pub fn keep(&self) -> Kept {
        let values = self.plan.values.iter().zip(self.values());
        let own = values.filter(|(own, _)| own.whose == Whose::Own);
        let numbers = own.filter_map(|(_, (name, thing))| match thing {
            Thing::Number(number) => Some((name.to_owned(), number)),
            _ => None,
        });
        Kept {
            state: self.state().unwrap_or_default().into(),
            values: numbers.collect(),
        }
    }

    /// Goes on with what was kept. Its tasks begin anew.
    pub fn restore(&mut self, kept: &Kept) {
        self.go(&kept.state);
        for (name, number) in &kept.values {
            self.set(name, *number);
        }
    }

    /// The names of all events for which a way waits.
    pub fn events(&self) -> impl Iterator<Item = &str> {
        self.plan.events.iter().map(|e| &**e)
    }
}

/// What squads and the whole world know together.
#[derive(Resource, Debug, Default)]
pub struct Shared {
    /// 0 is the world.
    all: HashMap<(u64, Arc<str>), Thing>,
    /// What has gone up or down by itself in this tick.
    drifted: HashSet<(u64, Arc<str>)>,
}

/// Which list of [`Shared`] a value is in.
fn list(whose: Whose, squad: Option<&crate::Squad>) -> Option<u64> {
    match whose {
        Whose::Own => None,
        Whose::World => Some(0),
        // Without a squad it is alone.
        Whose::Squad => squad.map(crate::Squad::id),
    }
}

impl Shared {
    /// What everybody in the world knows under a name.
    pub fn world(&self, name: &str) -> Thing {
        self.all.get(&(0, name.into())).copied().unwrap_or_default()
    }

    /// Changes what everybody in the world knows under a name.
    pub fn set_world(&mut self, name: &str, to: impl Into<Thing>) {
        self.all.insert((0, name.into()), to.into());
    }

    pub(crate) fn begin(&mut self) {
        self.drifted.clear();
    }

    /// Lets a mind know what the others know.
    pub(crate) fn tell(&mut self, brain: &mut Brain, squad: Option<&crate::Squad>, delta: f32) {
        let Some(mind) = &mut brain.mind else { return };
        for (value, whose, name) in &brain.plan.shared {
            let own = &brain.plan.values[usize::from(*value)];
            let Some(list) = list(*whose, squad).filter(|_| own.drifts != 0.0) else {
                continue;
            };
            let key = (list, Arc::clone(name));
            // Only once, and not for each of them.
            if self.drifted.insert(key.clone()) {
                let known = self.all.entry(key).or_insert_with(|| own.first.into());
                let more = Change::By(own.drifts * delta).of(*known);
                *known = limited(&brain.plan, *value, more);
            }
        }
        // What a script has changed is not lost before the others know it.
        if !mind.core.changes.is_empty() {
            return;
        }
        for (value, whose, name) in &brain.plan.shared {
            let known = list(*whose, squad);
            let known = known.and_then(|list| self.all.get(&(list, Arc::clone(name))));
            if let Some(known) = known {
                mind.core.values[usize::from(*value)] = limited(&brain.plan, *value, *known);
            }
        }
    }

    /// Learns what a mind has changed.
    pub(crate) fn learn(&mut self, brain: &mut Brain, squad: Option<&crate::Squad>) {
        let Some(mind) = &mut brain.mind else { return };
        for (value, change) in mind.core.changes.drain(..) {
            let own = &brain.plan.values[usize::from(value)];
            let Some(list) = list(own.whose, squad) else {
                continue;
            };
            let name: Arc<str> = own.name.as_str().into();
            let known = self.all.entry((list, name));
            let known = known.or_insert_with(|| own.first.into());
            *known = limited(&brain.plan, value, change.of(*known));
        }
    }
}

/// Said to the scripts of an object whose [`Brain`] has come into another state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entered {
    /// The states in which it is now, from the outside to the inside.
    pub path: Vec<Arc<str>>,
    /// The innermost one in which it was. None in the beginning.
    pub before: Option<Arc<str>>,
}

impl Entered {
    /// Whether it is in a state now, or in one inside of it.
    pub fn is(&self, state: &str) -> bool {
        self.path.iter().any(|s| **s == *state)
    }
}

impl Brain {
    /// What scripts are told about the last step.
    pub(crate) fn entered(&self) -> Option<Entered> {
        let mind = self.mind.as_ref()?;
        let name = |state: u16| Arc::clone(&self.plan.states[usize::from(state)].name);
        Some(Entered {
            path: mind.path[..mind.count].iter().map(|s| name(*s)).collect(),
            before: mind.trail.last()?.from.map(name),
        })
    }
}

/// Asking and changing the [`Brain`] of an object, for [`Me`].
///
/// ```
/// use ae_gem_ai::mind::Minds;
/// use astra_engine::prelude::*;
///
/// /// Something hurts.
/// pub struct Damage(pub f32);
///
/// script! {
///     /// Tells its behaviour what happens to its body.
///     struct Body {}
/// }
///
/// impl Script for Body {
///     fn start(&mut self, me: &mut Me) {
///         me.listen(|_: &mut Self, me, damage: &Damage| {
///             me.add_value("life", -damage.0);
///             me.fire("hurt");
///         });
///     }
/// }
/// ```
pub trait Minds {
    /// The innermost state of its behaviour.
    fn state(&self) -> Option<&str>;
    /// Whether its behaviour is in a state, or in one inside of it.
    fn is_in_state(&self, state: &str) -> bool;
    /// Sends it to a state, wherever it is. False if there is none.
    fn go_to_state(&mut self, state: &str) -> bool;
    /// A number that its behaviour remembers. 0 if there is none.
    fn value(&self, name: &str) -> f32;
    /// Changes a value: a number, an object, a place, or something that is so or not. False if
    /// there is none with this name.
    fn set_value(&mut self, name: &str, to: impl Into<Thing>) -> bool;
    /// Adds to a number. False if there is none with this name.
    fn add_value(&mut self, name: &str, more: f32) -> bool;
    /// Tells its behaviour that something has happened. False if no way waits for that.
    fn fire(&mut self, event: &str) -> bool;
}

/// The part of [`Minds`] that there is for [`One`] of a crowd.
pub trait MindsOne {
    /// The innermost state of its behaviour.
    fn state(&self) -> Option<&str>;
    /// Whether its behaviour is in a state, or in one inside of it.
    fn is_in_state(&self, state: &str) -> bool;
    /// A number that its behaviour remembers. 0 if there is none.
    fn value(&self, name: &str) -> f32;
    /// Changes a value, after all of the crowd have run.
    fn set_value(&mut self, name: &'static str, to: impl Into<Thing>);
    /// Adds to a number, after all of the crowd have run.
    fn add_value(&mut self, name: &'static str, more: f32);
    /// Tells its behaviour that something has happened, after all of the crowd have run.
    fn fire(&mut self, event: &'static str);
}

macro_rules! asks {
    () => {
        fn state(&self) -> Option<&str> {
            self.get::<Brain>()?.state()
        }

        fn is_in_state(&self, state: &str) -> bool {
            self.get::<Brain>().is_some_and(|b| b.is_in(state))
        }

        fn value(&self, name: &str) -> f32 {
            self.get::<Brain>().map_or(0.0, |b| b.value(name).number())
        }
    };
}

fn with<R: Default>(me: &mut Me<'_>, act: impl FnOnce(&mut Brain) -> R) -> R {
    me.get_mut::<Brain>()
        .map_or_else(R::default, |mut brain| act(&mut brain))
}

impl Minds for Me<'_> {
    asks!();

    fn go_to_state(&mut self, state: &str) -> bool {
        with(self, |brain| brain.go(state))
    }

    fn set_value(&mut self, name: &str, to: impl Into<Thing>) -> bool {
        with(self, |brain| brain.set(name, to))
    }

    fn add_value(&mut self, name: &str, more: f32) -> bool {
        with(self, |brain| brain.add(name, more))
    }

    fn fire(&mut self, event: &str) -> bool {
        with(self, |brain| brain.fire(event))
    }
}

impl MindsOne for One<'_> {
    asks!();

    fn set_value(&mut self, name: &'static str, to: impl Into<Thing>) {
        let to = to.into();
        self.later(move |me| _ = Minds::set_value(me, name, to));
    }

    fn add_value(&mut self, name: &'static str, more: f32) {
        self.later(move |me| _ = Minds::add_value(me, name, more));
    }

    fn fire(&mut self, event: &'static str) {
        self.later(move |me| _ = Minds::fire(me, event));
    }
}
