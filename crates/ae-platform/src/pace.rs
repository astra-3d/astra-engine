//! Even time steps for frames.

use std::time::Duration;

/// How many frames the usual length of a frame is taken from.
const KNOWN: usize = 15;
/// A gap this long is not made up for by the frames after it.
const GAP: f64 = 0.1;

/// Turns the times between the starts of frames into the times between their pictures.
///
/// A screen shows its pictures at even distances, but the program starts them unevenly: it
/// waits for the screen in one frame and not in the next. If things moved by the measured
/// times, they would tremble. So each frame gets the usual length, which is the median of the
/// last ones, and a small part of what is missing from the real time. Over many frames both
/// clocks stay together.
///
/// The window of a game has one. It is public for other programs that show a running game.
#[derive(Debug, Default)]
pub struct Pace {
    last: [f64; KNOWN],
    count: usize,
    /// Real time that has not been given to a frame yet. Less than 0 if too much was given.
    left: f64,
}

impl Pace {
    /// The time step for a frame that starts this long after the one before it.
    pub fn step(&mut self, elapsed: Duration) -> Duration {
        let elapsed = elapsed.as_secs_f64();
        if elapsed > GAP {
            // The window was hidden or something was loaded.
            *self = Self::default();
            return Duration::from_secs_f64(elapsed);
        }
        self.last[self.count % KNOWN] = elapsed;
        self.count += 1;
        self.left += elapsed;
        let step = if self.count < KNOWN {
            self.left
        } else {
            let mut sorted = self.last;
            sorted.sort_by(f64::total_cmp);
            let usual = sorted[KNOWN / 2];
            let more = (self.left - usual) * 0.05;
            usual + more.clamp(-0.2 * usual, 0.2 * usual)
        };
        let step = step.max(0.0);
        self.left -= step;
        Duration::from_secs_f64(step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(times: impl IntoIterator<Item = f64>) -> Vec<f64> {
        let mut pace = Pace::default();
        let step = |ms: f64| pace.step(Duration::from_secs_f64(ms / 1000.0));
        times
            .into_iter()
            .map(step)
            .map(|step| step.as_secs_f64() * 1000.0)
            .collect()
    }

    #[test]
    fn uneven_starts_give_even_steps() {
        // Measured in a window at 165 Hz.
        let measured = [
            6.1, 6.1, 6.2, 7.4, 4.5, 7.7, 23.0, 1.0, 9.1, 17.0, 0.8, 0.7, 7.6, 5.7, 6.0, 5.9,
        ];
        let times: Vec<f64> = measured.into_iter().cycle().take(1_600).collect();
        let all = steps(times.iter().copied());
        for pair in all[KNOWN..].windows(2) {
            assert!((pair[0] - pair[1]).abs() < 2.0, "{pair:?}");
        }
        // No time is lost.
        let (real, given) = (times.iter().sum::<f64>(), all.iter().sum::<f64>());
        assert!((real - given).abs() < 60.0, "{real} {given}");
    }

    #[test]
    fn a_new_rate_and_a_gap_are_followed() {
        let times = [6.0; 100].into_iter().chain([16.0; 100]);
        let all = steps(times.chain([500.0]).chain([16.0; 20]));
        assert!((all[90] - 6.0).abs() < 0.1);
        assert!((all[199] - 16.0).abs() < 1.0, "{}", all[199]);
        assert!((all[200] - 500.0).abs() < 0.1);
        assert!((all[219] - 16.0).abs() < 0.1);
    }
}
