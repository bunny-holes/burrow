//! Where the log goes: stderr, and the panics too.

use std::{panic, thread};

use tracing_subscriber::EnvFilter;

/// Starts the log. The level is `BURROW_LOG` (`debug`, `burrow_net=trace,info`, ...); `info` when it is not set or
/// not understood. `init` also takes the lines GPUI and mdns-sd write through `log`.
pub(crate) fn start() {
    let filter = EnvFilter::try_from_env("BURROW_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    log_panics();
}

/// A panic on any thread is logged before the hook that was there runs; release builds abort after it.
fn log_panics() {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let thread = thread::current();
        tracing::error!(thread = thread.name().unwrap_or("unnamed"), %info, "panic");
        previous(info);
    }));
}
