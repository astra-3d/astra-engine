//! The application and its headless runner.

use std::thread;
use std::time::{Duration, Instant};

use ae_core::log;
use ae_core::time::{FixedClock, TickRate};
use ae_ecs::prelude::*;
use ae_ecs::schedule::{InternedSystemSet, SingleThreadedExecutor};
use ae_ecs::system::ScheduleSystem;
use ae_ecs::tasks::{ComputeTaskPool, TaskPool};

use crate::exit::{AppExit, ExitRequest};
use crate::gem::{self, AddedGem, Gem, GemErrors, GemInfo};
use crate::gem_time::Owners;

/// Runs once, before the first tick.
#[derive(ScheduleLabel, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Startup;

/// Runs every tick, at the application's [`TickRate`].
#[derive(ScheduleLabel, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FixedUpdate;

/// Runs at the end of every tick, for systems that record what the tick did. Rules belong
/// in [`FixedUpdate`].
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct FixedLast;

/// Runs every frame, after the ticks that were due. Only applications with a window have
/// frames. Read input and move cameras here; rules belong in [`FixedUpdate`].
#[derive(ScheduleLabel, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Update;

/// Runs every frame after [`Update`], and draws. Systems here must not change the
/// simulation.
#[derive(ScheduleLabel, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Render;

/// The frame that is running.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct FrameTime {
    /// The number of the frame, starting with 1.
    pub frame: u64,
    /// Time since the previous frame. A window evens it out, and over many frames it is real
    /// time.
    pub delta: Duration,
    /// The same without [`GameSpeed`], for menus that move while the game is paused.
    pub real: Duration,
    /// How far real time is between the last tick and the next, from 0 up to 1.
    pub fraction: f32,
}

type Runner = Box<dyn FnOnce(&mut App) -> AppExit + Send + Sync>;

/// The tick that is running.
#[derive(Resource, Clone, Copy, Debug)]
pub struct TickTime {
    /// The number of the tick. The first is 1, and it is 0 during [`Startup`].
    pub tick: u64,
    /// Simulated time per tick. It never varies, so results do not depend on the machine.
    pub delta: Duration,
}

/// How fast real time goes on for this application, for clients that have to stay in step
/// with a server. 1 is as usual, and it stays between 0.95 and 1.05. The length of a tick for
/// the simulation does not change.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct TickPace(pub f32);

/// How fast the time of the game goes: 1 is as usual, 0.5 is slow motion, and at 0 there are no
/// ticks at all. It stays between 0 and 10. The length of a tick does not change, only how many
/// there are.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct GameSpeed(pub f32);

impl Default for GameSpeed {
    fn default() -> Self {
        Self(1.0)
    }
}

impl GameSpeed {
    /// How much time passes in the game in a real time.
    pub fn scale(self, real: Duration) -> Duration {
        // The usual case stays exact.
        if self.0 == 1.0 {
            return real;
        }
        let speed = if self.0.is_nan() { 1.0 } else { self.0 };
        real.mul_f32(speed.clamp(0.0, 10.0))
    }
}

impl Default for TickPace {
    fn default() -> Self {
        Self(1.0)
    }
}

/// How long before the end of the real time that has passed the running tick was due. With
/// the time now, that gives a moment which does not depend on how late a thread wakes up.
/// It is 0 in [`App::run_ticks`].
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct TickAge(pub Duration);

/// Runs when the game is held from outside and gets no frames for a while, as when somebody
/// pauses it in the editor. For what goes on by itself otherwise, such as sound.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Suspend;

/// Runs once when an application that [runs](App::run) ends, however that came. Everything is
/// still there. For what wants to say good-bye, such as scripts.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Leave;

/// Runs when the game goes on after [`Suspend`].
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Resume;

/// How well the application keeps up.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct TickStats {
    /// Real time the previous tick took.
    pub last: Duration,
    /// Ticks skipped because the application was too slow.
    pub dropped: u64,
}

