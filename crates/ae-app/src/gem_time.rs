//! How much time each gem's systems take.

use std::any::TypeId;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use ae_ecs::prelude::*;
use ae_ecs::schedule::{InternedScheduleLabel, SystemKey, SystemWithAccess};
use ae_ecs::system::{Adapt, AdapterSystem, RunSystemError, SystemIn};

use crate::GemInfo;

/// The time spent in the systems of each gem since the application started.
///
/// Present once timing is on, see [`App::time_gems`](crate::App::time_gems). It covers the
/// systems a gem adds while it is built. Applying commands, run conditions and observers
/// are not included. If systems run at the same time, the sum can exceed the tick.
#[derive(Resource, Debug)]
pub struct GemTimes(Vec<(GemInfo, Arc<AtomicU64>)>);

impl GemTimes {
    /// Every gem with its total time, in the order the gems were built.
    pub fn iter(&self) -> impl Iterator<Item = (GemInfo, Duration)> {
        self.0
            .iter()
            .map(|(gem, nanos)| (*gem, Duration::from_nanos(nanos.load(Ordering::Relaxed))))
    }
}

type Place = (InternedScheduleLabel, SystemKey);

/// Remembers which gem added which system.
#[derive(Default)]
pub(crate) struct Owners {
    seen: HashSet<Place>,
    owned: Vec<(Place, usize)>,
    gems: Vec<GemInfo>,
}

impl Owners {
    /// Marks the systems present now as belonging to no gem.
    pub(crate) fn skip_present(&mut self, schedules: &Schedules) {
        self.seen.extend(places(schedules));
    }

    /// Gives the systems that are new since the last call to `gem`.
    pub(crate) fn claim_new(&mut self, gem: GemInfo, schedules: &Schedules) {
        let index = self.gems.len();
        self.gems.push(gem);
        for place in places(schedules) {
            if self.seen.insert(place) {
                self.owned.push((place, index));
            }
        }
    }

    /// Puts a timer around every owned system.
    ///
    /// Must happen before the schedules first run. A system that has been initialised has
    /// its data access recorded beside it, and replacing it would lose that record.
    pub(crate) fn install_timers(self, schedules: &mut Schedules) -> GemTimes {
        let times = GemTimes(
            self.gems
                .into_iter()
                .map(|gem| (gem, Arc::default()))
                .collect(),
        );
        for ((label, key), gem) in self.owned {
            let Some(schedule) = schedules.get_mut(label) else {
                continue;
            };
            let Some(slot) = schedule.graph_mut().systems.get_mut(key) else {
                continue;
            };
            // The executor recognises this one by its type, which a wrapper would hide.
            if slot.system_type() == TypeId::of::<ApplyDeferred>() {
                continue;
            }
            let name = slot.name();
            let placeholder = SystemWithAccess::new(Box::new(IntoSystem::into_system(|| {})));
            let system = std::mem::replace(slot, placeholder);
            let timer = Timer(times.0[gem].1.clone());
            *slot = SystemWithAccess::new(Box::new(AdapterSystem::new(timer, system, name)));
        }
        times
    }
}

fn places(schedules: &Schedules) -> impl Iterator<Item = Place> {
    schedules.iter().flat_map(|(_, schedule)| {
        let systems = schedule.graph().systems.iter();
        systems.map(|(key, ..)| (schedule.label(), key))
    })
}

struct Timer(Arc<AtomicU64>);

impl<S: System<In = (), Out = ()>> Adapt<S> for Timer {
    type In = ();
    type Out = ();

    fn adapt(
        &mut self,
        (): (),
        run_system: impl FnOnce(SystemIn<'_, S>) -> Result<(), RunSystemError>,
    ) -> Result<(), RunSystemError> {
        let start = Instant::now();
        let result = run_system(());
        let nanos = u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
        self.0.fetch_add(nanos, Ordering::Relaxed);
        result
    }
}
