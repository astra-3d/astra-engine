//! What the engine and the game say, for the console.

use astra_engine_client::core::log;
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

pub use log::Level;

/// Lines that are kept.
const MOST: usize = 5000;

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub level: Level,
    /// The module that said it.
    pub from: String,
    pub text: String,
    /// How many times in a row.
    pub times: u32,
}
struct Log {
    lines: VecDeque<Line>,
    /// Goes up with every change.
    round: u64,
}
static LOG: Mutex<Log> = Mutex::new(Log {
    lines: VecDeque::new(),
    round: 0,
});
fn log() -> MutexGuard<'static, Log> {
    LOG.lock().unwrap_or_else(PoisonError::into_inner)
}

/// From now on, hears everything that is logged in the program.
pub fn listen() {
    log::init_with(say);
}
pub fn say(level: Level, from: &str, text: String) {
    let mut log = log();
    log.round += 1;
    if let Some(last) = log.lines.back_mut()
        && last.level == level
        && last.from == from
        && last.text == text
    {
        last.times = last.times.saturating_add(1);
        return;
    }
    if log.lines.len() == MOST {
        log.lines.pop_front();
    }
    log.lines.push_back(Line {
        level,
        from: from.into(),
        text,
        times: 1,
    });
}
pub fn round() -> u64 {
    log().round
}
pub fn clear() {
    let mut log = log();
    log.lines.clear();
    log.round += 1;
}
/// The lines for which `is_wanted` says so.
pub fn lines(is_wanted: impl Fn(&Line) -> bool) -> Vec<Line> {
    log()
        .lines
        .iter()
        .filter(|l| is_wanted(l))
        .cloned()
        .collect()
}
/// How many lines there are: errors, warnings, and everything else.
pub fn counts() -> [usize; 3] {
    let mut counts = [0; 3];
    for line in &log().lines {
        counts[kind(line.level)] += 1;
    }
    counts
}
pub fn kind(level: Level) -> usize {
    match level {
        Level::ERROR => 0,
        Level::WARN => 1,
        _ => 2,
    }
}
