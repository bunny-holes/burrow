//! Where the log goes: stderr, and the panics too.

use std::{env, panic, thread};

use tracing_subscriber::EnvFilter;

/// lan-mouse's two crates write key codes and pointer positions at `debug`, and some at `warn`, where Burrow writes them
/// only at `trace` (`AGENTS.md`). So they say only their errors, unless `BURROW_LOG` names them.
const LAN_MOUSE_QUIET: &str = "input_capture=error,input_emulation=error";

/// Starts the log. The level is `BURROW_LOG` (`debug`, `burrow_net=trace,info`, ...); `info` when it is not set or
/// not understood. `init` also takes the lines GPUI, lan-mouse and mdns-sd (under jeopseon's discovery) write through
/// `log`; jeopseon itself writes through tracing.
pub(crate) fn start() {
    tracing_subscriber::fmt()
        .with_env_filter(filter(env::var("BURROW_LOG").ok().as_deref()))
        .with_writer(std::io::stderr)
        .init();
    log_panics();
}

/// `info` with lan-mouse quiet, then what was `asked`: a directive for a target replaces the one before it for the same
/// target, so naming lan-mouse's crates opens them and a wider level does not.
fn filter(asked: Option<&str>) -> EnvFilter {
    let quiet = format!("info,{LAN_MOUSE_QUIET}");
    asked
        .and_then(|asked| EnvFilter::try_new(format!("{quiet},{asked}")).ok())
        .unwrap_or_else(|| EnvFilter::new(quiet))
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

#[cfg(test)]
mod tests {
    use tracing::Level;

    use super::filter;

    /// Runs `check` under the log the app would start with `BURROW_LOG` set to `asked`.
    fn under(asked: Option<&str>, check: impl FnOnce()) {
        let log = tracing_subscriber::fmt()
            .with_env_filter(filter(asked))
            .with_writer(std::io::sink)
            .finish();
        tracing::subscriber::with_default(log, check);
    }

    #[test]
    fn lan_mouse_says_only_its_errors() {
        under(None, || {
            assert!(!tracing::enabled!(target: "input_capture::macos", Level::DEBUG));
            assert!(!tracing::enabled!(target: "input_emulation::windows", Level::WARN));
            assert!(tracing::enabled!(target: "input_capture", Level::ERROR));
            assert!(tracing::enabled!(target: "burrow_net", Level::INFO));
            assert!(!tracing::enabled!(target: "burrow_net", Level::DEBUG));
        });
    }

    #[test]
    fn a_wider_level_leaves_lan_mouse_quiet() {
        under(Some("debug"), || {
            assert!(!tracing::enabled!(target: "input_capture", Level::DEBUG));
            assert!(!tracing::enabled!(target: "input_emulation", Level::WARN));
            assert!(tracing::enabled!(target: "burrow_net", Level::DEBUG));
        });
    }

    #[test]
    fn naming_a_lan_mouse_crate_opens_it() {
        under(Some("input_capture=trace"), || {
            assert!(tracing::enabled!(target: "input_capture::macos", Level::TRACE));
            assert!(!tracing::enabled!(target: "input_emulation", Level::DEBUG));
        });
    }

    #[test]
    fn a_level_not_understood_is_info_with_lan_mouse_quiet() {
        under(Some("burrow_net=loud"), || {
            assert!(tracing::enabled!(target: "burrow_net", Level::INFO));
            assert!(!tracing::enabled!(target: "burrow_net", Level::DEBUG));
            assert!(!tracing::enabled!(target: "input_capture", Level::WARN));
        });
    }
}
