//! What scripts do later.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use ae_app::{FrameTime, TickTime};
use ae_ecs::prelude::*;

use crate::run::{Live, birth, call};
use crate::steps::{self, Walks};
use crate::{Me, Script};

/// Something that a script does later. The default one is of nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Timer(u64);

impl Timer {
    pub(crate) fn of(number: u64) -> Self {
        Self(number)
    }
}

/// Does it, and says whether it wants to go on.
type Act = Box<dyn FnMut(&mut World) -> bool + Send + Sync>;
enum What {
    Act(Act),
    /// Goes on with steps, if they still wait for the same.
    Walk(u32),
}
/// The same with how far the time has come, from 0 to 1.
type Pass = Box<dyn FnMut(&mut World, f32) -> bool + Send + Sync>;

struct Job {
    who: (Entity, u64),
    what: What,
    /// In ticks, with a fraction, so that nothing gets late after a while.
    next: f64,
    every: Option<f64>,
}

impl Job {
    fn due(&self) -> u64 {
        self.next.round() as u64
    }
}

struct Course {
    who: (Entity, u64),
    timer: u64,
    start: f64,
    length: f64,
    pass: Pass,
}

/// All that waits. It costs nothing until its time has come.
#[derive(Resource, Default)]
pub(crate) struct Timers {
    last: u64,
    jobs: HashMap<u64, Job>,
    /// By tick, and then in the order in which they were made.
    due: BinaryHeap<Reverse<(u64, u64)>>,
    courses: Vec<Course>,
    pub(crate) walks: Walks,
}

impl Timers {
    pub(crate) fn new_timer(&mut self) -> u64 {
        self.last += 1;
        self.last
    }

    fn wait(&mut self, timer: u64, job: Job) {
        self.due.push(Reverse((job.due(), timer)));
        self.jobs.insert(timer, job);
        // Cancelled ones leave their time behind.
        if self.due.len() > 64 + 2 * self.jobs.len() {
            let jobs = &self.jobs;
            self.due
                .retain(|Reverse((_, timer))| jobs.contains_key(timer));
        }
    }

    /// Wakes the steps of a script at a time, instead of any other time for which they waited.
    pub(crate) fn wake(&mut self, timer: u64, who: (Entity, u64), turn: u32, next: f64) {
        let what = What::Walk(turn);
        match self.jobs.get_mut(&timer) {
            // As with each frame of something that takes a while.
            Some(job) if job.due() == next.round() as u64 => (job.what, job.next) = (what, next),
            _ => {
                let every = None;
                self.wait(
                    timer,
                    Job {
                        who,
                        what,
                        next,
                        every,
                    },
                );
            }
        }
    }

    /// Ends the steps of a script that goes.
    pub(crate) fn end_walks(&mut self, who: (Entity, u64)) {
        for timer in self.walks.remove_of(who) {
            self.jobs.remove(&timer);
        }
    }

    pub(crate) fn cancel(&mut self, timer: Timer) {
        self.jobs.remove(&timer.0);
        self.walks.remove(timer.0);
        self.courses.retain(|c| c.timer != timer.0);
    }

    fn cancel_all(&mut self, who: (Entity, u64)) {
        self.jobs.retain(|_, job| job.who != who);
        self.courses.retain(|c| c.who != who);
        self.end_walks(who);
    }

    fn is_running(&self, timer: Timer) -> bool {
        self.jobs.contains_key(&timer.0)
            || self.walks.has(timer.0)
            || self.courses.iter().any(|c| c.timer == timer.0)
    }
}

/// Runs in every tick, before all scripts.
pub(crate) fn ring(world: &mut World) {
    steps::tick(world);
    let tick = world.resource::<TickTime>().tick;
    loop {
        let mut timers = world.resource_mut::<Timers>();
        let Some(Reverse((at, timer))) = timers.due.peek().copied() else {
            return;
        };
        if at > tick {
            return;
        }
        timers.due.pop();
        // Steps that were woken by something else can wait for another time now.
        if timers.jobs.get(&timer).is_none_or(|job| job.due() != at) {
            continue;
        }
        let Some(mut job) = timers.jobs.remove(&timer) else {
            continue;
        };
        let act = match &mut job.what {
            What::Walk(turn) => {
                steps::ring(world, timer, *turn, job.next);
                continue;
            }
            What::Act(act) => act,
        };
        let Some(every) = job.every else {
            act(world);
            continue;
        };
        // It is there while it runs, so that it can be cancelled from inside.
        job.next = (job.next + every).max((tick + 1) as f64);
        let mut act = std::mem::replace(act, Box::new(|_| false));
        world.resource_mut::<Timers>().wait(timer, job);
        let goes_on = act(world);
        let mut timers = world.resource_mut::<Timers>();
        if !goes_on {
            timers.jobs.remove(&timer);
        } else if let Some(job) = timers.jobs.get_mut(&timer) {
            job.what = What::Act(act);
        }
    }
}

/// Runs in every frame, before all scripts.
pub(crate) fn pass(world: &mut World) {
    steps::pass(world);
    if world.resource::<Timers>().courses.is_empty() {
        return;
    }
    let now = moment(world);
    // By number, as they can cancel each other.
    let courses = world.resource::<Timers>().courses.iter();
    let ids: Vec<u64> = courses.map(|c| c.timer).collect();
    for id in ids {
        let mut timers = world.resource_mut::<Timers>();
        let Some(at) = timers.courses.iter().position(|c| c.timer == id) else {
            continue;
        };
        let part = ((now - timers.courses[at].start) / timers.courses[at].length).min(1.0) as f32;
        let nothing: Pass = Box::new(|_, _| false);
        let mut act = std::mem::replace(&mut timers.courses[at].pass, nothing);
        let goes_on = act(world, part) && part < 1.0;
        let mut timers = world.resource_mut::<Timers>();
        let Some(at) = timers.courses.iter().position(|c| c.timer == id) else {
            continue;
        };
        if goes_on {
            timers.courses[at].pass = act;
        } else {
            timers.courses.remove(at);
        }
    }
}

