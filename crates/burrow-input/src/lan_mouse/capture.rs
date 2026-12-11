//! The `InputCapture` port over lan-mouse's `input-capture`, on a thread of its own.

use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use burrow_app::port::Sink;
use burrow_app::port::input_capture as port;
use burrow_domain::Edge;
use futures_core::Stream;
use input_capture::{Backend, CaptureCreationError, CaptureError, CaptureEvent, CaptureHandle};
use input_event::{Event, KeyboardEvent};
use tokio::sync::mpsc::UnboundedReceiver;

use super::convert;
use super::worker::{Ready, Worker};

#[cfg(target_os = "macos")]
const BACKEND: Backend = Backend::MacOs;
#[cfg(target_os = "windows")]
const BACKEND: Backend = Backend::Windows;

/// Where the thread sends what it captures. Emptied on stop, so nothing is sent after it.
type SharedSink = Arc<Mutex<Option<Sink<port::Event>>>>;

enum Command {
    Watch(Vec<Edge>),
    Release,
}

/// The `InputCapture` port over lan-mouse. Each start makes a capture on a thread of its own and stop ends it.
pub struct LanMouseCapture {
    running: Option<Running>,
    /// Whether the OS was asked for its permissions in this run: its windows are opened once, and later starts check
    /// quietly.
    asked: bool,
}

struct Running {
    worker: Worker<Command>,
    sink: SharedSink,
    /// This computer's own mouse and keyboard, told apart from what is put in. macOS only for now.
    #[cfg(target_os = "macos")]
    own_input: Option<crate::macos::OwnInputWatch>,
}

impl LanMouseCapture {
    pub fn new() -> Self {
        Self {
            running: None,
            asked: false,
        }
    }
}

impl Default for LanMouseCapture {
    fn default() -> Self {
        Self::new()
    }
}

impl port::InputCapture for LanMouseCapture {
    fn start(&mut self, sink: Sink<port::Event>) -> Result<(), port::Error> {
        self.stop();
        if !std::mem::replace(&mut self.asked, true) {
            #[cfg(target_os = "macos")]
            crate::macos::on_first_start();
        }
        let sink: SharedSink = Arc::new(Mutex::new(Some(sink)));
        let serving = Arc::clone(&sink);
        let worker = Worker::start(
            "burrow-input-capture",
            port::Error::Failed("the capture thread ended before it began".to_owned()),
            move |ready, commands| serve(serving, ready, commands),
        )?;
        #[cfg(target_os = "macos")]
        let own_input = {
            let told = Arc::clone(&sink);
            crate::macos::OwnInputWatch::start(move || tell(&told, port::Event::OwnInput))
        };
        self.running = Some(Running {
            worker,
            sink,
            #[cfg(target_os = "macos")]
            own_input,
        });
        Ok(())
    }

    fn watch(&mut self, edges: &[Edge]) {
        if let Some(running) = &self.running {
            running.worker.send(Command::Watch(edges.to_vec()));
        }
    }

    fn release(&mut self) {
        if let Some(running) = &self.running {
            running.worker.send(Command::Release);
        }
    }

