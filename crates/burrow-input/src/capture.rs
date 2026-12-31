//! The `InputCapture` port over jeopseon's `Capture`, which runs on a thread of its own. A thread here hears what it
//! tells, hands it to the core, and lets the capture go when the release keys are down or the core stops keeping it.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use burrow_app::port::Sink;
use burrow_app::port::input_capture::{self as port, KEEP_FOR};
use burrow_domain::{Along, Edge, InputPermission, InputStatus};
use jeopseon::input::{self, Capture, Permission};

use crate::convert;
use crate::lease::Lease;
use crate::release_keys::ReleaseKeys;

/// Where the thread sends what it hears. Emptied on stop, so nothing is sent after it.
type SharedSink = Arc<Mutex<Option<Sink<port::Event>>>>;

/// The `InputCapture` port over jeopseon. Each start makes a capture and stop ends it.
pub struct SystemInputCapture {
    running: Option<Running>,
    /// Whether the OS was asked for its permissions in this run: its windows are opened once, and later starts check
    /// quietly.
    asked: bool,
}

struct Running {
    /// Held only here: dropping it stops the capture, which ends the thread that hears it. That thread reaches it to
    /// release it, through a weak reference.
    capture: Arc<Mutex<Capture>>,
    sink: SharedSink,
    /// How long the capture lasts without the core. The core keeps it through the port, the thread reads it.
    lease: Arc<Mutex<Lease>>,
    hearing: JoinHandle<()>,
}

impl SystemInputCapture {
    pub fn new() -> Self {
        Self {
            running: None,
            asked: false,
        }
    }

    fn capture(&self) -> Option<MutexGuard<'_, Capture>> {
        self.running.as_ref().map(|running| lock(&running.capture))
    }
}

impl Default for SystemInputCapture {
    fn default() -> Self {
        Self::new()
    }
}

impl port::InputCapture for SystemInputCapture {
    fn permissions(&self) -> InputStatus {
        permissions()
    }

    fn open_settings(&self, permission: InputPermission) {
        #[cfg(target_os = "macos")]
        thread::spawn(move || {
            let result = std::process::Command::new("/usr/bin/open")
                .arg(settings_url(permission))
                .status();
            if !matches!(result, Ok(status) if status.success()) {
                tracing::warn!(?permission, ?result, "could not open System Settings");
            }
        });
        #[cfg(not(target_os = "macos"))]
        let _ = permission;
    }

    fn start(&mut self, sink: Sink<port::Event>) -> Result<port::Screen, port::Error> {
        self.stop();
        if !std::mem::replace(&mut self.asked, true) {
            ask_for_permissions();
        }
        let (capture, events) =
            Capture::start(&[]).map_err(|error| convert::capture_error(&error))?;
        // Burrow is seldom in front when the pointer crosses, and a cursor left in sight where it crossed looks like a
        // pointer on two computers. The private property this takes may go in a later macOS: then the cursor shows
        // again, and nothing else changes. Elsewhere it does nothing.
        capture.allow_private_cursor_hiding(true);
        let capture = Arc::new(Mutex::new(capture));
        let sink: SharedSink = Arc::new(Mutex::new(Some(sink)));
        let lease = Arc::new(Mutex::new(Lease::default()));
        #[cfg(target_os = "macos")]
        let screen = crate::screen::current();
        #[cfg(not(target_os = "macos"))]
        let screen = port::Screen::Ready;
        let hearing = thread::Builder::new()
            .name("burrow-input-capture".to_owned())
            .spawn({
                let capture = Arc::downgrade(&capture);
                let sink = Arc::clone(&sink);
                let lease = Arc::clone(&lease);
                move || hear(&events, &capture, &sink, &lease, screen)
            })
            .map_err(|error| {
                port::Error::Failed(format!("no thread to hear the capture: {error}"))
            })?;
        tracing::info!("capturing the mouse and keyboard is ready");
        self.running = Some(Running {
            capture,
            sink,
            lease,
            hearing,
        });
        Ok(screen)
    }