/// One world, the systems that run in it, and the gems both came from.
///
/// Gems are built when the application first runs, or by [`build`](Self::build).
///
/// A schedule runs its systems one after another. With little work in a world, handing
/// systems to threads costs more than it saves; `benches/tick.rs` has the figures. A single
/// system can still spread over threads with `par_iter`.
pub struct App {
    #[cfg(feature = "hot-patching")]
    patches_seen: u64,
    world: World,
    gems: Vec<AddedGem>,
    built: Option<Vec<GemInfo>>,
    started: bool,
    rate: TickRate,
    time_gems: bool,
    clock: FixedClock,
    runner: Option<Runner>,
    /// Ticks left before [`run`](App::run) ends by itself.
    tick_limit: u64,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    /// The environment variable that ends [`run`](Self::run) after a number of ticks.
    pub const EXIT_AFTER_TICKS: &'static str = "AE_EXIT_AFTER_TICKS";

    /// An application with no gems, at the default [`TickRate`].
    pub fn new() -> Self {
        // `par_iter` panics without this pool.
        ComputeTaskPool::get_or_init(TaskPool::default);
        let mut world = World::new();
        world.init_resource::<Schedules>();
        world.init_resource::<ExitRequest>();
        world.init_resource::<TickStats>();
        world.init_resource::<TickPace>();
        world.init_resource::<GameSpeed>();
        world.init_resource::<TickAge>();
        world.init_resource::<FrameTime>();
        let rate = TickRate::default();
        world.insert_resource(TickTime {
            tick: 0,
            delta: rate.period(),
        });
        let mut app = Self {
            #[cfg(feature = "hot-patching")]
            patches_seen: 0,
            world,
            gems: Vec::new(),
            built: None,
            started: false,
            rate,
            time_gems: cfg!(debug_assertions),
            clock: FixedClock::new(rate),
            runner: None,
            tick_limit: u64::MAX,
        };
        // These exist from the start, so running them needs no check.
        app.schedule(Startup);
        app.schedule(FixedUpdate);
        app.schedule(FixedLast);
        app.schedule(Update);
        app.schedule(Render);
        app
    }

    /// Adds a gem. The order of adding does not matter.
    ///
    /// # Panics
    ///
    /// If the application is already built.
    pub fn add_gem<G: Gem>(&mut self, gem: G) -> &mut Self {
        assert!(
            self.built.is_none(),
            "gems have to be added before the application first runs"
        );
        self.gems.push(AddedGem::new(gem));
        self
    }

    /// Adds systems to a schedule, creating the schedule if it is new.
    pub fn add_systems<M>(
        &mut self,
        schedule: impl ScheduleLabel,
        systems: impl IntoScheduleConfigs<ScheduleSystem, M>,
    ) -> &mut Self {
        self.schedule(schedule).add_systems(systems);
        self
    }

    /// Orders system sets in a schedule, or gives them conditions.
    pub fn configure_sets<M>(
        &mut self,
        schedule: impl ScheduleLabel,
        sets: impl IntoScheduleConfigs<InternedSystemSet, M>,
    ) -> &mut Self {
        self.schedule(schedule).configure_sets(sets);
        self
    }

    /// Adds a resource with its default value, unless it is present.
    pub fn init_resource<R: Resource + FromWorld>(&mut self) -> &mut Self {
        self.world.init_resource::<R>();
        self
    }

    /// Adds a resource, replacing one of the same type.
    pub fn insert_resource<R: Resource>(&mut self, resource: R) -> &mut Self {
        self.world.insert_resource(resource);
        self
    }

    /// Sets how many ticks run per second.
    pub fn set_tick_rate(&mut self, rate: TickRate) -> &mut Self {
        self.rate = rate;
        self.clock = FixedClock::new(rate);
        self.world.resource_mut::<TickTime>().delta = rate.period();
        self
    }

    /// Replaces the loop that [`run`](Self::run) uses. A gem that opens a window does this,
    /// because the system's event loop has to be in charge. The runner calls
    /// [`frame`](Self::frame). The last one set wins.
    pub fn set_runner(
        &mut self,
        runner: impl FnOnce(&mut App) -> AppExit + Send + Sync + 'static,
    ) -> &mut Self {
        self.runner = Some(Box::new(runner));
        self
    }

