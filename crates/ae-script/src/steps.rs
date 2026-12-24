//! What a script does step by step, over a long time: "wait, open, wait until somebody is
//! through, close". An ordinary `async` block of Rust, without a runtime for it: this module
//! goes on with each block when what it waits for has come.

use std::collections::HashMap;
use std::future::{Future, pending};
use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};
use std::time::Instant;

use ae_app::{FrameTime, TickTime};
use ae_core::log;
use ae_ecs::name::Name;
use ae_ecs::prelude::*;

use crate::message;
use crate::run::{Wish, Wishes, birth};
use crate::timer::{Timer, Timers, call_same, ticks_of};
use crate::{Me, Script};

/// So many things without waiting in between are taken for a loop that never ends.
const TOO_MANY: u32 = 10_000;

/// Which script on which entity.
type Who = (Entity, u64);
type Block = Pin<Box<dyn Future<Output = ()> + Send>>;
type Act = Box<dyn FnOnce(&mut World, Who) -> bool + Send>;
type Ask = Box<dyn FnMut(&mut World, Who) -> Option<bool> + Send>;
type Listens = Box<dyn FnOnce(&mut World, Entity, u64) + Send>;

/// What a block has to have before it can go on.
enum Want {
    /// Something is done with the script. It says whether the script is still there.
    Act(Act),
    /// Something is true, which is asked in each tick. Nothing if the script is gone.
    Until(Ask),
    /// Something has to happen, whatever comes first.
    Wait {
        /// So much time has passed.
        time: Option<Time>,
        /// There is another frame.
        frame: bool,
        /// Something is heard.
        ear: Option<Listens>,
    },
}

#[derive(Clone, Copy)]
enum Time {
    Seconds(f32),
    Ticks(f64),
    NextTick,
}

type Slot = Arc<Mutex<Option<Want>>>;

fn open<T>(slot: &Mutex<T>) -> MutexGuard<'_, T> {
    slot.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Walk {
    who: Who,
    /// None while it runs. The lock is never waited for: it only lets a block, which one thread
    /// has at a time, be in a resource.
    block: Option<Mutex<Block>>,
    slot: Slot,
    /// What has to be true. The lock is as that of the block.
    ask: Option<Mutex<Ask>>,
    /// Which of its waits this is. What wakes it for an earlier one comes too late.
    turn: u32,
    /// The tick, with a fraction, up to which its time has gone, so that waits add up exactly.
    clock: f64,
    hears: bool,
}

/// All blocks that have not come to their end.
#[derive(Default)]
pub(crate) struct Walks {
    all: HashMap<u64, Walk>,
    /// Which of them a script has, so that they end with it.
    of: HashMap<Who, Vec<u64>>,
    /// Those that wait for the next frame, with their turn.
    frame: Vec<(u64, u32)>,
    /// The same for the next tick.
    tick: Vec<(u64, u32)>,
}

impl Walks {
    fn add(&mut self, timer: u64, walk: Walk) {
        self.of.entry(walk.who).or_default().push(timer);
        self.all.insert(timer, walk);
    }

    pub fn remove(&mut self, timer: u64) {
        let Some(walk) = self.all.remove(&timer) else {
            return;
        };
        if let Some(own) = self.of.get_mut(&walk.who) {
            own.retain(|t| *t != timer);
            if own.is_empty() {
                self.of.remove(&walk.who);
            }
        }
    }

    /// Those of a script, which are gone after this.
    pub fn remove_of(&mut self, who: Who) -> Vec<u64> {
        let own = self.of.remove(&who).unwrap_or_default();
        for timer in &own {
            self.all.remove(timer);
        }
        own
    }

    pub fn has(&self, timer: u64) -> bool {
        self.all.contains_key(&timer)
    }
}

/// Gives a block up to the one that runs it, until what it wants has happened.
struct Give {
    slot: Slot,
    want: Option<Want>,
}

impl Future for Give {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        match self.want.take() {
            Some(want) => {
                *open(&self.slot) = Some(want);
                Poll::Pending
            }
            None => Poll::Ready(()),
        }
    }
}

