//! Where the log goes: stderr and, for the macOS app and on Windows, a file; for the processes nobody watches, a file
//! alone; the panics too.

use std::collections::HashMap;
use std::fmt::{self as std_fmt, Write as _};
use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use std::{env, fs, panic, thread};

use tracing::callsite::{Callsite as _, DefaultCallsite, Identifier};
use tracing::field::{Field, FieldSet, Visit};
use tracing::metadata::Kind;
use tracing::{Event, Id, Level, Metadata, Subscriber, Value, span};
use tracing_subscriber::layer::{Context, SubscriberExt as _};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt as _;
use tracing_subscriber::{EnvFilter, Layer, fmt};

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

/// A log file is rotated once it reaches this size, keeping only the previous file (#188).
const LONGEST_LOG: u64 = 4 * 1024 * 1024;

/// How long one repeat-limit window lasts for a log line (#188).
const REPEAT_WINDOW: Duration = Duration::from_secs(10);

/// How many times the same log line is written within `REPEAT_WINDOW` before the rest are counted and summarized.
const REPEAT_LIMIT: u32 = 100;

/// How many distinct recent log lines are tracked at once, so unique lines cannot grow memory without bound.
const TRACKED_LINES: usize = 256;

/// Longest key kept per tracked line, so a huge message cannot grow memory either.
const MAX_KEY_BYTES: usize = 512;

/// How often the repeat tracker sweeps expired entries while handling repeated lines.
const SWEEP_EVERY: Duration = Duration::from_secs(1);

/// Starts the log. The level is `BURROW_LOG` (`debug`, `burrow_net=trace,info`, ...); `info` when it is not set or
/// not understood. `init` also takes the lines GPUI and mdns-sd (under jeopseon's discovery) write through `log`;
/// jeopseon itself writes through tracing.
pub(crate) fn start() {
    let (file, no_file) = match log_folder().map(|folder| open_file(&folder)) {
        Some(Ok(file)) => (Some(file), None),
        Some(Err(error)) => (None, Some(error)),
        None => (None, None),
    };
    let output = fmt::layer()
        .with_writer(io::stderr)
        .and_then(file.map(|file| fmt::layer().with_ansi(false).with_writer(Mutex::new(file))));
    tracing_subscriber::registry()
        .with(filter(env::var("BURROW_LOG").ok().as_deref()))
        .with(RepeatLimit::new(output))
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
    tracing_subscriber::registry()
        .with(filter(env::var("BURROW_LOG").ok().as_deref()))
        .with(RepeatLimit::new(fmt::layer().with_writer(io::stderr)))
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
    let mut old = file.as_os_str().to_owned();
    old.push(".old");
    let capped = CappedFile::append(file.to_path_buf(), PathBuf::from(old), LONGEST_LOG)?;
    tracing_subscriber::registry()
        .with(filter(env::var("BURROW_LOG").ok().as_deref()))
        .with(RepeatLimit::new(
            fmt::layer()
                .with_ansi(false)
                .with_writer(Mutex::new(capped)),
        ))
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
/// the next start. While running, it rotates at `LONGEST_LOG`, keeping only the previous file (#188). The lines are
/// written as they come, with no thread between, so a panic's line is not lost.
fn open_file(folder: &Path) -> io::Result<CappedFile> {
    CappedFile::fresh(
        folder.join(LOG_FILE),
        folder.join(PREVIOUS_LOG_FILE),
        LONGEST_LOG,
    )
}

/// A log file that rotates to `previous` once writing more would cross `limit`, keeping at most two files on disk.
struct CappedFile {
    current: PathBuf,
    previous: PathBuf,
    limit: u64,
    written: u64,
    file: Option<File>,
}

impl CappedFile {
    /// Moves any existing log at `current` to `previous` and begins a fresh file.
    fn fresh(current: PathBuf, previous: PathBuf, limit: u64) -> io::Result<Self> {
        if let Some(folder) = current.parent() {
            fs::create_dir_all(folder)?;
        }
        match fs::rename(&current, &previous) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&current)?;
        Ok(Self {
            current,
            previous,
            limit,
            written: 0,
            file: Some(file),
        })
    }

    /// Appends to `current`, rotating to `previous` first when it is already past `limit`.
    #[cfg_attr(
        all(not(windows), not(test)),
        expect(
            dead_code,
            reason = "called by `start_in` on Windows and by tests on every OS"
        )
    )]
    fn append(current: PathBuf, previous: PathBuf, limit: u64) -> io::Result<Self> {
        let existing = fs::metadata(&current).ok().map_or(0, |kept| kept.len());
        if existing >= limit {
            let _ = fs::rename(&current, &previous);
            let file = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&current)?;
            return Ok(Self {
                current,
                previous,
                limit,
                written: 0,
                file: Some(file),
            });
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&current)?;
        Ok(Self {
            current,
            previous,
            limit,
            written: existing,
            file: Some(file),
        })
    }

    fn rotate(&mut self) -> io::Result<()> {
        // Close the handle before renaming so Windows lets the current file move.
        self.file = None;
        let _ = fs::rename(&self.current, &self.previous);
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&self.current)?;
        self.written = 0;
        self.file = Some(file);
        Ok(())
    }
}