    /// Turns the measuring of [`GemTimes`](crate::GemTimes) on or off. It is on in debug
    /// builds. When off, systems run exactly as they were added.
    ///
    /// Takes effect when the application is built.
    pub fn time_gems(&mut self, on: bool) -> &mut Self {
        self.time_gems = on;
        self
    }

    /// The world.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// The world, to change it.
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    /// The gems in the order they were built; empty before that.
    pub fn gems(&self) -> &[GemInfo] {
        self.built.as_deref().unwrap_or_default()
    }

    /// Builds the gems. Running the application does this first, so call it only to
    /// inspect the result. Does nothing the second time.
    ///
    /// # Errors
    ///
    /// Reports everything that is wrong with the list of gems. The application cannot be
    /// used after that.
    pub fn build(&mut self) -> Result<(), GemErrors> {
        if self.built.is_some() {
            return Ok(());
        }
        let gems = gem::sort(std::mem::take(&mut self.gems))?;
        let mut owners = Owners::default();
        owners.skip_present(self.world.resource());
        let mut infos = Vec::with_capacity(gems.len());
        for added in &gems {
            added.gem.build(self);
            let info = added.gem.info();
            log::debug!(gem = %info, "built");
            owners.claim_new(info, self.world.resource());
            infos.push(info);
        }
        if !self.gems.is_empty() {
            return Err(GemErrors {
                added_while_building: self.gems.iter().map(AddedGem::path).collect(),
                ..GemErrors::default()
            });
        }
        if self.time_gems {
            let times = owners.install_timers(&mut self.world.resource_mut());
            self.world.insert_resource(times);
        }
        // Again for all, since a gem can create schedules without going through `App`.
        for (_, schedule) in self.world.resource_mut::<Schedules>().iter_mut() {
            schedule.set_executor(SingleThreadedExecutor::new());
        }
        self.built = Some(infos);
        Ok(())
    }

    /// Runs a number of ticks as fast as possible, stopping early if a system asks to exit.
    /// For tests, benchmarks and tools.
    ///
    /// # Errors
    ///
    /// Fails like [`build`](Self::build).
    pub fn run_ticks(&mut self, ticks: u64) -> Result<Option<AppExit>, GemErrors> {
        self.start()?;
        for _ in 0..ticks {
            if let Some(exit) = self.exit_requested() {
                return Ok(Some(exit));
            }
            self.tick();
        }
        Ok(self.exit_requested())
    }

    /// Runs in real time until a system asks to exit through [`ExitRequest`]. Without a
    /// gem that sets a runner there is no window, and only ticks run.
    ///
    /// Problems with the gems are printed and end the application with an error. The
    /// environment variable `AE_EXIT_AFTER_TICKS` ends it after that many ticks, for smoke
    /// tests and measurements.
    pub fn run(&mut self) -> AppExit {
        let limit = match std::env::var(Self::EXIT_AFTER_TICKS) {
            Err(_) => u64::MAX,
            Ok(text) => match text.parse() {
                Ok(ticks) => ticks,
                Err(_) => {
                    eprintln!("{} is not a number: {text}", Self::EXIT_AFTER_TICKS);
                    return AppExit::ERROR;
                }
            },
        };
        if let Err(errors) = self.start() {
            // Not only logged: a program without a logger must not fail silently.
            eprintln!("error: {errors}");
            return AppExit::ERROR;
        }
        log::info!(rate = %self.rate, gems = self.gems().len(), "running");
        self.tick_limit = limit;
        let exit = match self.runner.take() {
            Some(runner) => runner(self),
            None => self.run_ticks_in_time(),
        };
        // Nobody has to have asked for it.
        _ = self.world.try_run_schedule(Leave);
        exit
    }

    fn run_ticks_in_time(&mut self) -> AppExit {
        let mut before = Instant::now();
        loop {
            let now = Instant::now();
            if let Some(exit) = self.advance(now - before) {
                return exit;
            }
            before = now;
            thread::sleep(self.clock.until_next().saturating_sub(before.elapsed()));
        }
    }

