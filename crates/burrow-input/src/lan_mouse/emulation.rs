//! The `InputEmulation` port over lan-mouse's `input-emulation`, on a thread of its own.

use std::collections::HashSet;
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use burrow_app::port::input_emulation as port;
use burrow_domain::{ButtonCode, Input, Press};
use input_emulation::{Backend, EmulationCreationError, EmulationHandle};
use input_event::Event;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use super::convert;
use super::worker::{Ready, Worker};

#[cfg(target_os = "macos")]
const BACKEND: Backend = Backend::MacOs;
#[cfg(target_os = "windows")]
const BACKEND: Backend = Backend::Windows;

/// Everything is put in for one place, so one handle is all lan-mouse needs.
const HANDLE: EmulationHandle = 0;

enum Command {
    Emulate(Input),
    /// Lets go of everything; says so on the sender when there is one.
    ReleaseAll(Option<SyncSender<()>>),
}

/// The commands of the thread running now, for `LetGo`.
type Current = Arc<Mutex<Option<UnboundedSender<Command>>>>;

/// The `InputEmulation` port over lan-mouse. Each start makes an emulation on a thread of its own and stop ends it.
pub struct LanMouseEmulation {
    worker: Option<Worker<Command>>,
    current: Current,
}

impl LanMouseEmulation {
    pub fn new() -> Self {
        Self {
            worker: None,
            current: Arc::default(),
        }
    }

    /// A way to let go of what is put in from outside the core, as a panic hook does before the process ends.
    pub fn letting_go(&self) -> LetGo {
        LetGo {
            current: Arc::clone(&self.current),
        }
    }
}

impl Default for LanMouseEmulation {
    fn default() -> Self {
        Self::new()
    }
}

/// Lets go of every key and button put in, from any thread.
#[derive(Clone)]
pub struct LetGo {
    current: Current,
}

impl LetGo {
    /// Asks the emulation's thread to let go of everything, and waits for it at most `patience`: the thread may be the
    /// one that is panicking.
    pub fn now(&self, patience: Duration) {
        let Some(commands) = lock(&self.current).clone() else {
            return;
        };
        let (done, finished) = mpsc::sync_channel(1);
        if commands.send(Command::ReleaseAll(Some(done))).is_ok() {
            let _ = finished.recv_timeout(patience);
        }
    }
}

impl port::InputEmulation for LanMouseEmulation {
    fn start(&mut self) -> Result<(), port::Error> {
        self.stop();
        let worker = Worker::start(
            "burrow-input-emulation",
            port::Error::Failed("the emulation thread ended before it began".to_owned()),
            serve,
        )?;
        *lock(&self.current) = Some(worker.commands());
        self.worker = Some(worker);
        Ok(())
    }

    fn emulate(&mut self, input: Input) {
        if let Some(worker) = &self.worker {
            worker.send(Command::Emulate(input));
        }
    }

    fn release_all(&mut self) {
        if let Some(worker) = &self.worker {
            worker.send(Command::ReleaseAll(None));
        }
    }

    fn stop(&mut self) {
        *lock(&self.current) = None;
        if let Some(worker) = self.worker.take() {
            worker.stop();
        }
    }
}

impl Drop for LanMouseEmulation {
    fn drop(&mut self) {
        port::InputEmulation::stop(self);
    }
}

/// Runs until the commands end, and lets go of everything held before it stops.
async fn serve(ready: Ready<port::Error>, mut commands: UnboundedReceiver<Command>) {
    let emulation = match input_emulation::InputEmulation::new(Some(BACKEND)).await {
        Ok(emulation) => emulation,
        Err(error) => {
            let _ = ready.send(Err(creation_error(&error)));
            return;
        }
    };
    let mut putting = Putting::new(emulation).await;
    tracing::info!("putting in the mouse and keyboard is ready");
    let _ = ready.send(Ok(()));
    while let Some(command) = commands.recv().await {
        match command {
            Command::Emulate(input) => putting.emulate(input).await,
            Command::ReleaseAll(done) => {
                putting.release_all().await;
                if let Some(done) = done {
                    let _ = done.send(());
                }
            }
        }
    }
    putting.release_all().await;
    putting.emulation.terminate().await;
}

/// What puts input in, and what of it is held down.
struct Putting {
    emulation: input_emulation::InputEmulation,
    /// Buttons held down: lan-mouse lets go of keys by itself but not of buttons.
    buttons: HashSet<ButtonCode>,
}

impl Putting {
    async fn new(mut emulation: input_emulation::InputEmulation) -> Self {
        // lan-mouse drops the keys of a handle it has not been given.
        emulation.create(HANDLE).await;
        Self {
            emulation,
            buttons: HashSet::new(),
        }
    }

    async fn emulate(&mut self, input: Input) {
        tracing::trace!(?input, "putting in");
        if let Input::Button { button, press } = input {
            match press {
                Press::Down => self.buttons.insert(button),
                Press::Up => self.buttons.remove(&button),
            };
        }
        consume(&mut self.emulation, convert::event_of(input)).await;
    }

    async fn release_all(&mut self) {
        let buttons = self.buttons.len();
        for button in self.buttons.drain().collect::<Vec<_>>() {
            let up = Input::Button {
                button,
                press: Press::Up,
            };
            consume(&mut self.emulation, convert::event_of(up)).await;
        }
        if let Err(error) = self.emulation.release_keys(HANDLE).await {
            tracing::warn!(%error, "keys were not let go");
            return;
        }
        tracing::info!(buttons, "every key and button put in was let go");
    }
}

async fn consume(emulation: &mut input_emulation::InputEmulation, event: Event) {
    if let Err(error) = emulation.consume(event, HANDLE).await {
        tracing::warn!(%error, "an input was not put in");
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// lan-mouse's macOS error type is private, so its permission errors are told by their words: both say "permission".
#[cfg(target_os = "macos")]
fn creation_error(error: &EmulationCreationError) -> port::Error {
    let words = error.to_string();
    if matches!(error, EmulationCreationError::MacOs(_)) && words.contains("permission") {
        return port::Error::PermissionNeeded(
            "allow Burrow in System Settings › Privacy & Security › Accessibility".to_owned(),
        );
    }
    port::Error::Failed(words)
}

/// Windows asks the user for nothing to put the mouse and keyboard in.
#[cfg(not(target_os = "macos"))]
fn creation_error(error: &EmulationCreationError) -> port::Error {
    port::Error::Failed(error.to_string())
}
