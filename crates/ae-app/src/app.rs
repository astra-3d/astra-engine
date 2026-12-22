//! The application and its headless runner.

use std::thread;
use std::time::{Duration, Instant};

use ae_core::log;
use ae_core::time::{FixedClock, TickRate};
use ae_ecs::prelude::*;
use ae_ecs::schedule::SingleThreadedExecutor;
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

/// The tick that is running.
#[derive(Resource, Clone, Copy, Debug)]
pub struct TickTime {
    /// The number of the tick. The first is 1, and it is 0 during [`Startup`].
    pub tick: u64,
    /// Simulated time per tick. It never varies, so results do not depend on the machine.
    pub delta: Duration,
}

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
    world: World,
    gems: Vec<AddedGem>,
    built: Option<Vec<GemInfo>>,
    started: bool,
    rate: TickRate,
    time_gems: bool,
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
        let rate = TickRate::default();
        world.insert_resource(TickTime {
            tick: 0,
            delta: rate.period(),
        });
        let mut app = Self {
            world,
            gems: Vec::new(),
            built: None,
            started: false,
            rate,
            time_gems: cfg!(debug_assertions),
        };
        // Both exist from the start, so running them needs no check.
        app.schedule(Startup);
        app.schedule(FixedUpdate);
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
        self.world.resource_mut::<TickTime>().delta = rate.period();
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

    /// Runs in real time, without a window, until a system asks to exit through
    /// [`ExitRequest`].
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
        self.run_in_real_time(limit)
    }

    fn run_in_real_time(&mut self, limit: u64) -> AppExit {
        let mut clock = FixedClock::new(self.rate);
        let mut before = Instant::now();
        let mut done = 0;
        loop {
            let now = Instant::now();
            let due = clock.advance(now - before);
            before = now;
            let dropped = clock.dropped();
            let mut stats = self.world.resource_mut::<TickStats>();
            if stats.dropped != dropped {
                log::warn!(ticks = dropped - stats.dropped, "too slow, skipped ticks");
                stats.dropped = dropped;
            }
            for _ in 0..due {
                if done == limit {
                    break;
                }
                self.tick();
                done += 1;
                if self.exit_requested().is_some() {
                    break;
                }
            }
            if let Some(exit) = self.exit_requested() {
                return exit;
            }
            if done == limit {
                return AppExit::Success;
            }
            thread::sleep(clock.until_next().saturating_sub(before.elapsed()));
        }
    }

    fn start(&mut self) -> Result<(), GemErrors> {
        self.build()?;
        if !self.started {
            self.started = true;
            self.world.run_schedule(Startup);
        }
        Ok(())
    }

    fn tick(&mut self) {
        let start = Instant::now();
        self.world.resource_mut::<TickTime>().tick += 1;
        self.world.run_schedule(FixedUpdate);
        // Without this, the record of removed components grows with every tick.
        self.world.clear_trackers();
        self.world.resource_mut::<TickStats>().last = start.elapsed();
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