    fn watch(&mut self, edges: &[Edge]) {
        if let Some(capture) = self.capture() {
            capture.watch(&convert::edges_to_watch(edges));
        }
    }

    fn release(&mut self) {
        if let Some(capture) = self.capture() {
            capture.release();
        }
    }

    fn release_to(&mut self, edge: Edge, along: Along) {
        if let Some(capture) = self.capture() {
            capture.release_to(convert::edge_to(edge), along.fraction());
        }
    }

    fn watch_own_input(&mut self, watch: bool) {
        if let Some(capture) = self.capture() {
            capture.watch_own_input(watch);
        }
    }

    fn keep(&mut self) {
        if let Some(running) = &self.running {
            lock(&running.lease).kept(Instant::now());
        }
    }

    fn stop(&mut self) {
        let Some(running) = self.running.take() else {
            return;
        };
        *lock(&running.sink) = None;
        drop(running.capture);
        if running.hearing.join().is_err() {
            tracing::error!("the thread that heard the capture panicked");
        }
    }
}

impl Drop for SystemInputCapture {
    fn drop(&mut self) {
        port::InputCapture::stop(self);
    }
}

/// Opens the system's window for each permission not given yet: Accessibility (to put input in and hold back what is
/// captured) and Input Monitoring (to see it). Each returns at once; the user answers in System Settings, and the core
/// starts the input again until it can. On macOS, also says in the log when Universal Control is on.
fn ask_for_permissions() {
    for permission in [Permission::Accessibility, Permission::InputMonitoring] {
        input::ask(permission);
    }
    #[cfg(target_os = "macos")]
    crate::universal_control::warn_when_on();
}

fn permissions() -> InputStatus {
    InputStatus::from_permissions(
        input::permitted(Permission::Accessibility),
        input::permitted(Permission::InputMonitoring),
    )
}

#[cfg(target_os = "macos")]
fn settings_url(permission: InputPermission) -> &'static str {
    match permission {
        InputPermission::Accessibility => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        }
        InputPermission::InputMonitoring => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent"
        }
    }
}

/// Hands what the capture tells to the core until the capture is dropped, and releases it when the release keys are
/// down or when the core has not kept it for `KEEP_FOR`. The keys are told first: the capture then tells the ups of
/// everything down, and `Released`. This thread waits on nothing of the core's, so it does this while the core hangs.
fn hear(
    events: &Receiver<input::Event>,
    capture: &Weak<Mutex<Capture>>,
    sink: &SharedSink,
    lease: &Mutex<Lease>,
    initial: port::Screen,
) {
    let release = || {
        if let Some(capture) = capture.upgrade() {
            lock(&capture).release();
        }
    };
    let mut release_keys = ReleaseKeys::default();
    let mut check = Instant::now();
    #[cfg(target_os = "macos")]
    let (mut screen, mut screen_check) = (initial, check);
    #[cfg(not(target_os = "macos"))]
    let _ = initial;
    loop {
        // Check on a deadline, not just when the mouse is still. On loss the core stops both
        // mechanisms and retries them together, including when no tap could start at all. A tap that
        // goes on without Accessibility can stall the Mac's own input, and to ask costs a tap too.
        if Instant::now() >= check {
            let status = permissions();
            if !status.controllable() {
                if let Some(sink) = lock(sink).as_ref() {
                    sink.send(port::Event::AccessLost(status));
                }
                return;
            }
            check = Instant::now() + Duration::from_secs(1);
        }
        let now = Instant::now();
        if lock(lease).run_out(now) {
            tracing::warn!(
                milliseconds = KEEP_FOR.as_millis(),
                "the core did not keep the capture: the mouse and keyboard come back here"
            );
            release();
        }
        #[cfg(target_os = "macos")]
        let deadline = {
            if now >= screen_check {
                let current = crate::screen::current();
                if current != screen {
                    screen = current;
                    if let Some(sink) = lock(sink).as_ref() {
                        sink.send(port::Event::ScreenChanged(screen));
                    }
                }
                screen_check = now + Duration::from_millis(250);
            }
            check.min(screen_check)
        };
        #[cfg(not(target_os = "macos"))]
        let deadline = check;
        let wait = lock(lease).wait(now, deadline.saturating_duration_since(now));
        let event = match events.recv_timeout(wait) {
            Ok(event) => event,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                if let Some(sink) = lock(sink).as_ref() {
                    sink.send(port::Event::AccessLost(InputStatus::Unavailable));
                }
                return;
            }
        };
        deliver(event, &mut release_keys, lease, sink, release);
    }
}