/// The way from the steps of a script to the script, for [`Me::steps`]. Every function has to be
/// followed by `.await`. A copy of it goes into `async` functions of your own.
pub struct Steps<S> {
    slot: Slot,
    of: PhantomData<fn() -> S>,
}

impl<S> Clone for Steps<S> {
    fn clone(&self) -> Self {
        Self {
            slot: Arc::clone(&self.slot),
            of: PhantomData,
        }
    }
}

impl<S: Script> Steps<S> {
    fn give(&self, want: Want) -> Give {
        Give {
            slot: Arc::clone(&self.slot),
            want: Some(want),
        }
    }

    fn pause(&self, time: Option<Time>, frame: bool) -> Give {
        let ear = None;
        self.give(Want::Wait { time, frame, ear })
    }

    async fn call<R: Send + 'static>(
        &self,
        is_tick: bool,
        act: impl FnOnce(&mut S, &mut Me<'_>) -> R + Send + 'static,
    ) -> R {
        let answer = Arc::new(Mutex::new(None));
        let into = Arc::clone(&answer);
        let act = move |world: &mut World, who| {
            call_same::<S>(world, who, "steps", is_tick, |script, me| {
                *open(&into) = Some(act(script, me));
            })
        };
        self.give(Want::Act(Box::new(act))).await;
        let answer = open(&answer).take();
        match answer {
            Some(answer) => answer,
            // Nobody asks a block again whose script is gone.
            None => pending().await,
        }
    }

    /// Does something with the script and its object, at once, and gives back what that gives.
    ///
    /// What the function takes along has to be its own, so write `move` before it to use
    /// values from the steps before.
    pub async fn act<R: Send + 'static>(
        &self,
        act: impl FnOnce(&mut S, &mut Me<'_>) -> R + Send + 'static,
    ) -> R {
        self.call(true, act).await
    }

    /// Waits for some seconds of the game. They are longer in slow motion, and do not pass while
    /// the game is paused. At least until the next tick.
    pub async fn wait(&self, seconds: f32) {
        self.pause(Some(Time::Seconds(seconds)), false).await;
    }

    /// Waits for some seconds as a clock shows them, also while the game is paused. For menus.
    pub async fn wait_real(&self, seconds: f32) {
        let start = Instant::now();
        while start.elapsed().as_secs_f32() < seconds {
            self.pause(Some(Time::NextTick), true).await;
        }
    }

    /// Waits until the next tick.
    pub async fn next_tick(&self) {
        self.pause(Some(Time::NextTick), false).await;
    }

    /// Waits until the next frame, also while the game is paused. A server has no frames.
    pub async fn next_frame(&self) {
        self.pause(None, true).await;
    }

    /// Goes on as soon as something is true. It is asked now, and then in every tick, so for what
    /// somebody tells, [`hear`](Self::hear) is better.
    pub async fn until(&self, is_so: impl FnMut(&mut S, &mut Me<'_>) -> bool + Send + 'static) {
        let mut is_so = is_so;
        let ask = move |world: &mut World, who| {
            let mut answer = false;
            let act = |script: &mut S, me: &mut Me<'_>| answer = is_so(script, me);
            call_same::<S>(world, who, "steps", true, act).then_some(answer)
        };
        self.give(Want::Until(Box::new(ask))).await;
    }

    /// Does something in every frame for some seconds, such as opening. It is told how much of
    /// the time has passed, from 0 to 1, and the last time it is exactly 1. As
    /// [`Me::over`], but the steps go on after it. A server has no frames, and there it is only
    /// called at the end.
    pub async fn over(
        &self,
        seconds: f32,
        act: impl FnMut(&mut S, &mut Me<'_>, f32) + Send + 'static,
    ) {
        let mut act = act;
        let (start, length) = self
            .act(move |_, me| {
                let world = me.look();
                (world.resource::<TickTime>().tick, ticks_of(world, seconds))
            })
            .await;
        loop {
            let (part, back) = self
                .call(false, move |script, me| {
                    let world = me.look();
                    let passed = (world.resource::<TickTime>().tick - start) as f64;
                    let fraction = f64::from(world.resource::<FrameTime>().fraction);
                    // The last tick can come before the last frame.
                    let part = if passed >= length {
                        1.0
                    } else {
                        (((passed + fraction) / length) as f32).min(1.0)
                    };
                    act(script, me, part);
                    ((part, passed), act)
                })
                .await;
            if part.0 >= 1.0 {
                return;
            }
            act = back;
            self.pause(Some(Time::Ticks(length - part.1)), true).await;
        }
    }

    /// Waits until something of a type is said to the object, or to everybody, as with
    /// [`Me::send`], and gives a copy of it. What was said before does not count.
    pub async fn hear<M: Clone + Send + Sync + 'static>(&self) -> M {
        loop {
            if let Some(heard) = self.hear_for(None).await {
                return heard;
            }
        }
    }

    /// The same, but no longer than some seconds. Nothing if nobody has said it by then.
    pub async fn hear_within<M: Clone + Send + Sync + 'static>(&self, seconds: f32) -> Option<M> {
        self.hear_for(Some(Time::Seconds(seconds))).await
    }

