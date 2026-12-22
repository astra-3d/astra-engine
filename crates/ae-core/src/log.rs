//! Structured logging. The macros are those of `tracing`.

use std::io::IsTerminal;

pub use tracing::{debug, error, info, trace, warn};

/// Writes log records to standard error, filtered by the `AE_LOG` environment variable.
///
/// `AE_LOG` takes a level or `target=level` pairs, such as `ae_app=debug,warn`. Without it,
/// `info` and above are shown. Returns whether this call installed the logger: a program
/// has one, and the first caller wins.
pub fn init() -> bool {
    use tracing_subscriber::{EnvFilter, filter::LevelFilter};

    let filter = EnvFilter::builder()
        .with_env_var("AE_LOG")
        .with_default_directive(LevelFilter::INFO.into())
        .from_env_lossy();
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        // Colours are for people; files and log collectors get plain text.
        .with_ansi(std::io::stderr().is_terminal())
        .with_writer(std::io::stderr)
        .try_init()
        .is_ok()
}
