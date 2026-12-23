//! Structured logging. The macros are those of `tracing`.

use std::io::IsTerminal;

use tracing::field::{Field, Visit};
pub use tracing::{Level, debug, error, info, trace, warn};
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};
use tracing_subscriber::util::SubscriberInitExt;

/// Writes log records to standard error, filtered by the `AE_LOG` environment variable.
///
/// `AE_LOG` takes a level or `target=level` pairs, such as `ae_app=debug,warn`. Without it,
/// `info` and above are shown. Returns whether this call installed the logger: a program
/// has one, and the first caller wins.
pub fn init() -> bool {
    init_with(|_, _, _| {})
}

/// Like [`init`], and hands every record that is shown to `tell` too: its level, the module it
/// is from, and its text. For tools that show records themselves. `tell` runs on the thread that
/// logs, so it has to be quick, and must not log.
pub fn init_with(tell: impl Fn(Level, &str, String) + Send + Sync + 'static) -> bool {
    use tracing_subscriber::{EnvFilter, filter::LevelFilter};

    let filter = EnvFilter::builder()
        .with_env_var("AE_LOG")
        .with_default_directive(LevelFilter::INFO.into())
        .from_env_lossy();
    let lines = tracing_subscriber::fmt::layer()
        // Colours are for people; files and log collectors get plain text.
        .with_ansi(std::io::stderr().is_terminal())
        .with_writer(std::io::stderr);
    tracing_subscriber::registry()
        .with(filter)
        .with(lines)
        .with(Tell(tell))
        .try_init()
        .is_ok()
}

struct Tell<F>(F);

impl<S: tracing::Subscriber, F: Fn(Level, &str, String) + 'static> Layer<S> for Tell<F> {
    fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
        let mut text = Text::default();
        event.record(&mut text);
        let about = event.metadata();
        (self.0)(*about.level(), about.target(), text.message + &text.fields);
    }
}

/// A record as one line: the message, then its fields.
#[derive(Default)]
struct Text {
    message: String,
    fields: String,
}

impl Visit for Text {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        use std::fmt::Write;
        // Writing to a string cannot fail.
        let _ = if field.name() == "message" {
            write!(self.message, "{value:?}")
        } else {
            write!(self.fields, "  {}={value:?}", field.name())
        };
    }
}