    async fn hear_for<M: Clone + Send + Sync + 'static>(&self, time: Option<Time>) -> Option<M> {
        let heard = Arc::new(Mutex::new(None));
        let into = Arc::clone(&heard);
        let ear: Listens = Box::new(move |world, entity, walk| {
            message::prick::<M>(world, entity, walk, move |what| {
                *open(&into) = Some(what.clone());
            });
        });
        let want = Want::Wait {
            time,
            frame: false,
            ear: Some(ear),
        };
        self.give(want).await;
        open(&heard).take()
    }

    /// Reads another scene of the project while the game goes on, as [`Me::load_scene`], and waits
    /// until it is there. False if it cannot be used.
    ///
    /// ```
    /// use ae_script::{Me, ScenePath, Script, Steps, script};
    ///
    /// script! {
    ///     /// Goes to the next level without a pause.
    ///     pub struct Exit {
    ///         next: ScenePath = ScenePath::NONE,
    ///     }
    /// }
    ///
    /// impl Script for Exit {
    ///     fn start(&mut self, me: &mut Me) {
    ///         let next = self.next.0.clone();
    ///         me.steps(|it: Steps<Self>| async move {
    ///             if it.load_scene(&next).await {
    ///                 it.act(move |_, me| me.open_scene(&next)).await;
    ///             }
    ///         });
    ///     }
    /// }
    /// ```
    pub async fn load_scene(&self, path: &str) -> bool {
        let of = path.to_owned();
        self.act(move |_, me| me.load_scene(&of)).await;
        loop {
            let of = path.to_owned();
            match self.act(move |_, me| me.scene_loaded(&of)).await {
                None => return false,
                Some(part) if part >= 1.0 => return true,
                Some(_) => self.pause(Some(Time::NextTick), true).await,
            }
        }
    }

    /// Lets another thread calculate something that takes long, such as a map, while the game
    /// goes on, and gives what comes out. It cannot see the world: give it what it needs.
    pub async fn work<T: Send + 'static>(&self, work: impl FnOnce() -> T + Send + 'static) -> T {
        let done = Arc::new(Mutex::new(None));
        let into = Arc::clone(&done);
        let job = async move {
            let result = catch_unwind(AssertUnwindSafe(work));
            *open(&into) = Some(result);
        };
        ae_scene::helpers().spawn(job).detach();
        loop {
            self.pause(Some(Time::NextTick), true).await;
            let done = open(&done).take();
            match done {
                Some(Ok(result)) => return result,
                // It goes on in the script that asked, whose name is then in the log.
                Some(Err(panic)) => resume_unwind(panic),
                None => {}
            }
        }
    }
}

