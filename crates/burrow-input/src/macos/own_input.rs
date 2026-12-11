//! This computer's own mouse and keyboard, told apart from what Burrow puts in: a listen-only event tap reads who posted
//! each event. What Burrow (and lan-mouse in it) posts carries this process's id; what a person does comes from the HID
//! system with none.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use core_foundation::runloop::CFRunLoop;
use core_graphics::event::{
    CGEvent, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType,
    CallbackResult, EventField,
};
use core_graphics::event_source::CGEventSourceStateID;

/// What a person does with a mouse or keyboard. A key's up and a button's up are left out: they finish what was begun.
const WATCHED: [CGEventType; 10] = [
    CGEventType::KeyDown,
    CGEventType::FlagsChanged,
    CGEventType::LeftMouseDown,
    CGEventType::RightMouseDown,
    CGEventType::OtherMouseDown,
    CGEventType::MouseMoved,
    CGEventType::LeftMouseDragged,
    CGEventType::RightMouseDragged,
    CGEventType::OtherMouseDragged,
    CGEventType::ScrollWheel,
];

/// How long dropping waits for the tap's thread to end.
const STOP_PATIENCE: Duration = Duration::from_secs(1);

/// The tap, on a thread of its own with its run loop. It tells once each time it is armed.
pub(crate) struct OwnInputWatch {
    armed: Arc<AtomicBool>,
    run_loop: CFRunLoop,
    thread: Option<JoinHandle<()>>,
}

impl OwnInputWatch {
    /// Starts the tap, disarmed. `None` when macOS gives no tap, as without Input Monitoring for keys.
    pub(crate) fn start(told: impl Fn() + Send + 'static) -> Option<Self> {
        let armed = Arc::new(AtomicBool::new(false));
        let tapping = Arc::clone(&armed);
        let (ready, run_loop) = mpsc::sync_channel(1);
        let thread = thread::Builder::new()
            .name("burrow-own-input".to_owned())
            .spawn(move || tap(&tapping, &told, &ready))
            .ok()?;
        if let Ok(run_loop) = run_loop.recv() {
            Some(Self {
                armed,
                run_loop,
                thread: Some(thread),
            })
        } else {
            let _ = thread.join();
            tracing::warn!(
                "this computer's own mouse and keyboard cannot be watched: macOS gave no event tap"
            );
            None
        }
    }

    /// Whether the next use of the mouse or keyboard is told.
    pub(crate) fn arm(&self, watch: bool) {
        self.armed.store(watch, Ordering::Relaxed);
    }
}

impl Drop for OwnInputWatch {
    fn drop(&mut self) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        // Stopping a run loop before it runs does nothing, so it is told again until its thread has ended.
        let given_up = Instant::now() + STOP_PATIENCE;
        while !thread.is_finished() {
            if Instant::now() > given_up {
                tracing::warn!(
                    "the tap on this computer's own input did not stop in time: left running"
                );
                return;
            }
            self.run_loop.stop();
            thread::sleep(Duration::from_millis(5));
        }
        let _ = thread.join();
    }
}

/// Runs the tap until its run loop is stopped. The run loop is handed out once the tap is in it.
fn tap(armed: &AtomicBool, told: &impl Fn(), ready: &mpsc::SyncSender<CFRunLoop>) {
    let this_process = i64::from(std::process::id());
    let tapped = CGEventTap::with_enabled(
        CGEventTapLocation::Session,
        CGEventTapPlacement::TailAppendEventTap,
        CGEventTapOptions::ListenOnly,
        WATCHED.to_vec(),
        |_proxy, _type, event| {
            if armed.load(Ordering::Relaxed)
                && is_a_persons(event, this_process)
                && armed.swap(false, Ordering::Relaxed)
            {
                told();
            }
            CallbackResult::Keep
        },
        || {
            let _ = ready.send(CFRunLoop::get_current());
            CFRunLoop::run_current();
        },
    );
    if tapped.is_err() {
        tracing::debug!("no event tap for this computer's own input");
    }
}

/// From the HID system and not posted by this process: a person's hand on this computer.
fn is_a_persons(event: &CGEvent, this_process: i64) -> bool {
    event.get_integer_value_field(EventField::EVENT_SOURCE_UNIX_PROCESS_ID) != this_process
        && event.get_integer_value_field(EventField::EVENT_SOURCE_STATE_ID)
            == CGEventSourceStateID::HIDSystemState as i64
}