    /// Windows could tell its own input by the injected flag of a low-level hook; that is not written yet, so there
    /// nothing is told.
    fn watch_own_input(&mut self, watch: bool) {
        #[cfg(target_os = "macos")]
        if let Some(own_input) = self
            .running
            .as_ref()
            .and_then(|running| running.own_input.as_ref())
        {
            own_input.arm(watch);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = watch;
    }

    fn stop(&mut self) {
        let Some(running) = self.running.take() else {
            return;
        };
        *lock(&running.sink) = None;
        #[cfg(target_os = "macos")]
        drop(running.own_input);
        running.worker.stop();
    }
}

impl Drop for LanMouseCapture {
    fn drop(&mut self) {
        port::InputCapture::stop(self);
    }
}

/// Runs until the commands end. What lan-mouse tells goes to `sink` as the port's events.
async fn serve(
    sink: SharedSink,
    ready: Ready<port::Error>,
    mut commands: UnboundedReceiver<Command>,
) {
    let mut capture = match input_capture::InputCapture::new(Some(BACKEND)).await {
        Ok(capture) => capture,
        Err(error) => {
            let _ = ready.send(Err(creation_error(&error)));
            return;
        }
    };
    tracing::info!(backend = ?BACKEND, "capturing the mouse and keyboard is ready");
    let _ = ready.send(Ok(()));
    let mut watched = Vec::new();
    loop {
        tokio::select! {
            command = commands.recv() => match command {
                Some(Command::Watch(edges)) => watch(&mut capture, &mut watched, edges).await,
                Some(Command::Release) => release(&mut capture).await,
                None => break,
            },
            event = next(&mut capture) => match event {
                Some(Ok((_, CaptureEvent::AutoRelease))) => {
                    give_back(&mut capture, &sink).await;
                    tracing::info!("the OS ended the capture, and the pointer and keyboard came back");
                }
                Some(Ok((_, CaptureEvent::HostInputState(state)))) => {
                    tracing::debug!(?state, "this computer was locked or unlocked");
                }
                Some(Ok((handle, event))) => {
                    let key = is_key(&event);
                    forward(&sink, handle, event);
                    if key && capture.keys_pressed(&convert::RELEASE_KEYS) {
                        give_back(&mut capture, &sink).await;
                        tracing::info!("the release keys took the pointer and keyboard back");
                    }
                }
                Some(Err(error)) => tracing::warn!(%error, "the capture reported an error"),
                None => {
                    tracing::warn!("the capture ended on its own");
                    break;
                }
            },
        }
    }
    if let Err(error) = capture.terminate().await {
        tracing::debug!(%error, "the capture did not end cleanly");
    }
}

async fn next(
    capture: &mut input_capture::InputCapture,
) -> Option<Result<(CaptureHandle, CaptureEvent), CaptureError>> {
    std::future::poll_fn(|cx| Pin::new(&mut *capture).poll_next(cx)).await
}

/// Watches `wanted` and no other edge. lan-mouse panics on a handle it has not been given, or has been given twice,
/// so each edge is created once and only what was created is destroyed.
async fn watch(
    capture: &mut input_capture::InputCapture,
    watched: &mut Vec<Edge>,
    wanted: Vec<Edge>,
) {
    let mut now = Vec::with_capacity(wanted.len());
    for edge in wanted {
        if !now.contains(&edge) {
            now.push(edge);
        }
    }
    for edge in watched.iter().filter(|edge| !now.contains(edge)) {
        match capture.destroy(convert::handle_of(*edge)).await {
            Ok(()) => tracing::info!(?edge, "no longer watching an edge"),
            Err(error) => tracing::warn!(?edge, %error, "an edge was not let go"),
        }
    }
    for edge in now.iter().filter(|edge| !watched.contains(edge)) {
        match capture
            .create(convert::handle_of(*edge), convert::position_of(*edge))
            .await
        {
            Ok(()) => tracing::info!(?edge, "watching an edge"),
            // lan-mouse has the handle by now, so the edge counts as watched: creating it again would panic.
            Err(error) => tracing::warn!(?edge, %error, "an edge cannot be watched"),
        }
    }
    *watched = now;
}

async fn release(capture: &mut input_capture::InputCapture) {
    match capture.release().await {
        Ok(()) => tracing::info!("the pointer and keyboard were given back"),
        Err(error) => tracing::warn!(%error, "the pointer and keyboard were not given back"),
    }
}

fn is_key(event: &CaptureEvent) -> bool {
    matches!(
        event,
        CaptureEvent::Input(Event::Keyboard(KeyboardEvent::Key { .. }))
    )
}

/// The release keys were pressed, or the OS ended the capture: this computer takes the pointer and keyboard back
/// without asking the core. Keys still down are let go on the other computer first, while the core is still sending
/// there.
async fn give_back(capture: &mut input_capture::InputCapture, sink: &SharedSink) {
    // Before `release`, which empties the list.
    let held = capture.take_pressed_keys();
    for input in convert::key_ups(held) {
        tell(sink, port::Event::Input(input));
    }
    release(capture).await;
    tell(sink, port::Event::Released);
}

fn tell(sink: &SharedSink, event: port::Event) {
    if let Some(sink) = lock(sink).as_ref() {
        sink.send(event);
    }
}

fn forward(sink: &SharedSink, handle: CaptureHandle, event: CaptureEvent) {
    let Some(edge) = convert::edge_of(handle) else {
        return;
    };
    let told = match event {
        CaptureEvent::Begin { .. } => {
            tracing::info!(?edge, "the capture began at an edge");
            port::Event::Crossed { edge }
        }
        CaptureEvent::Input(event) => {
            let Some(input) = convert::input_of(&event) else {
                tracing::trace!(%event, "captured, and left out");
                return;
            };
            tracing::trace!(?input, "captured");
            port::Event::Input(input)
        }
        // `serve` answers these itself.
        CaptureEvent::AutoRelease | CaptureEvent::HostInputState(_) => return,
    };
    tell(sink, told);
}

#[cfg(target_os = "macos")]
fn creation_error(error: &CaptureCreationError) -> port::Error {
    use input_capture::error::MacosCaptureCreationError::{
        AccessibilityPermission, InputMonitoringPermission,
    };
    match error {
        CaptureCreationError::MacOS(AccessibilityPermission) => port::Error::PermissionNeeded(
            "allow Burrow in System Settings › Privacy & Security › Accessibility".to_owned(),
        ),
        CaptureCreationError::MacOS(InputMonitoringPermission) => port::Error::PermissionNeeded(
            "allow Burrow in System Settings › Privacy & Security › Input Monitoring".to_owned(),
        ),
        other => port::Error::Failed(other.to_string()),
    }
}

/// Windows asks the user for nothing to capture the mouse and keyboard.
#[cfg(not(target_os = "macos"))]
fn creation_error(error: &CaptureCreationError) -> port::Error {
    port::Error::Failed(error.to_string())
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
