//! The fixed tick: how often a simulation steps, and how real time becomes ticks.

use std::fmt;
use std::num::NonZeroU32;
use std::time::Duration;

/// How many ticks a simulation runs per second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TickRate(NonZeroU32);

impl TickRate {
    /// The highest supported rate. Above it, the length of a tick would lose precision.
    pub const MAX_HZ: u32 = 1_000;

    /// 20 ticks per second.
    pub const DEFAULT: Self = Self(NonZeroU32::new(20).unwrap());

    /// A rate in ticks per second, or `None` outside `1..=`[`MAX_HZ`](Self::MAX_HZ).
    pub const fn new(hz: u32) -> Option<Self> {
        match NonZeroU32::new(hz) {
            Some(n) if hz <= Self::MAX_HZ => Some(Self(n)),
            _ => None,
        }
    }

    /// Ticks per second.
    pub const fn hz(self) -> u32 {
        self.0.get()
    }

    /// The length of one tick, rounded down to a nanosecond.
    pub const fn period(self) -> Duration {
        Duration::from_nanos(1_000_000_000 / self.0.get() as u64)
    }
}

impl Default for TickRate {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl fmt::Display for TickRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} Hz", self.hz())
    }
}

/// Turns elapsed real time into a whole number of ticks.
///
/// After a stall it runs at most [`MAX_CATCH_UP`](Self::MAX_CATCH_UP) ticks at once and
/// drops the rest. Without the limit, a server that is too slow would owe more ticks after
/// each step than before it and never recover.
#[derive(Clone, Debug)]
pub struct FixedClock {
    period: Duration,
    owed: Duration,
    dropped: u64,
}

impl FixedClock {
    /// The most ticks one call to [`advance`](Self::advance) returns.
    pub const MAX_CATCH_UP: u32 = 5;

    /// A clock that owes nothing yet.
    pub const fn new(rate: TickRate) -> Self {
        Self {
            period: rate.period(),
            owed: Duration::ZERO,
            dropped: 0,
        }
    }

    /// Adds elapsed time and returns how many ticks to run now.
    pub fn advance(&mut self, elapsed: Duration) -> u32 {
        self.owed = self.owed.saturating_add(elapsed);
        let period = self.period.as_nanos();
        let due = self.owed.as_nanos() / period;
        let run = due.min(u128::from(Self::MAX_CATCH_UP));
        self.owed = Duration::from_nanos((self.owed.as_nanos() % period) as u64);
        self.dropped = self
            .dropped
            .saturating_add(u64::try_from(due - run).unwrap_or(u64::MAX));
        run as u32
    }

    /// Time until the next tick is due.
    pub fn until_next(&self) -> Duration {
        self.period - self.owed
    }

    /// How far real time is between the last tick and the next, from 0 up to 1. Drawing
    /// blends the last two ticks by this.
    pub fn fraction(&self) -> f32 {
        // Rounding must not give 1, which belongs to the next tick.
        (self.owed.as_secs_f64() / self.period.as_secs_f64()).min(0.999_999) as f32
    }

    /// Ticks given up because the simulation could not keep up.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock(hz: u32) -> FixedClock {
        FixedClock::new(TickRate::new(hz).unwrap())
    }

    #[test]
    fn rates_outside_the_range_are_refused() {
        assert_eq!(TickRate::new(0), None);
        assert_eq!(TickRate::new(TickRate::MAX_HZ + 1), None);
        assert_eq!(TickRate::default().period(), Duration::from_millis(50));
    }

    #[test]
    fn fractions_of_a_tick_add_up() {
        let mut clock = clock(20);
        assert_eq!(clock.advance(Duration::from_millis(30)), 0);
        assert_eq!(clock.until_next(), Duration::from_millis(20));
        assert!((clock.fraction() - 0.6).abs() < 1e-6);
        assert_eq!(clock.advance(Duration::from_millis(30)), 1);
        assert_eq!(clock.until_next(), Duration::from_millis(40));
    }

    #[test]
    fn small_steps_give_the_same_ticks_as_one_second() {
        let mut clock = clock(20);
        let ticks: u32 = (0..1_000)
            .map(|_| clock.advance(Duration::from_millis(1)))
            .sum();
        assert_eq!((ticks, clock.dropped()), (20, 0));
    }

    #[test]
    fn a_long_stall_is_dropped_and_counted() {
        let mut clock = clock(20);
        assert_eq!(
            clock.advance(Duration::from_secs(1)),
            FixedClock::MAX_CATCH_UP
        );
        assert_eq!(clock.dropped(), 15);
        assert_eq!(clock.advance(Duration::from_millis(50)), 1);
        // The longest time there is must not overflow.
        assert_eq!(clock.advance(Duration::MAX), FixedClock::MAX_CATCH_UP);
    }
}
