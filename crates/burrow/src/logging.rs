//! Where the log goes: stderr, or a file for the processes nobody watches; and the panics too.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::Path;
use std::sync::Mutex;
use std::{env, panic, thread};

use tracing_subscriber::EnvFilter;

/// A log file past this size is kept as `<name>.old` when the process starts, and a new one begun.
const LONGEST_LOG: u64 = 4 * 1024 * 1024;

/// jeopseon's input module writes the inputs it drops, key codes among them, at `debug` and `warn`, where Burrow writes
/// them only at `trace` (`AGENTS.md`). So it says only its errors, unless `BURROW_LOG` names it. Its discovery module
/// is left as it is.
const INPUT_QUIET: &str = "jeopseon::input=error";

/// Starts the log. The level is `BURROW_LOG` (`debug`, `burrow_net=trace,info`, ...); `info` when it is not set or
/// not understood. `init` also takes the lines GPUI and mdns-sd (under jeopseon's discovery) write through `log`;
/// jeopseon itself writes through tracing.
pub(crate) fn start() {
    tracing_subscriber::fmt()
        .with_env_filter(filter(env::var("BURROW_LOG").ok().as_deref()))
        .with_writer(std::io::stderr)
        .init();
    log_panics();
}

/// Starts the log in `file`, for a process with nobody to read its stderr: on Windows the service and its core. The level
/// is `BURROW_LOG`, as for `start`.
#[cfg_attr(
    not(windows),
    expect(
        dead_code,
        reason = "only Windows has the service; built everywhere so every OS checks it"
    )
)]
pub(crate) fn start_in(file: &Path) -> io::Result<()> {
    if fs::metadata(file).is_ok_and(|kept| kept.len() > LONGEST_LOG) {
        let mut old = file.as_os_str().to_owned();
        old.push(".old");
        let _ = fs::rename(file, old);
    }
    let file = OpenOptions::new().create(true).append(true).open(file)?;
    tracing_subscriber::fmt()
        .with_env_filter(filter(env::var("BURROW_LOG").ok().as_deref()))
        .with_writer(Mutex::new(file))
        .with_ansi(false)
        .init();
    log_panics();
    Ok(())
}

/// `info` with the input module quiet, then what was `asked`: a directive for a target replaces the one before it for the
/// same target, so naming the input module opens it and a wider level does not.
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
    fn the_input_module_says_only_its_errors() {
        under(None, || {
            assert!(!tracing::enabled!(target: "jeopseon::input::emulator", Level::DEBUG));
            assert!(!tracing::enabled!(target: "jeopseon::input::macos::capture", Level::WARN));
            assert!(tracing::enabled!(target: "jeopseon::input::emulator", Level::ERROR));
            assert!(tracing::enabled!(target: "jeopseon::discovery", Level::INFO));
            assert!(tracing::enabled!(target: "burrow_net", Level::INFO));
            assert!(!tracing::enabled!(target: "burrow_net", Level::DEBUG));
        });
    }

    #[test]
    fn a_wider_level_leaves_the_input_module_quiet() {
        under(Some("debug"), || {
            assert!(!tracing::enabled!(target: "jeopseon::input::capture", Level::DEBUG));
            assert!(!tracing::enabled!(target: "jeopseon::input::emulator", Level::WARN));
            assert!(tracing::enabled!(target: "burrow_net", Level::DEBUG));
        });
    }

    #[test]
    fn naming_the_input_module_opens_it() {
        under(Some("jeopseon::input::emulator=trace"), || {
            assert!(tracing::enabled!(target: "jeopseon::input::emulator", Level::TRACE));
            assert!(!tracing::enabled!(target: "jeopseon::input::capture", Level::DEBUG));
        });
    }

    #[test]
    fn a_level_not_understood_is_info_with_the_input_module_quiet() {
        under(Some("burrow_net=loud"), || {
            assert!(tracing::enabled!(target: "burrow_net", Level::INFO));
            assert!(!tracing::enabled!(target: "burrow_net", Level::DEBUG));
            assert!(!tracing::enabled!(target: "jeopseon::input::capture", Level::WARN));
        });
    }
}
