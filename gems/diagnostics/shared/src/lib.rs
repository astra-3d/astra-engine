//! A gem that logs how long ticks and gems take.
//!
//! ```text
//! INFO ae_gem_diagnostics: ticks=100 average=1.2ms longest=3.4ms dropped=0
//! INFO ae_gem_diagnostics: gem=my-game-shared 0.1.0 average=1.1ms
//! ```
//!
//! # Network
//!
//! Nothing here replicates or persists.

use std::num::NonZeroU32;
use std::time::Duration;

use astra_engine::prelude::*;

/// Logs tick and gem times at a fixed interval, and turns the timing of gems on.
#[derive(Clone, Copy, Debug)]
pub struct DiagnosticsGem {
    /// How many ticks each report covers.
    pub every: NonZeroU32,
}

impl Default for DiagnosticsGem {
    /// Every 100 ticks, which is 5 seconds at the default rate.
    fn default() -> Self {
        Self {
            every: NonZeroU32::new(100).unwrap(),
        }
    }
}

impl Gem for DiagnosticsGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        app.time_gems(true)
            .insert_resource(Report {
                every: self.every.get(),
                ..Report::default()
            })
            .add_systems(FixedUpdate, measure);
    }
}

/// The report being collected, and the last one that was finished.
#[derive(Resource, Debug, Default)]
pub struct Report {
    every: u32,
    ticks: u32,
    total: Duration,
    longest: Duration,
    gems_before: Vec<Duration>,
    last: Option<Summary>,
}

/// One finished report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    /// Ticks it covers.
    pub ticks: u32,
    /// Average time of a tick.
    pub average: Duration,
    /// Time of the longest tick.
    pub longest: Duration,
}

impl Report {
    /// The last finished report.
    pub fn last(&self) -> Option<Summary> {
        self.last
    }
}

fn measure(
    mut report: ResMut<Report>,
    time: Res<TickTime>,
    stats: Res<TickStats>,
    gems: Option<Res<GemTimes>>,
) {
    // The time of a tick is known in the next one.
    if time.tick == 1 {
        return;
    }
    let report = &mut *report;
    report.ticks += 1;
    report.total += stats.last;
    report.longest = report.longest.max(stats.last);
    if report.ticks < report.every {
        return;
    }
    let summary = Summary {
        ticks: report.ticks,
        average: report.total / report.ticks,
        longest: report.longest,
    };
    log::info!(
        ticks = summary.ticks,
        average = ?summary.average,
        longest = ?summary.longest,
        dropped = stats.dropped,
    );
    if let Some(gems) = gems {
        for (i, (gem, total)) in gems.iter().enumerate() {
            if report.gems_before.len() == i {
                report.gems_before.push(Duration::ZERO);
            }
            let spent = total - report.gems_before[i];
            report.gems_before[i] = total;
            log::info!(gem = %gem, average = ?spent / summary.ticks);
        }
    }
    report.last = Some(summary);
    report.ticks = 0;
    report.total = Duration::ZERO;
    report.longest = Duration::ZERO;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_covers_the_ticks_it_says() {
        let mut app = App::new();
        app.add_gem(DiagnosticsGem {
            every: NonZeroU32::new(4).unwrap(),
        })
        .add_systems(FixedUpdate, || {
            std::thread::sleep(Duration::from_millis(2));
        });
        app.run_ticks(4).unwrap();
        assert_eq!(app.world().resource::<Report>().last(), None);
        app.run_ticks(1).unwrap();
        let summary = app.world().resource::<Report>().last().unwrap();
        assert_eq!(summary.ticks, 4);
        assert!(summary.average >= Duration::from_millis(2), "{summary:?}");
        assert!(summary.longest >= summary.average, "{summary:?}");
    }
}