impl io::Write for CappedFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.written > 0 && self.written.saturating_add(buf.len() as u64) > self.limit {
            self.rotate()?;
        }
        let file = if let Some(file) = &mut self.file {
            file
        } else {
            let opened = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.current)?;
            self.file.insert(opened)
        };
        let count = file.write(buf)?;
        self.written = self.written.saturating_add(count as u64);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        match &mut self.file {
            Some(file) => file.flush(),
            None => Ok(()),
        }
    }
}

/// Limits identical log lines to `REPEAT_LIMIT` per `REPEAT_WINDOW`, emitting a summary of how many more were
/// suppressed (#188).
struct RepeatLimit<L, C = fn() -> Instant> {
    inner: L,
    tracker: Mutex<RepeatTracker>,
    clock: C,
}

impl<L> RepeatLimit<L> {
    fn new(inner: L) -> Self {
        Self::with_clock(inner, Instant::now)
    }
}

impl<L, C> RepeatLimit<L, C> {
    fn with_clock(inner: L, clock: C) -> Self {
        Self {
            inner,
            tracker: Mutex::new(RepeatTracker::new()),
            clock,
        }
    }
}

impl<S, L, C> Layer<S> for RepeatLimit<L, C>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    L: Layer<S>,
    C: Fn() -> Instant + Send + Sync + 'static,
{
    fn on_new_span(&self, attrs: &span::Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        self.inner.on_new_span(attrs, id, ctx);
    }

    fn on_record(&self, span: &Id, values: &span::Record<'_>, ctx: Context<'_, S>) {
        self.inner.on_record(span, values, ctx);
    }

    fn on_follows_from(&self, span: &Id, follows: &Id, ctx: Context<'_, S>) {
        self.inner.on_follows_from(span, follows, ctx);
    }

    fn on_enter(&self, id: &Id, ctx: Context<'_, S>) {
        self.inner.on_enter(id, ctx);
    }

    fn on_exit(&self, id: &Id, ctx: Context<'_, S>) {
        self.inner.on_exit(id, ctx);
    }

    fn on_close(&self, id: Id, ctx: Context<'_, S>) {
        self.inner.on_close(id, ctx);
    }

    fn on_id_change(&self, old: &Id, new: &Id, ctx: Context<'_, S>) {
        self.inner.on_id_change(old, new, ctx);
    }

    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        let key = line_key(event);
        let now = (self.clock)();
        let (allow, summaries) = self
            .tracker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .check(key, now);
        for summary in &summaries {
            emit_summary(&self.inner, &ctx, summary);
        }
        if allow {
            self.inner.on_event(event, ctx);
        }
    }
}

