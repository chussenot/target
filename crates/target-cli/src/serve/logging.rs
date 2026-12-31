//! The log of the service: one JSON object per record, on standard error (spec `http-api`,
//! "Structured logs without secrets").
//!
//! Only the records of this crate are written. The libraries under it (the HTTP stack, the
//! catalog client's transport) are not given a voice at any level, so that no header and no
//! body they handle can reach the log. The records of this crate hold names, counts, ids,
//! statuses and durations: never a token, an `Authorization` value, a catalog response body
//! or an entity.
//!
//! A record is flat: `timestamp`, `level`, `target`, `message`, then the fields of the event.

use std::io;

use tracing::{Level, Subscriber};
use tracing_subscriber::filter::Targets;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;

/// The only target whose records are written: this crate.
const OWN_TARGET: &str = "target_cli";

/// How much the service logs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum LogLevel {
    /// Failures only.
    Error,
    /// Failures and what the service refused or kept from.
    Warn,
    /// Every request but the probes, every refresh, start and stop.
    #[default]
    Info,
    /// The probes too.
    Debug,
    /// Everything this crate can say.
    Trace,
}

impl LogLevel {
    const fn level(self) -> Level {
        match self {
            Self::Error => Level::ERROR,
            Self::Warn => Level::WARN,
            Self::Info => Level::INFO,
            Self::Debug => Level::DEBUG,
            Self::Trace => Level::TRACE,
        }
    }
}

/// A subscriber that writes the records of this crate at `level` and above to `writer`, one
/// JSON object per line.
pub fn subscriber<W>(level: LogLevel, writer: W) -> impl Subscriber + Send + Sync
where
    W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
{
    let records = tracing_subscriber::fmt::layer()
        .json()
        .flatten_event(true)
        .with_current_span(false)
        .with_span_list(false)
        .with_writer(writer);
    // The filter is a layer of its own, over the whole subscriber: nothing else is in it.
    tracing_subscriber::registry()
        .with(Targets::new().with_target(OWN_TARGET, level.level()))
        .with(records)
}

/// A subscriber for a command that is watched by somebody: the records of this crate, debug
/// ones included, as one line of text each on standard error, as they happen.
pub fn debug_subscriber() -> impl Subscriber + Send + Sync {
    let records = tracing_subscriber::fmt::layer()
        .with_target(false)
        .with_writer(io::stderr);
    tracing_subscriber::registry()
        .with(Targets::new().with_target(OWN_TARGET, Level::DEBUG))
        .with(records)
}

/// Makes the log of the process: standard error, at `level`. A panic becomes a record too,
/// with the place it happened at and not its message, which could quote data. Does nothing
/// when the process already has a log.
pub fn install(level: LogLevel) {
    if tracing::subscriber::set_global_default(subscriber(level, io::stderr)).is_ok() {
        std::panic::set_hook(Box::new(|panic| {
            let location = panic.location().map(ToString::to_string);
            tracing::error!(location, "panic");
        }));
    }
}
