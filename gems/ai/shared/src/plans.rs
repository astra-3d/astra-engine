//! Plans: what to try, in which order, and what matters most.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use astra_engine::prelude::*;
use astra_engine::script::Notes;

/// How a piece of a plan goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Does {
    /// It has done what it should.
    Done,
    /// It cannot do it. The plan tries something else.
    Failed,
    /// It goes on in the next tick.
    Busy,
}

impl From<bool> for Does {
    /// Done if true, and otherwise failed.
    fn from(is_done: bool) -> Self {
        if is_done { Self::Done } else { Self::Failed }
    }
}

/// From 0 at `low` to 1 at `high`, for scores that get more, such as with anger. If `low` is
/// the greater one, it gets less, such as with distance.
///
/// ```
/// use ae_gem_ai::rise;
///
/// assert_eq!(rise(7.0, 5.0, 9.0), 0.5);
/// // The nearer, the better.
/// assert_eq!(rise(2.0, 10.0, 2.0), 1.0);
/// ```
pub fn rise(value: f32, low: f32, high: f32) -> f32 {
    if low == high {
        return if value >= high { 1.0 } else { 0.0 };
    }
    ((value - low) / (high - low)).clamp(0.0, 1.0)
}

/// How much better another choice has to be, so that nobody wavers between two.
const LOYALTY: f32 = 1.15;

/// The plans of all kinds of scripts. Thousands who think in the same way share one.
#[derive(Resource, Default)]
pub(crate) struct Plans(Mutex<HashMap<TypeId, Arc<dyn Any + Send + Sync>>>);

impl Plans {
    fn get<P: Send + Sync + 'static>(&self, make: impl FnOnce() -> P) -> Arc<P> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let new = || Arc::new(make()) as Arc<dyn Any + Send + Sync>;
        let known = all.entry(TypeId::of::<P>()).or_insert_with(new);
        let Ok(plan) = Arc::clone(known).downcast::<P>() else {
            unreachable!("plans are kept by their type");
        };
        plan
    }
}

/// What a piece of a plan remembers.
#[derive(Clone, Copy, Debug, Default)]
struct Slot {
    is_active: bool,
    /// Which of its pieces is on.
    at: u16,
    /// When it began, in seconds of its owner.
    since: f64,
    /// Until when it rests.
    until: f64,
}