fn emit_summary<S, L>(inner: &L, ctx: &Context<'_, S>, summary: &Suppressed)
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    L: Layer<S>,
{
    static FIELDS: &[&str] = &["message"];
    macro_rules! site {
        ($name:ident, $meta:ident, $level:expr) => {
            static $meta: Metadata<'static> = Metadata::new(
                "repeated",
                "burrow::logging",
                $level,
                Some(file!()),
                Some(line!()),
                Some(module_path!()),
                FieldSet::new(FIELDS, Identifier(&$name)),
                Kind::EVENT,
            );
            static $name: DefaultCallsite = DefaultCallsite::new(&$meta);
        };
    }
    site!(ERROR_SITE, ERROR_META, Level::ERROR);
    site!(WARN_SITE, WARN_META, Level::WARN);
    site!(INFO_SITE, INFO_META, Level::INFO);

    let site = match summary.level {
        Level::ERROR => &ERROR_SITE,
        Level::WARN => &WARN_SITE,
        Level::INFO | Level::DEBUG | Level::TRACE => &INFO_SITE,
    };
    let meta = site.metadata();
    let message = format_args!(
        "repeated {} more times ({}): {}",
        summary.count, summary.target, summary.fields
    );
    let field = meta
        .fields()
        .field("message")
        .expect("summary metadata defines message");
    let values: [(&Field, Option<&dyn Value>); 1] = [(&field, Some(&message))];
    let value_set = meta.fields().value_set(&values);
    let event = Event::new(meta, &value_set);
    inner.on_event(&event, ctx.clone());
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct LineKey {
    level: Level,
    target: &'static str,
    fields: String,
}

struct Entry {
    window_start: Instant,
    shown: u32,
    suppressed: u64,
    last_seen: Instant,
}

#[derive(PartialEq, Eq, Debug)]
struct Suppressed {
    level: Level,
    target: &'static str,
    fields: String,
    count: u64,
}

struct RepeatTracker {
    entries: HashMap<LineKey, Entry>,
    last_sweep: Option<Instant>,
}

impl RepeatTracker {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            last_sweep: None,
        }
    }

    fn check(&mut self, key: LineKey, now: Instant) -> (bool, Vec<Suppressed>) {
        let mut flushed = Vec::new();
        if self.entries.len() > 1
            && self
                .last_sweep
                .is_none_or(|last| now.saturating_duration_since(last) >= SWEEP_EVERY)
        {
            self.sweep_expired(now, &mut flushed);
        }

        if let Some(entry) = self.entries.get_mut(&key) {
            if now.saturating_duration_since(entry.window_start) < REPEAT_WINDOW {
                entry.last_seen = now;
                if entry.shown < REPEAT_LIMIT {
                    entry.shown += 1;
                    return (true, flushed);
                }
                entry.suppressed += 1;
                return (false, flushed);
            }
            if entry.suppressed > 0 {
                flushed.push(Suppressed {
                    level: key.level,
                    target: key.target,
                    fields: key.fields,
                    count: entry.suppressed,
                });
            }
            entry.window_start = now;
            entry.shown = 1;
            entry.suppressed = 0;
            entry.last_seen = now;
            return (true, flushed);
        }

        self.sweep_expired(now, &mut flushed);
        if self.entries.len() >= TRACKED_LINES
            && let Some(oldest_key) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_seen)
                .map(|(oldest, _)| oldest.clone())
            && let Some(oldest) = self.entries.remove(&oldest_key)
            && oldest.suppressed > 0
        {
            flushed.push(Suppressed {
                level: oldest_key.level,
                target: oldest_key.target,
                fields: oldest_key.fields,
                count: oldest.suppressed,
            });
        }
        self.entries.insert(
            key,
            Entry {
                window_start: now,
                shown: 1,
                suppressed: 0,
                last_seen: now,
            },
        );
        (true, flushed)
    }

    fn sweep_expired(&mut self, now: Instant, flushed: &mut Vec<Suppressed>) {
        self.last_sweep = Some(now);
        self.entries.retain(|key, entry| {
            if now.saturating_duration_since(entry.window_start) < REPEAT_WINDOW {
                return true;
            }
            if entry.suppressed > 0 {
                flushed.push(Suppressed {
                    level: key.level,
                    target: key.target,
                    fields: key.fields.clone(),
                    count: entry.suppressed,
                });
            }
            false
        });
    }
}

fn line_key(event: &Event<'_>) -> LineKey {
    let mut collector = FieldCollector {
        out: String::new(),
        max_bytes: MAX_KEY_BYTES,
    };
    event.record(&mut collector);
    LineKey {
        level: *event.metadata().level(),
        target: event.metadata().target(),
        fields: collector.out,
    }
}

struct FieldCollector {
    out: String,
    max_bytes: usize,
}

impl FieldCollector {
    fn write_field(&mut self, field: &Field, value: impl std_fmt::Display) {
        if self.out.len() >= self.max_bytes {
            return;
        }
        let mut writer = BoundedWrite {
            out: &mut self.out,
            max_bytes: self.max_bytes,
        };
        if !writer.out.is_empty() {
            let _ = writer.write_str(" ");
        }
        let _ = write!(writer, "{}={value}", field.name());
    }
}

impl Visit for FieldCollector {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.write_field(field, value);
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std_fmt::Debug) {
        self.write_field(field, format_args!("{value:?}"));
    }
}

struct BoundedWrite<'a> {
    out: &'a mut String,
    max_bytes: usize,
}