fn deliver(
    event: input::Event,
    keys: &mut ReleaseKeys,
    lease: &Mutex<Lease>,
    sink: &SharedSink,
    release: impl FnOnce(),
) {
    let Some(told) = convert::told(event) else {
        tracing::trace!(?event, "captured, and left out");
        return;
    };
    log(&told);
    // Before the core hears of it, so a keeping that answers it finds the capture on.
    match told {
        port::Event::Crossed { .. } => lock(lease).crossed(Instant::now()),
        port::Event::Released => lock(lease).ended(),
        port::Event::Reached { .. }
        | port::Event::Input(_)
        | port::Event::OwnInput
        | port::Event::ScreenChanged(_)
        | port::Event::AccessLost(_) => {}
    }
    if keys.completed_by(&told) {
        tracing::info!("the release keys take the pointer and keyboard back");
        // No core or network round trip. The ups and Released queue behind this event.
        release();
    }
    if let Some(sink) = lock(sink).as_ref() {
        sink.send(told);
    }
}

fn log(told: &port::Event) {
    match told {
        port::Event::Crossed { edge, along } => {
            tracing::info!(?edge, "the capture began at an edge");
            tracing::trace!(along = along.fraction(), "where along it");
        }
        port::Event::Reached { edge, along } => {
            tracing::debug!(?edge, "the put-in pointer reached an edge");
            tracing::trace!(along = along.fraction(), "where along it");
        }
        port::Event::Input(input) => tracing::trace!(?input, "captured"),
        port::Event::Released => tracing::info!("the capture ended"),
        port::Event::OwnInput => tracing::debug!("this computer's own mouse or keyboard was used"),
        port::Event::ScreenChanged(screen) => tracing::debug!(?screen, "screen changed"),
        port::Event::AccessLost(status) => tracing::warn!(?status, "capture stopped"),
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_left_modifiers_release_even_when_nobody_is_listening() {
        let mut keys = ReleaseKeys::default();
        let lease = Mutex::new(Lease::default());
        let sink = Arc::new(Mutex::new(None));
        let mut released = 0;
        for usage in [0xe0, 0xe1, 0xe2, 0xe3] {
            let key = input::Key::from_usage(usage).expect("a left modifier");
            let event = input::Event::Input(input::Input::KeyDown { key, repeat: false });
            deliver(event, &mut keys, &lease, &sink, || released += 1);
            assert_eq!(released, i32::from(usage == 0xe3));
        }
    }

    #[test]
    fn a_crossing_starts_the_lease_and_the_end_of_the_capture_ends_it() {
        let mut keys = ReleaseKeys::default();
        let lease = Mutex::new(Lease::default());
        let sink = Arc::new(Mutex::new(None));
        let before = Instant::now();
        let crossed = input::Event::Crossed {
            edge: input::Edge::Right,
            along: 0.5,
        };
        deliver(crossed, &mut keys, &lease, &sink, || {});
        let until = lock(&lease).until().expect("a crossing starts the lease");
        assert!(until >= before + KEEP_FOR);
        deliver(input::Event::Released, &mut keys, &lease, &sink, || {});
        assert_eq!(lock(&lease).until(), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn settings_targets_the_two_privacy_panes() {
        assert!(settings_url(InputPermission::Accessibility).ends_with("?Privacy_Accessibility"));
        assert!(settings_url(InputPermission::InputMonitoring).ends_with("?Privacy_ListenEvent"));
    }
}