/// Goes on with a block until it waits again or is at its end.
pub(crate) fn go(world: &mut World, timer: u64, clock: Option<f64>) {
    let now = world.resource::<TickTime>().tick as f64;
    let mut timers = world.resource_mut::<Timers>();
    let Some(walk) = timers.walks.all.get_mut(&timer) else {
        return;
    };
    let Some(mut block) = walk.block.take() else {
        return;
    };
    walk.turn = walk.turn.wrapping_add(1);
    walk.clock = clock.unwrap_or(now);
    let (who, slot) = (walk.who, Arc::clone(&walk.slot));
    let hears = std::mem::take(&mut walk.hears);
    if hears {
        message::plug(world, who.0, timer);
    }
    let mut count = 0;
    loop {
        let running = block.get_mut().unwrap_or_else(PoisonError::into_inner);
        let mut context = Context::from_waker(Waker::noop());
        let step = catch_unwind(AssertUnwindSafe(|| running.as_mut().poll(&mut context)));
        let step = step.unwrap_or_else(|panic| {
            let object = world.get::<Name>(who.0).map_or("?", Name::as_str);
            log::error!("steps on \"{object}\" failed");
            resume_unwind(panic);
        });
        if step.is_ready() {
            world.resource_mut::<Timers>().cancel(Timer::of(timer));
            return;
        }
        let want = open(&slot).take();
        let (time, frame, ear) = match want {
            Some(Want::Act(act)) => {
                let is_there = act(world, who);
                count += 1;
                let mut timers = world.resource_mut::<Timers>();
                // It can have stopped itself.
                if !is_there || !timers.walks.has(timer) {
                    timers.cancel(Timer::of(timer));
                    return;
                }
                if count < TOO_MANY {
                    continue;
                }
                let object = world.get::<Name>(who.0).map_or("?", Name::as_str);
                log::error!(
                    "steps on \"{object}\" do {TOO_MANY} things without waiting: put a \
                     `next_tick().await` into the loop"
                );
                // The answer of what was done is there, so it goes on as if nothing was.
                (Some(Time::NextTick), false, None)
            }
            Some(Want::Until(mut ask)) => {
                match ask(world, who) {
                    Some(true) => continue,
                    Some(false) => {}
                    None => {
                        world.resource_mut::<Timers>().cancel(Timer::of(timer));
                        return;
                    }
                }
                let mut timers = world.resource_mut::<Timers>();
                if let Some(walk) = timers.walks.all.get_mut(&timer) {
                    walk.ask = Some(Mutex::new(ask));
                }
                (Some(Time::NextTick), false, None)
            }
            Some(Want::Wait { time, frame, ear }) => (time, frame, ear),
            // It waits for something that is not from here, and is asked again and again.
            None => (Some(Time::NextTick), true, None),
        };
        let seconds = match time {
            Some(Time::Seconds(seconds)) => ticks_of(world, seconds),
            _ => 0.0,
        };
        let hears = ear.is_some();
        if let Some(ear) = ear {
            ear(world, who.0, timer);
        }
        let mut timers = world.resource_mut::<Timers>();
        let Some(walk) = timers.walks.all.get_mut(&timer) else {
            return;
        };
        walk.block = Some(block);
        walk.hears = hears;
        let (turn, clock) = (walk.turn, walk.clock);
        if frame {
            timers.walks.frame.push((timer, turn));
        }
        let ticks = match time {
            None => return,
            Some(Time::NextTick) => {
                timers.walks.tick.push((timer, turn));
                return;
            }
            Some(Time::Ticks(ticks)) => ticks,
            Some(Time::Seconds(_)) => seconds,
        };
        // Never in the same tick, or it could go on for ever.
        timers.wake(timer, who, turn, (clock + ticks).max(now + 1.0));
        return;
    }
}

/// A time for which a block waited has come.
pub(crate) fn ring(world: &mut World, timer: u64, turn: u32, clock: f64) {
    let walks = &world.resource::<Timers>().walks;
    if walks.all.get(&timer).is_some_and(|w| w.turn == turn) {
        go(world, timer, Some(clock));
    }
}

