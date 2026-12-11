//! Where the log goes: stderr, and the panics too.

use std::{env, panic, thread};

use tracing_subscriber::EnvFilter;

/// mousehop's two input crates write key codes and pointer positions at `debug`, and some at `info` and `warn`, where
/// Burrow writes them only at `trace` (`AGENTS.md`). So they say only their errors, unless `BURROW_LOG` names them. Their
/// lines go by the crates' own names, not the lan-mouse names `burrow-input` gives them.
const INPUT_QUIET: &str = "mousehop_input_capture=error,mousehop_input_emulation=error";

/// Starts the log. The level is `BURROW_LOG` (`debug`, `burrow_net=trace,info`, ...); `info` when it is not set or
/// not understood. `init` also takes the lines GPUI, mousehop and mdns-sd (under jeopseon's discovery) write through
/// `log`; jeopseon itself writes through tracing.
pub(crate) fn start() {
    tracing_subscriber::fmt()
        .with_env_filter(filter(env::var("BURROW_LOG").ok().as_deref()))
        .with_writer(std::io::stderr)
        .init();
    log_panics();
}

/// `info` with the input crates quiet, then what was `asked`: a directive for a target replaces the one before it for the
/// same target, so naming the input crates opens them and a wider level does not.
fn filter(asked: Option<&str>) -> EnvFilter {
    let quiet = format!("info,{INPUT_QUIET}");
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
    fn the_input_crates_say_only_their_errors() {
        under(None, || {
            assert!(!tracing::enabled!(target: "mousehop_input_capture::macos", Level::DEBUG));
            assert!(!tracing::enabled!(target: "mousehop_input_emulation::windows", Level::WARN));
            assert!(tracing::enabled!(target: "mousehop_input_capture", Level::ERROR));
            assert!(tracing::enabled!(target: "burrow_net", Level::INFO));
            assert!(!tracing::enabled!(target: "burrow_net", Level::DEBUG));
        });
    }

    #[test]
    fn a_wider_level_leaves_the_input_crates_quiet() {
        under(Some("debug"), || {
            assert!(!tracing::enabled!(target: "mousehop_input_capture", Level::DEBUG));
            assert!(!tracing::enabled!(target: "mousehop_input_emulation", Level::WARN));
            assert!(tracing::enabled!(target: "burrow_net", Level::DEBUG));
        });
    }

    #[test]
    fn naming_an_input_crate_opens_it() {
        under(Some("mousehop_input_capture=trace"), || {
            assert!(tracing::enabled!(target: "mousehop_input_capture::macos", Level::TRACE));
            assert!(!tracing::enabled!(target: "mousehop_input_emulation", Level::DEBUG));
        });
    }

    #[test]
    fn a_level_not_understood_is_info_with_the_input_crates_quiet() {
        under(Some("burrow_net=loud"), || {
            assert!(tracing::enabled!(target: "burrow_net", Level::INFO));
            assert!(!tracing::enabled!(target: "burrow_net", Level::DEBUG));
            assert!(!tracing::enabled!(target: "mousehop_input_capture", Level::WARN));
        });
    }
}