macro_rules! plans {
    ($(#[$about:meta])* $module:ident, $me:ident, $thinks:ident, $script_time:literal) => {
        $(#[$about])*
        pub mod $module {
            use super::*;

            type Act<S> = Box<dyn Fn(&mut S, &mut $me<'_>) -> Does + Send + Sync>;
            type Test<S> = Box<dyn Fn(&mut S, &mut $me<'_>) -> bool + Send + Sync>;
            type Score<S> = Box<dyn Fn(&mut S, &mut $me<'_>) -> f32 + Send + Sync>;
            type Call<S> = Box<dyn Fn(&mut S, &mut $me<'_>) + Send + Sync>;

            /// A piece of a plan, with all that belongs to it.
            pub struct Plan<S> {
                id: usize,
                name: &'static str,
                enter: Option<Call<S>>,
                leave: Option<Call<S>>,
                kind: Kind<S>,
            }

            enum Kind<S> {
                Run(Act<S>),
                When(Test<S>),
                Wait(f32),
                First(Vec<Plan<S>>),
                All(Vec<Plan<S>>),
                Together(Vec<Plan<S>>),
                Random(Vec<Plan<S>>),
                Best(Vec<(Score<S>, Plan<S>)>),
                Again(Box<Plan<S>>),
                Not(Box<Plan<S>>),
                Always(Box<Plan<S>>),
                AtMost(f32, Box<Plan<S>>),
                Rests(f32, Box<Plan<S>>),
            }

            impl<S> fmt::Debug for Plan<S> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_struct("Plan").field("name", &self.name).finish_non_exhaustive()
                }
            }

            fn plan<S>(name: &'static str, kind: Kind<S>) -> Plan<S> {
                Plan { id: 0, name, enter: None, leave: None, kind }
            }

            /// Does something until it is done, or cannot be done. The name is what the editor
            /// shows.
            pub fn run<S>(
                name: &'static str,
                act: impl Fn(&mut S, &mut $me<'_>) -> Does + Send + Sync + 'static,
            ) -> Plan<S> {
                plan(name, Kind::Run(Box::new(act)))
            }

            /// Does something at once, which always works.
            pub fn act<S>(
                name: &'static str,
                act: impl Fn(&mut S, &mut $me<'_>) + Send + Sync + 'static,
            ) -> Plan<S> {
                run(name, move |script, me| {
                    act(script, me);
                    Does::Done
                })
            }

            /// Is done if something is so, and fails if not. Inside of [`all`], it has to stay so
            /// while the pieces after it go on.
            pub fn when<S>(
                test: impl Fn(&mut S, &mut $me<'_>) -> bool + Send + Sync + 'static,
            ) -> Plan<S> {
                plan("", Kind::When(Box::new(test)))
            }

            /// Does nothing for some seconds.
            pub fn wait<S>(seconds: f32) -> Plan<S> {
                plan("wait", Kind::Wait(seconds))
            }

            /// The first of these that does not fail. It looks at them from the beginning in each
            /// tick, so what matters more comes first and interrupts what comes later.
            pub fn first<S>(plans: impl IntoIterator<Item = Plan<S>>) -> Plan<S> {
                plan("", Kind::First(plans.into_iter().collect()))
            }

            /// One after the other. It fails with the first that fails, and also if a [`when`]
            /// that it has already passed is no longer so.
            pub fn all<S>(plans: impl IntoIterator<Item = Plan<S>>) -> Plan<S> {
                plan("", Kind::All(plans.into_iter().collect()))
            }

            /// All at the same time, such as walking and shooting. It is done with the last of
            /// them, and fails with the first that fails.
            pub fn together<S>(plans: impl IntoIterator<Item = Plan<S>>) -> Plan<S> {
                plan("", Kind::Together(plans.into_iter().collect()))
            }

            /// Any of these, another one each time.
            pub fn random<S>(plans: impl IntoIterator<Item = Plan<S>>) -> Plan<S> {
                plan("", Kind::Random(plans.into_iter().collect()))
            }

            /// The one with the highest score at this moment, made of [`option`]s. It changes to
            /// another one only if that is clearly better, and tries the next best if one fails.
            pub fn best<S>(options: impl IntoIterator<Item = Choice<S>>) -> Plan<S> {
                let options = options.into_iter().map(|o| (o.score, o.plan));
                plan("", Kind::Best(options.collect()))
            }

            /// One of the plans of [`best`].
            pub struct Choice<S> {
                score: Score<S>,
                plan: Plan<S>,
            }

            impl<S> fmt::Debug for Choice<S> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.debug_struct("Choice").field("plan", &self.plan).finish_non_exhaustive()
                }
            }

            /// A plan with a score that says how much it matters now, usually from 0 to 1. With 0
            /// or less it is not chosen. Multiply several [`rise`]s if all of them have to be so.
            pub fn option<S>(
                name: &'static str,
                score: impl Fn(&mut S, &mut $me<'_>) -> f32 + Send + Sync + 'static,
                plan: Plan<S>,
            ) -> Choice<S> {
                Choice { score: Box::new(score), plan: all([plan]).called(name) }
            }

            /// Again and again, until it fails.
            pub fn again<S>(what: Plan<S>) -> Plan<S> {
                plan("", Kind::Again(Box::new(what)))
            }

            /// Fails when it is done, and is done when it fails.
            pub fn opposite<S>(what: Plan<S>) -> Plan<S> {
                plan("", Kind::Not(Box::new(what)))
            }

            /// Is done also if it fails, for what does not matter.
            pub fn always<S>(what: Plan<S>) -> Plan<S> {
                plan("", Kind::Always(Box::new(what)))
            }

            /// Fails if it takes longer than some seconds.
            pub fn at_most<S>(seconds: f32, what: Plan<S>) -> Plan<S> {
                plan("", Kind::AtMost(seconds, Box::new(what)))
            }

            /// After it has ended, it fails for some seconds, such as a strong blow that needs a
            /// rest.
            pub fn rests<S>(seconds: f32, what: Plan<S>) -> Plan<S> {
                plan("", Kind::Rests(seconds, Box::new(what)))
            }

            impl<S> Plan<S> {
                /// Gives it a name, which the editor shows.
                pub fn called(mut self, name: &'static str) -> Self {
                    self.name = name;
                    self
                }

                /// Does something whenever it begins.
                pub fn on_enter(
                    mut self,
                    act: impl Fn(&mut S, &mut $me<'_>) + Send + Sync + 'static,
                ) -> Self {
                    self.enter = Some(Box::new(act));
                    self
                }

                /// Does something whenever it ends: when it is done, has failed, or something
                /// more important came.
                pub fn on_leave(
                    mut self,
                    act: impl Fn(&mut S, &mut $me<'_>) + Send + Sync + 'static,
                ) -> Self {
                    self.leave = Some(Box::new(act));
                    self
                }

                fn each<'p>(&'p self) -> Box<dyn Iterator<Item = &'p Self> + 'p> {
                    match &self.kind {
                        Kind::Run(_) | Kind::When(_) | Kind::Wait(_) => {
                            Box::new(std::iter::empty())
                        }
                        Kind::First(all)
                        | Kind::All(all)
                        | Kind::Together(all)
                        | Kind::Random(all) => Box::new(all.iter()),
                        Kind::Best(all) => Box::new(all.iter().map(|(_, plan)| plan)),
                        Kind::Again(one)
                        | Kind::Not(one)
                        | Kind::Always(one)
                        | Kind::AtMost(_, one)
                        | Kind::Rests(_, one) => Box::new(std::iter::once(&**one)),
                    }
                }

                /// Numbers all pieces.
                fn count(&mut self, next: &mut usize) {
                    self.id = *next;
                    *next += 1;
                    match &mut self.kind {
                        Kind::Run(_) | Kind::When(_) | Kind::Wait(_) => {}
                        Kind::First(all)
                        | Kind::All(all)
                        | Kind::Together(all)
                        | Kind::Random(all) => all.iter_mut().for_each(|p| p.count(next)),
                        Kind::Best(all) => all.iter_mut().for_each(|(_, p)| p.count(next)),
                        Kind::Again(one)
                        | Kind::Not(one)
                        | Kind::Always(one)
                        | Kind::AtMost(_, one)
                        | Kind::Rests(_, one) => one.count(next),
                    }
                }

                /// Whether it begins with a question, and then what the answer is.
                fn asks(&self, script: &mut S, me: &mut $me<'_>) -> Option<bool> {
                    match &self.kind {
                        Kind::When(test) => Some(test(script, me)),
                        Kind::All(all) => all.first()?.asks(script, me),
                        _ => None,
                    }
                }

                /// Ends it from outside.
                fn stop(&self, script: &mut S, me: &mut $me<'_>, now: &mut Now<'_>) {
                    if !now.slots[self.id].is_active {
                        return;
                    }
                    for plan in self.each() {
                        plan.stop(script, me, now);
                    }
                    self.end(script, me, now);
                }

                fn end(&self, script: &mut S, me: &mut $me<'_>, now: &mut Now<'_>) {
                    let slot = &mut now.slots[self.id];
                    slot.is_active = false;
                    if let Kind::Rests(seconds, _) = self.kind {
                        slot.until = now.time + f64::from(seconds);
                    }
                    if let Some(leave) = &self.leave {
                        leave(script, me);
                    }
                }

                fn go(&self, script: &mut S, me: &mut $me<'_>, now: &mut Now<'_>) -> Does {
                    let slot = &mut now.slots[self.id];
                    if let Kind::Rests(..) = self.kind
                        && !slot.is_active
                        && now.time < slot.until
                    {
                        return Does::Failed;
                    }
                    if !slot.is_active {
                        slot.is_active = true;
                        slot.at = 0;
                        slot.since = now.time;
                        if let Kind::Random(all) = &self.kind {
                            slot.at = (me.random() * all.len() as f32) as u16;
                        }
                        if let Kind::Best(_) = self.kind {
                            slot.at = u16::MAX;
                        }
                        if let Some(enter) = &self.enter {
                            enter(script, me);
                        }
                    }
                    if !self.name.is_empty() {
                        now.last = self.name;
                    }
                    let does = self.step(script, me, now);
                    if does != Does::Busy {
                        for plan in self.each() {
                            plan.stop(script, me, now);
                        }
                        self.end(script, me, now);
                    }
                    does
                }

                fn step(&self, script: &mut S, me: &mut $me<'_>, now: &mut Now<'_>) -> Does {
                    let Slot { at, since, .. } = now.slots[self.id];
                    let at = usize::from(at);
                    let time = (now.time - since) as f32;
                    match &self.kind {
                        Kind::Run(act) => act(script, me),
                        Kind::When(test) => test(script, me).into(),
                        Kind::Wait(seconds) if time < *seconds => Does::Busy,
                        Kind::Wait(_) => Does::Done,
                        Kind::First(all) => {
                            for (i, plan) in all.iter().enumerate() {
                                // What was on ends before something better begins, as far as that
                                // is known before it has begun.
                                if i < at && now.slots[all[at].id].is_active {
                                    match plan.asks(script, me) {
                                        Some(false) => continue,
                                        Some(true) => all[at].stop(script, me, now),
                                        None => {}
                                    }
                                }
                                let does = plan.go(script, me, now);
                                if does != Does::Failed {
                                    if i != at {
                                        all[at].stop(script, me, now);
                                    }
                                    now.slots[self.id].at = i as u16;
                                    return does;
                                }
                            }
                            Does::Failed
                        }
                        Kind::All(all) => {
                            for plan in &all[..at] {
                                if let Kind::When(test) = &plan.kind
                                    && !test(script, me)
                                {
                                    return Does::Failed;
                                }
                            }
                            for (i, plan) in all.iter().enumerate().skip(at) {
                                now.slots[self.id].at = i as u16;
                                let does = plan.go(script, me, now);
                                if does != Does::Done {
                                    return does;
                                }
                            }
                            Does::Done
                        }
                        Kind::Together(all) => {
                            let mut does = Does::Done;
                            for plan in all {
                                // Those that are done wait for the others.
                                let is_over = time > 0.0 && !now.slots[plan.id].is_active;
                                if is_over && now.slots[plan.id].since >= since {
                                    continue;
                                }
                                match plan.go(script, me, now) {
                                    Does::Failed => return Does::Failed,
                                    Does::Busy => does = Does::Busy,
                                    Does::Done => {}
                                }
                            }
                            does
                        }
                        Kind::Random(all) => {
                            all.get(at).map_or(Does::Failed, |p| p.go(script, me, now))
                        }
                        Kind::Best(all) => self.choose(all, at, script, me, now),
                        Kind::Again(plan) => match plan.go(script, me, now) {
                            Does::Failed => Does::Failed,
                            // Once in a tick is enough, or it could go on for ever.
                            _ => Does::Busy,
                        },
                        Kind::Not(plan) => match plan.go(script, me, now) {
                            Does::Done => Does::Failed,
                            Does::Failed => Does::Done,
                            Does::Busy => Does::Busy,
                        },
                        Kind::Always(plan) => match plan.go(script, me, now) {
                            Does::Failed => Does::Done,
                            does => does,
                        },
                        Kind::AtMost(seconds, _) if time > *seconds => Does::Failed,
                        Kind::AtMost(_, plan) | Kind::Rests(_, plan) => plan.go(script, me, now),
                    }
                }

                fn choose(
                    &self,
                    all: &[(Score<S>, Plan<S>)],
                    at: usize,
                    script: &mut S,
                    me: &mut $me<'_>,
                    now: &mut Now<'_>,
                ) -> Does {
                    // Few plans have more options, and so nothing is allocated for them.
                    let mut scores = [0.0; 32];
                    let count = all.len().min(scores.len());
                    for (i, (score, _)) in all.iter().enumerate().take(count) {
                        let score = score(script, me);
                        scores[i] = if score.is_nan() { 0.0 } else { score };
                    }
                    if let Some(text) = &mut now.scores {
                        for ((_, plan), score) in all.iter().zip(scores) {
                            let comma = if text.is_empty() { "" } else { ", " };
                            *text += &format!("{comma}{} {score:.2}", plan.name);
                        }
                    }
                    if at < count {
                        scores[at] *= LOYALTY;
                    }
                    let mut before = at;
                    loop {
                        let best = (0..count).max_by(|a, b| scores[*a].total_cmp(&scores[*b]));
                        let Some(best) = best.filter(|i| scores[*i] > 0.0) else {
                            return Does::Failed;
                        };
                        if let Some((_, old)) = all.get(before)
                            && before != best
                        {
                            old.stop(script, me, now);
                        }
                        before = best;
                        now.slots[self.id].at = best as u16;
                        match all[best].1.go(script, me, now) {
                            Does::Failed => scores[best] = 0.0,
                            does => return does,
                        }
                    }
                }

                /// The names of all that is on, from the outside to the inside.
                fn names(&self, slots: &[Slot], into: &mut Vec<&'static str>) {
                    if slots[self.id].is_active {
                        if !self.name.is_empty() {
                            into.push(self.name);
                        }
                        for plan in self.each() {
                            plan.names(slots, into);
                        }
                    }
                }
            }

            struct Now<'a> {
                slots: &'a mut [Slot],
                time: f64,
                /// The last thing that it did.
                last: &'static str,
                /// The scores as text, if somebody watches.
                scores: Option<String>,
            }

            struct Whole<S>(Plan<S>, usize);

            /// Where a script is in its plan. A field of the script, without a value.
            pub struct Mind<S> {
                plan: Option<Arc<Whole<S>>>,
                slots: Vec<Slot>,
                time: f64,
            }

            impl<S> Default for Mind<S> {
                fn default() -> Self {
                    Self { plan: None, slots: Vec::new(), time: 0.0 }
                }
            }

            impl<S> fmt::Debug for Mind<S> {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    let mut names = Vec::new();
                    if let Some(plan) = &self.plan {
                        plan.0.names(&self.slots, &mut names);
                    }
                    f.write_str(&names.join(" / "))
                }
            }

            impl<S: 'static> Mind<S> {
                /// Whether something with this name goes on.
                pub fn is_doing(&self, name: &str) -> bool {
                    let mut names = Vec::new();
                    if let Some(plan) = &self.plan {
                        plan.0.names(&self.slots, &mut names);
                    }
                    names.contains(&name)
                }
            }

            #[doc = concat!(
                "A script that decides with a plan. Call [`think`](Self::think) in every ",
                "[`", $script_time, "`](Script::", $script_time, ")."
            )]
            pub trait $thinks: Sized + 'static {
                /// What it tries, and in which order. All scripts of this kind share it, so it is
                /// made once.
                fn plan() -> Plan<Self>;

                /// The field that remembers where it is in the plan.
                fn mind(&mut self) -> &mut Mind<Self>;

                /// Follows the plan for a tick.
                fn think(&mut self, me: &mut $me<'_>) {
                    // The script and its mind are needed at the same time.
                    let mut mind = std::mem::take(self.mind());
                    let whole = mind.plan.take().unwrap_or_else(|| {
                        let make = || {
                            let (mut plan, mut count) = (Self::plan(), 0);
                            plan.count(&mut count);
                            Whole(plan, count)
                        };
                        match me.peek().get_resource::<Plans>() {
                            Some(plans) => plans.get(make),
                            None => Arc::new(make()),
                        }
                    });
                    mind.slots.resize(whole.1, Slot::default());
                    mind.time += f64::from(me.delta());
                    let notes = me.peek().get_resource::<Notes>();
                    let is_watched = notes.is_some_and(|n| n.is_watched(me.entity()));
                    let mut now = Now {
                        slots: &mut mind.slots,
                        time: mind.time,
                        last: "",
                        scores: is_watched.then(String::new),
                    };
                    whole.0.go(self, me, &mut now);
                    if let Now { last, scores: Some(scores), .. } = now {
                        let mut names = Vec::new();
                        whole.0.names(&mind.slots, &mut names);
                        if names.is_empty() {
                            names.push(last);
                        }
                        me.note("does", names.join(" / "));
                        if !scores.is_empty() {
                            me.note("scores", scores);
                        }
                    }
                    mind.plan = Some(whole);
                    *self.mind() = mind;
                }
            }
        }
    };
}

plans! {
    /// Pieces of plans for scripts with [`Me`](astra_engine::prelude::Me).
    ///
    /// ```
    /// use ae_gem_ai::plan::*;
    /// use ae_gem_ai::{Aware, Does, rise};
    /// use ae_gem_navigation::Travels;
    /// use astra_engine::prelude::*;
    ///
    /// script! {
    ///     /// Guards a place.
    ///     pub struct Guard {
    ///         /// How much it stands.
    ///         life: f32 = 10.0,
    ///         home: Vec3,
    ///         mind: Mind<Guard>,
    ///     }
    /// }
    ///
    /// impl Guard {
    ///     fn chase(&mut self, me: &mut Me) -> Does {
    ///         let Some(foe) = me.foe() else {
    ///             return Does::Failed;
    ///         };
    ///         me.go_to(foe.place.local, 4.0);
    ///         if me.has_arrived() { Does::Done } else { Does::Busy }
    ///     }
    /// }
    ///
    /// impl Thinks for Guard {
    ///     fn plan() -> Plan<Self> {
    ///         first([
    ///             all([
    ///                 when(|_, me: &mut Me| me.foe().is_some()),
    ///                 best([
    ///                     option("fight", |_, _| 0.5, run("chase", Self::chase)),
    ///                     option(
    ///                         "heal",
    ///                         |guard: &mut Self, _| rise(guard.life, 6.0, 0.0),
    ///                         all([wait(2.0), act("drink", |guard: &mut Self, _| guard.life += 5.0)]),
    ///                     ),
    ///                 ]),
    ///             ]),
    ///             act("go home", |guard: &mut Self, me| me.go_to(guard.home, 1.5)),
    ///         ])
    ///     }
    ///
    ///     fn mind(&mut self) -> &mut Mind<Self> {
    ///         &mut self.mind
    ///     }
    /// }
    ///
    /// impl Script for Guard {
    ///     fn start(&mut self, me: &mut Me) {
    ///         self.home = me.position();
    ///     }
    ///
    ///     fn fixed_update(&mut self, me: &mut Me) {
    ///         self.think(me);
    ///     }
    /// }
    /// ```
    plan, Me, Thinks, "fixed_update"
}

plans! {
    /// The same pieces as in [`plan`], for scripts that think as a crowd, with
    /// [`One`](astra_engine::prelude::One).
    plan_one, One, ThinksOne, "crowd_update"
}