/// Runs in every tick, before all timers.
pub(crate) fn tick(world: &mut World) {
    let mut timers = world.resource_mut::<Timers>();
    if timers.walks.tick.is_empty() {
        return;
    }
    for (timer, turn) in std::mem::take(&mut timers.walks.tick) {
        let mut timers = world.resource_mut::<Timers>();
        let walk = timers.walks.all.get_mut(&timer);
        let Some(walk) = walk.filter(|w| w.turn == turn) else {
            continue;
        };
        let (who, ask) = (walk.who, walk.ask.take());
        let Some(mut ask) = ask else {
            go(world, timer, None);
            continue;
        };
        let is_so = (ask.get_mut().unwrap_or_else(PoisonError::into_inner))(world, who);
        let mut timers = world.resource_mut::<Timers>();
        match (is_so, timers.walks.all.get_mut(&timer)) {
            (Some(true), Some(_)) => go(world, timer, None),
            (Some(false), Some(walk)) => {
                walk.ask = Some(ask);
                timers.walks.tick.push((timer, turn));
            }
            _ => timers.cancel(Timer::of(timer)),
        }
    }
}

/// Runs in every frame, before all scripts.
pub(crate) fn pass(world: &mut World) {
    let mut timers = world.resource_mut::<Timers>();
    if timers.walks.frame.is_empty() {
        return;
    }
    for (timer, turn) in std::mem::take(&mut timers.walks.frame) {
        let walks = &world.resource::<Timers>().walks;
        if walks.all.get(&timer).is_some_and(|w| w.turn == turn) {
            go(world, timer, None);
        }
    }
}

/// The steps of a script go with it.
pub(crate) fn finish(world: &mut World, who: Who) {
    let Some(mut timers) = world.get_resource_mut::<Timers>() else {
        return;
    };
    timers.end_walks(who);
}

impl Me<'_> {
    /// Does one thing after the other, with time in between. The steps are ordinary Rust, with
    /// loops and conditions, in which every wait has an `.await` behind it. They begin once the
    /// script has done what it does now, and end when the script goes.
    ///
    /// ```
    /// use ae_script::{Me, Script, Steps, ease, script};
    /// use ae_world::glam::Vec3;
    ///
    /// script! {
    ///     /// Opens three times, and lets everybody through.
    ///     pub struct Gate {
    ///         /// How high it goes.
    ///         height: f32 = 3.0,
    ///         closed: Vec3,
    ///     }
    /// }
    ///
    /// impl Script for Gate {
    ///     fn start(&mut self, me: &mut Me) {
    ///         self.closed = me.position();
    ///         me.steps(|it: Steps<Self>| async move {
    ///             for _ in 0..3 {
    ///                 it.wait(2.0).await;
    ///                 it.over(1.0, |gate, me, part| {
    ///                     me.set_position(gate.closed + Vec3::Y * gate.height * ease(part));
    ///                 })
    ///                 .await;
    ///                 it.wait(5.0).await;
    ///                 it.act(|gate, me| me.set_position(gate.closed)).await;
    ///             }
    ///         });
    ///     }
    /// }
    /// ```
    ///
    /// The [`Timer`] stops them with [`cancel`](Self::cancel), and
    /// [`is_waiting`](Self::is_waiting) says whether they still go on.
    pub fn steps<S: Script, F: Future<Output = ()> + Send + 'static>(
        &mut self,
        steps: impl FnOnce(Steps<S>) -> F,
    ) -> Timer {
        let Some(who) = birth::<S>(self.look(), self.entity()) else {
            return Timer::default();
        };
        let slot = Slot::default();
        let block = steps(Steps {
            slot: Arc::clone(&slot),
            of: PhantomData,
        });
        let world = self.world();
        let mut timers = world.resource_mut::<Timers>();
        let timer = timers.new_timer();
        let walk = Walk {
            who,
            block: Some(Mutex::new(Box::pin(block))),
            slot,
            ask: None,
            turn: 0,
            clock: 0.0,
            hears: false,
        };
        timers.walks.add(timer, walk);
        world.resource_mut::<Wishes>().0.push(Wish::Go(timer));
        Timer::of(timer)
    }
}