impl std_fmt::Write for BoundedWrite<'_> {
    fn write_str(&mut self, s: &str) -> std_fmt::Result {
        let remaining = self.max_bytes.saturating_sub(self.out.len());
        if remaining == 0 {
            return Ok(());
        }
        if s.len() <= remaining {
            self.out.push_str(s);
        } else {
            let end = s.floor_char_boundary(remaining);
            self.out.push_str(&s[..end]);
        }
        Ok(())
    }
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
    use std::io::{self, Write as _};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use tracing::Level;
    use tracing_subscriber::layer::SubscriberExt as _;

    use super::{
        CappedFile, LOG_FILE, PREVIOUS_LOG_FILE, REPEAT_LIMIT, REPEAT_WINDOW, RepeatLimit,
        TRACKED_LINES, filter, open_file,
    };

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

    #[test]
    fn a_log_file_rotates_at_its_limit_and_keeps_only_the_previous_one() -> anyhow::Result<()> {
        let folder = tempfile::tempdir()?;
        let current = folder.path().join(LOG_FILE);
        let previous = folder.path().join(PREVIOUS_LOG_FILE);
        let mut file = CappedFile::fresh(current.clone(), previous.clone(), 20)?;

        file.write_all(b"first-012345\n")?;
        file.write_all(b"second-01234\n")?;
        assert_eq!(fs::read_to_string(&previous)?, "first-012345\n");
        assert_eq!(fs::read_to_string(&current)?, "second-01234\n");

        file.write_all(b"third-012345\n")?;
        assert_eq!(fs::read_to_string(&previous)?, "second-01234\n");
        assert_eq!(fs::read_to_string(&current)?, "third-012345\n");

        let kept: Vec<_> = fs::read_dir(folder.path())?
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        assert_eq!(kept.len(), 2, "only the current and previous files remain");
        Ok(())
    }

    #[test]
    fn appending_to_a_log_file_counts_what_was_already_there() -> anyhow::Result<()> {
        let folder = tempfile::tempdir()?;
        let current = folder.path().join("core.log");
        let previous = folder.path().join("core.log.old");
        fs::write(&current, "already-1234\n")?;

        let mut file = CappedFile::append(current.clone(), previous.clone(), 20)?;
        file.write_all(b"more-1234567\n")?;

        assert_eq!(fs::read_to_string(&previous)?, "already-1234\n");
        assert_eq!(fs::read_to_string(&current)?, "more-1234567\n");
        Ok(())
    }

    #[derive(Clone, Default)]
    struct Buffer(Arc<Mutex<Vec<u8>>>);

    impl Buffer {
        fn text(&self) -> String {
            String::from_utf8(self.0.lock().expect("buffer").clone()).expect("utf8")
        }
    }

    impl io::Write for Buffer {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().expect("buffer").extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn repeated_lines_stop_at_the_limit_and_summarize_after_the_window() {
        let now = Arc::new(Mutex::new(Instant::now()));
        let clock = {
            let now = Arc::clone(&now);
            move || *now.lock().expect("clock")
        };
        let output = Buffer::default();
        let make = {
            let output = output.clone();
            move || output.clone()
        };
        let subscriber =
            tracing_subscriber::registry()
                .with(filter(None))
                .with(RepeatLimit::with_clock(
                    tracing_subscriber::fmt::layer()
                        .with_ansi(false)
                        .without_time()
                        .with_writer(make),
                    clock,
                ));

        tracing::subscriber::with_default(subscriber, || {
            for _ in 0..(REPEAT_LIMIT + 45) {
                tracing::warn!(peer = "stranger", "control from an unpaired computer");
            }
            assert_eq!(output.text().lines().count(), REPEAT_LIMIT as usize);

            *now.lock().expect("clock") += REPEAT_WINDOW;
            tracing::warn!(peer = "stranger", "control from an unpaired computer");
        });

        let text = output.text();
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), REPEAT_LIMIT as usize + 2);
        assert!(
            lines[REPEAT_LIMIT as usize].contains("repeated 45 more times"),
            "{}",
            lines[REPEAT_LIMIT as usize]
        );
        assert!(
            lines[REPEAT_LIMIT as usize + 1].contains("control from an unpaired computer"),
            "{}",
            lines[REPEAT_LIMIT as usize + 1]
        );
    }

    #[test]
    fn a_different_line_after_the_window_flushes_what_was_suppressed() {
        let now = Arc::new(Mutex::new(Instant::now()));
        let clock = {
            let now = Arc::clone(&now);
            move || *now.lock().expect("clock")
        };
        let output = Buffer::default();
        let make = {
            let output = output.clone();
            move || output.clone()
        };
        let subscriber =
            tracing_subscriber::registry()
                .with(filter(None))
                .with(RepeatLimit::with_clock(
                    tracing_subscriber::fmt::layer()
                        .with_ansi(false)
                        .without_time()
                        .with_writer(make),
                    clock,
                ));

        tracing::subscriber::with_default(subscriber, || {
            for _ in 0..(REPEAT_LIMIT + 12) {
                tracing::warn!("repeated flood");
            }
            *now.lock().expect("clock") += REPEAT_WINDOW + Duration::from_secs(1);
            tracing::info!("unrelated event");
        });

        let text = output.text();
        assert!(text.contains("repeated 12 more times"), "{text}");
        assert!(text.contains("unrelated event"), "{text}");
    }

    #[test]
    fn unique_lines_never_grow_the_tracker_past_its_cap() {
        let mut tracker = super::RepeatTracker::new();
        let start = Instant::now();
        for index in 0..(TRACKED_LINES * 2) {
            let key = super::LineKey {
                level: Level::INFO,
                target: "test",
                fields: format!("message=unique-{index}"),
            };
            let (allow, _) = tracker.check(key, start + Duration::from_millis(index as u64));
            assert!(allow);
        }
        assert_eq!(tracker.entries.len(), TRACKED_LINES);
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
