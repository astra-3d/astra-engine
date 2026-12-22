//! Congestion control for games.

use std::any::Any;
use std::sync::Arc;
use std::time::Instant;

use quinn::congestion::{Controller, ControllerFactory, CubicConfig};

/// Bytes that may always be under way. Enough for 64 KB/s when an answer takes half a second.
const FLOOR: u64 = 32 * 1024;

/// CUBIC, but it does not slow down below what a game needs.
///
/// CUBIC takes every lost packet for a full line. On a line that just loses some, it ends up
/// so slow that the inputs of a player wait in line. A game has a budget of its own, and
/// sending less than that only makes everything old. If nothing at all arrives any more, the
/// floor does not count, so a dead line is not flooded.
struct Steady {
    cubic: Box<dyn Controller>,
    is_dead: bool,
}

impl Controller for Steady {
    fn on_sent(&mut self, now: Instant, bytes: u64, last_packet_number: u64) {
        self.cubic.on_sent(now, bytes, last_packet_number);
    }

    fn on_ack(
        &mut self,
        now: Instant,
        sent: Instant,
        bytes: u64,
        app_limited: bool,
        rtt: &quinn_proto::RttEstimator,
    ) {
        self.is_dead = false;
        self.cubic.on_ack(now, sent, bytes, app_limited, rtt);
    }

    fn on_end_acks(
        &mut self,
        now: Instant,
        in_flight: u64,
        app_limited: bool,
        largest_packet_num_acked: Option<u64>,
    ) {
        self.cubic
            .on_end_acks(now, in_flight, app_limited, largest_packet_num_acked);
    }

    fn on_congestion_event(
        &mut self,
        now: Instant,
        sent: Instant,
        is_persistent_congestion: bool,
        lost_bytes: u64,
    ) {
        self.is_dead |= is_persistent_congestion;
        self.cubic
            .on_congestion_event(now, sent, is_persistent_congestion, lost_bytes);
    }

    fn on_mtu_update(&mut self, new_mtu: u16) {
        self.cubic.on_mtu_update(new_mtu);
    }

    fn window(&self) -> u64 {
        let floor = if self.is_dead { 0 } else { FLOOR };
        self.cubic.window().max(floor)
    }

    fn clone_box(&self) -> Box<dyn Controller> {
        Box::new(Self {
            cubic: self.cubic.clone_box(),
            is_dead: self.is_dead,
        })
    }

    fn initial_window(&self) -> u64 {
        self.cubic.initial_window()
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
}

#[derive(Default)]
pub struct SteadyConfig(Arc<CubicConfig>);

impl ControllerFactory for SteadyConfig {
    fn build(self: Arc<Self>, now: Instant, current_mtu: u16) -> Box<dyn Controller> {
        Box::new(Steady {
            cubic: self.0.clone().build(now, current_mtu),
            is_dead: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn losses_do_not_slow_it_down_too_much_but_a_dead_line_does() {
        let now = Instant::now();
        let mut steady = Arc::new(SteadyConfig::default()).build(now, 1_200);
        for i in 1..100 {
            let then = now + std::time::Duration::from_millis(i * 100);
            steady.on_congestion_event(then, then, false, 1_200);
        }
        assert_eq!(steady.window(), FLOOR);
        let then = now + std::time::Duration::from_secs(20);
        steady.on_congestion_event(then, then, true, 1_200);
        assert!(steady.window() < 4_000);
        assert!(steady.clone_box().window() < 4_000);
    }
}