    /// Runs one frame: the ticks that are due after `elapsed` real time, then [`Update`]
    /// and [`Render`]. Returns the exit once a system has asked for it. For runners.
    ///
    /// # Panics
    ///
    /// If the application has not started. Runners are only called after that.
    pub fn frame(&mut self, elapsed: Duration) -> Option<AppExit> {
        assert!(self.started, "the application has not started");
        if let Some(exit) = self.advance(elapsed) {
            return Some(exit);
        }
        let speed = *self.world.resource::<GameSpeed>();
        let mut time = self.world.resource_mut::<FrameTime>();
        time.frame += 1;
        time.delta = speed.scale(elapsed);
        time.real = elapsed;
        time.fraction = self.clock.fraction();
        self.apply_patches();
        self.world.run_schedule(Update);
        self.world.run_schedule(Render);
        self.exit_requested()
    }

    /// Runs the ticks that are due after `elapsed` real time, and nothing else. Returns the
    /// exit once a system has asked for it. For programs that run several applications.
    ///
    /// # Panics
    ///
    /// If the application has not started, which `run_ticks(0)` does.
    pub fn advance(&mut self, elapsed: Duration) -> Option<AppExit> {
        assert!(self.started, "the application has not started");
        let elapsed = self.world.resource::<GameSpeed>().scale(elapsed);
        let pace = self.world.resource::<TickPace>().0;
        // The usual case stays exact.
        let elapsed = if pace == 1.0 {
            elapsed
        } else {
            elapsed.mul_f32(pace.clamp(0.95, 1.05))
        };
        let due = self.clock.advance(elapsed);
        let dropped = self.clock.dropped();
        let mut stats = self.world.resource_mut::<TickStats>();
        if stats.dropped != dropped {
            log::warn!(ticks = dropped - stats.dropped, "too slow, skipped ticks");
            stats.dropped = dropped;
        }
        let period = self.rate.period();
        let newest = period.saturating_sub(self.clock.until_next());
        for i in 0..due {
            if self.tick_limit == 0 {
                break;
            }
            let age = newest + period * (due - 1 - i);
            self.world.resource_mut::<TickAge>().0 = age;
            self.tick_limit -= 1;
            self.tick();
            if self.exit_requested().is_some() {
                break;
            }
        }
        self.world.resource_mut::<TickAge>().0 = Duration::ZERO;
        self.exit_requested()
            .or((self.tick_limit == 0).then_some(AppExit::Success))
    }

    /// Real time until the next tick is due, as of the last [`advance`](Self::advance).
    pub fn until_next_tick(&self) -> Duration {
        self.clock.until_next()
    }

    fn start(&mut self) -> Result<(), GemErrors> {
        self.build()?;
        if !self.started {
            self.started = true;
            #[cfg(feature = "hot-patching")]
            crate::patch::connect();
            self.world.run_schedule(Startup);
        }
        Ok(())
    }

    fn tick(&mut self) {
        let start = Instant::now();
        self.apply_patches();
        self.world.resource_mut::<TickTime>().tick += 1;
        self.world.run_schedule(FixedUpdate);
        self.world.run_schedule(FixedLast);
        // Without this, the record of removed components grows with every tick.
        self.world.clear_trackers();
        self.world.resource_mut::<TickStats>().last = start.elapsed();
    }

    /// Between schedules, so that one never mixes old and new code.
    fn apply_patches(&mut self) {
        #[cfg(feature = "hot-patching")]
        crate::patch::update(&mut self.world, &mut self.patches_seen);
    }

    fn exit_requested(&self) -> Option<AppExit> {
        self.world.resource::<ExitRequest>().requested()
    }

    fn schedule(&mut self, label: impl ScheduleLabel) -> &mut Schedule {
        let label = label.intern();
        let schedules = self.world.resource_mut::<Schedules>().into_inner();
        if !schedules.contains(label) {
            let mut schedule = Schedule::new(label);
            schedule.set_executor(SingleThreadedExecutor::new());
            schedules.insert(schedule);
        }
        schedules.entry(label)
    }
}
