//! Foundations of Astra Engine that every other crate may use.
//!
//! # Owns
//!
//! The fixed tick clock and logging. World coordinates, tasks and configuration join it in
//! the milestones that first need them.
//!
//! # Does not own
//!
//! Entities, schedules, files, windows, or anything that draws.

pub mod log;
pub mod time;
