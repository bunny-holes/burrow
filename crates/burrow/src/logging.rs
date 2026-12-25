//! Where the log goes: stderr and, for the macOS app and on Windows, a file; for the processes nobody watches, a file
//! alone; the panics too.

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::{env, fs, io, panic, thread};

use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;
use tracing_subscriber::{EnvFilter, fmt};

use crate::app_bundle;

/// jeopseon's input module writes the inputs it drops, key codes among them, at `debug` and `warn`, where Burrow writes
/// them only at `trace` (`AGENTS.md`). So it says only its errors, unless `BURROW_LOG` names it. The one line that says
/// why a capture ended, under its own target, carries no key code and no position, and is kept at `info`. What the OS
/// refused to take is said by `burrow-input` instead, at `warn`, by kind only. Its discovery module is left as it is.
const INPUT_QUIET: &str = "jeopseon::input=error,jeopseon::input::capture=info";

/// Remote Desktop's engine writes at `debug` who signs in and what is sent and drawn. Burrow says itself what became of a
/// screen, so the engine says only what goes wrong, unless `BURROW_LOG` names it.
const SCREEN_QUIET: &str = "ironrdp=warn,sspi=error";

/// The log of this run, and of the run before it, in the log folder.
const LOG_FILE: &str = "burrow.log";
const PREVIOUS_LOG_FILE: &str = "burrow.previous.log";

/// A log file of `start_in` past this size is kept as `<name>.old` when the process starts, and a new one begun.
const LONGEST_LOG: u64 = 4 * 1024 * 1024;

/// Starts the log. The level is `BURROW_LOG` (`debug`, `burrow_net=trace,info`, ...); `info` when it is not set or
/// not understood. `init` also takes the lines GPUI and mdns-sd (under jeopseon's discovery) write through `log`;
/// jeopseon itself writes through tracing.
pub(crate) fn start() {
    let (file, no_file) = match log_folder().map(|folder| open_file(&folder)) {
        Some(Ok(file)) => (Some(file), None),
        Some(Err(error)) => (None, Some(error)),
        None => (None, None),
    };
    tracing_subscriber::registry()
        .with(filter(env::var("BURROW_LOG").ok().as_deref()))
        .with(fmt::layer().with_writer(io::stderr))
        .with(file.map(|file| fmt::layer().with_ansi(false).with_writer(file)))
        .init();
    if let Some(error) = no_file {
        tracing::warn!(%error, "no log file: the log goes to stderr only");
    }
    log_panics();
}

/// Starts the log on stderr alone, for a command in a terminal: it leaves the log of the Burrow that runs as it is.
#[cfg_attr(
    not(windows),
    expect(dead_code, reason = "only Windows has the service's commands")
)]
pub(crate) fn start_in_terminal() {
    tracing_subscriber::fmt()
        .with_env_filter(filter(env::var("BURROW_LOG").ok().as_deref()))
        .with_writer(io::stderr)
        .init();
}

/// Starts the log in `file` alone, for a process with nobody to read its stderr: on Windows the service and its core.
/// The level is `BURROW_LOG`, as for `start`.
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

/// `~/Library/Logs/Burrow` for the macOS app, where Console lists it: an app opened from Finder or the Dock has no
/// stderr to read. A bare `burrow`, run from a terminal, keeps to stderr and so never sets aside the app's log.
/// `%LOCALAPPDATA%\Burrow\logs` on Windows. Burrow is a GUI program there, so it opens no console: started from the
/// Start menu or Explorer it has no stderr anyone can read. Elsewhere the log keeps to stderr.
fn log_folder() -> Option<PathBuf> {
    if app_bundle::running_inside() {
        env::home_dir().map(|home| home.join("Library/Logs/Burrow"))
    } else if cfg!(windows) {
        env::var_os("LOCALAPPDATA")
            .filter(|local| !local.is_empty())
            .map(|local| PathBuf::from(local).join("Burrow").join("logs"))
    } else {
        None
    }
}

/// Starts a new log file in `folder` and keeps the one before it, so a run that ended badly can still be read after
/// the next start. The lines are written as they come, with no thread between, so a panic's line is not lost.
fn open_file(folder: &Path) -> io::Result<RollingFileAppender> {
    fs::create_dir_all(folder)?;
    match fs::rename(folder.join(LOG_FILE), folder.join(PREVIOUS_LOG_FILE)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    RollingFileAppender::builder()
        .rotation(Rotation::NEVER)
        .filename_prefix("burrow")
        .filename_suffix("log")
        .build(folder)
        .map_err(io::Error::other)
}

/// `info` with the input module and the screens' engine quiet, then what was `asked`: a directive for a target replaces the one before it for the
/// same target, so naming the input module opens it and a wider level does not.
fn filter(asked: Option<&str>) -> EnvFilter {
    let quiet = format!("info,{INPUT_QUIET},{SCREEN_QUIET}");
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
    use std::fs;
    use std::io::Write as _;

    use tracing::Level;

    use super::{LOG_FILE, PREVIOUS_LOG_FILE, filter, open_file};

    #[test]
    fn a_new_run_keeps_the_log_of_the_run_before() -> anyhow::Result<()> {
        let folder = tempfile::tempdir()?;
        fs::write(folder.path().join(LOG_FILE), "the run before\n")?;
        let mut file = open_file(folder.path())?;
        file.write_all(b"this run\n")?;
        assert_eq!(
            fs::read_to_string(folder.path().join(PREVIOUS_LOG_FILE))?,
            "the run before\n"
        );
        assert_eq!(
            fs::read_to_string(folder.path().join(LOG_FILE))?,
            "this run\n"
        );
        Ok(())
    }

    #[test]
    fn the_first_run_makes_the_log_folder() -> anyhow::Result<()> {
        let local = tempfile::tempdir()?;
        let folder = local.path().join("Burrow").join("logs");
        open_file(&folder)?.write_all(b"first\n")?;
        assert_eq!(fs::read_to_string(folder.join(LOG_FILE))?, "first\n");
        assert!(!folder.join(PREVIOUS_LOG_FILE).exists());
        Ok(())
    }

    /// Runs `check` under the log the app would start with `BURROW_LOG` set to `asked`.
    fn under(asked: Option<&str>, check: impl FnOnce()) {
        let log = tracing_subscriber::fmt()
            .with_env_filter(filter(asked))
            .with_writer(std::io::sink)
            .finish();
        tracing::subscriber::with_default(log, check);
    }

    #[test]
    fn why_a_capture_ended_is_said() {
        under(None, || {
            assert!(tracing::enabled!(target: "jeopseon::input::capture", Level::INFO));
            assert!(tracing::enabled!(target: "jeopseon::input::capture", Level::WARN));
            assert!(!tracing::enabled!(target: "jeopseon::input::capture", Level::DEBUG));
        });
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

    /// Who signs in to another computer, and what is typed there, is in no log.
    #[test]
    fn a_wider_level_leaves_the_screens_engine_quiet() {
        for asked in [None, Some("debug"), Some("trace")] {
            under(asked, || {
                assert!(!tracing::enabled!(target: "ironrdp_connector::connection", Level::INFO));
                assert!(tracing::enabled!(target: "ironrdp_session::fast_path", Level::WARN));
                assert!(!tracing::enabled!(target: "sspi::ntlm", Level::WARN));
                assert!(tracing::enabled!(target: "burrow_rdp", Level::INFO));
            });
        }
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
            assert!(!tracing::enabled!(target: "jeopseon::input::macos::capture", Level::WARN));
            assert!(tracing::enabled!(target: "jeopseon::input::capture", Level::INFO));
        });
    }
}