/// The time in ticks, with the part of the next one that has passed.
fn moment(world: &World) -> f64 {
    let fraction = f64::from(world.resource::<FrameTime>().fraction);
    world.resource::<TickTime>().tick as f64 + fraction
}

/// Seconds as ticks.
pub(crate) fn ticks_of(world: &World, seconds: f32) -> f64 {
    let tick = world.resource::<TickTime>().delta.as_secs_f64();
    let seconds = if seconds.is_finite() { seconds } else { 0.0 };
    f64::from(seconds.max(0.0)) / tick.max(1e-9)
}

/// Runs a script if it is still the one that asked for it.
pub(crate) fn call_same<S: Script>(
    world: &mut World,
    (entity, born): (Entity, u64),
    what: &str,
    is_tick: bool,
    act: impl FnOnce(&mut S, &mut Me<'_>),
) -> bool {
    let is_same = world.get::<Live<S>>(entity).is_some_and(|l| l.born == born);
    is_same && {
        call(world, entity, is_tick, what, act);
        true
    }
}

impl Me<'_> {
    fn begin<S: Script>(&self) -> Option<(Entity, u64)> {
        birth::<S>(self.look(), self.entity())
    }

    /// Does something once, after some seconds, in a tick. It does not happen if the object or
    /// the script is gone by then.
    ///
    /// ```
    /// use ae_script::{Me, Script, script};
    ///
    /// script! {
    ///     /// Falls apart.
    ///     pub struct Bomb {
    ///         /// Until it does.
    ///         #[unit("s")]
    ///         delay: f32 = 3.0,
    ///     }
    /// }
    ///
    /// impl Bomb {
    ///     fn explode(&mut self, me: &mut Me) {
    ///         me.destroy();
    ///     }
    /// }
    ///
    /// impl Script for Bomb {
    ///     fn start(&mut self, me: &mut Me) {
    ///         me.after(self.delay, Self::explode);
    ///         me.after(1.0, |bomb: &mut Self, _| bomb.delay = 0.0);
    ///     }
    /// }
    /// ```
    pub fn after<S: Script>(
        &mut self,
        seconds: f32,
        act: impl FnOnce(&mut S, &mut Me<'_>) + Send + Sync + 'static,
    ) -> Timer {
        let mut act = Some(act);
        self.schedule::<S>(seconds, None, move |script, me| {
            if let Some(act) = act.take() {
                act(script, me);
            }
        })
    }

    /// Does something again and again, the first time after `seconds`. At most once in a tick.
    pub fn every<S: Script>(
        &mut self,
        seconds: f32,
        act: impl FnMut(&mut S, &mut Me<'_>) + Send + Sync + 'static,
    ) -> Timer {
        self.schedule::<S>(seconds, Some(ticks_of(self.look(), seconds)), act)
    }

    fn schedule<S: Script>(
        &mut self,
        seconds: f32,
        every: Option<f64>,
        mut act: impl FnMut(&mut S, &mut Me<'_>) + Send + Sync + 'static,
    ) -> Timer {
        let Some(who) = self.begin::<S>() else {
            return Timer::default();
        };
        let wait = ticks_of(self.look(), seconds);
        let now = self.look().resource::<TickTime>().tick;
        let job = Job {
            who,
            what: What::Act(Box::new(move |world| {
                call_same::<S>(world, who, "timer", true, &mut act)
            })),
            // Never in the same tick, or it could go on for ever.
            next: (now as f64 + wait).max((now + 1) as f64),
            every,
        };
        let mut timers = self.world().resource_mut::<Timers>();
        let timer = timers.new_timer();
        timers.wait(timer, job);
        Timer(timer)
    }

    /// Does something in every frame for some seconds, such as fading or opening. It is told how
    /// much of the time has passed, from 0 to 1, and the last time it is exactly 1.
    ///
    /// ```ignore
    /// me.over(0.5, |door: &mut Self, me, part| {
    ///     me.set_position(door.closed.lerp(door.open, ease(part)));
    /// });
    /// ```
    pub fn over<S: Script>(
        &mut self,
        seconds: f32,
        mut act: impl FnMut(&mut S, &mut Me<'_>, f32) + Send + Sync + 'static,
    ) -> Timer {
        let Some(who) = self.begin::<S>() else {
            return Timer::default();
        };
        let (start, length) = (
            moment(self.look()),
            ticks_of(self.look(), seconds).max(1e-9),
        );
        let pass: Pass = Box::new(move |world, part| {
            call_same::<S>(world, who, "over", false, |s, me| act(s, me, part))
        });
        let mut timers = self.world().resource_mut::<Timers>();
        let timer = timers.new_timer();
        timers.courses.push(Course {
            who,
            timer,
            start,
            length,
            pass,
        });
        Timer(timer)
    }

    /// Lets something not happen, or stops it.
    pub fn cancel(&mut self, timer: Timer) {
        self.world().resource_mut::<Timers>().cancel(timer);
    }

    /// Stops everything that a script on the object wanted to do later: `me.cancel_all::<Self>()`.
    pub fn cancel_all<S: Script>(&mut self) {
        if let Some(who) = self.begin::<S>() {
            self.world().resource_mut::<Timers>().cancel_all(who);
        }
    }

    /// Whether something will still happen.
    pub fn is_waiting(&self, timer: Timer) -> bool {
        self.look().resource::<Timers>().is_running(timer)
    }
}

/// Lets something that goes evenly from 0 to 1 begin and end gently.
pub fn ease(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}
