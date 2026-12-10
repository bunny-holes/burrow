//! The `InputEmulation` port over lan-mouse's `input-emulation`, on a thread of its own.

use std::collections::HashSet;

use burrow_app::port::input_emulation as port;
use burrow_domain::{ButtonCode, Input, Press};
use input_emulation::{Backend, EmulationCreationError, EmulationHandle};
use input_event::Event;
use tokio::sync::mpsc::UnboundedReceiver;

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
    ReleaseAll,
}

/// The `InputEmulation` port over lan-mouse. Each start makes an emulation on a thread of its own and stop ends it.
pub struct LanMouseEmulation {
    worker: Option<Worker<Command>>,
}

impl LanMouseEmulation {
    pub fn new() -> Self {
        Self { worker: None }
    }
}

impl Default for LanMouseEmulation {
    fn default() -> Self {
        Self::new()
    }
}

impl port::InputEmulation for LanMouseEmulation {
    fn start(&mut self) -> Result<(), port::Error> {
        self.stop();
        self.worker = Some(Worker::start(
            "burrow-input-emulation",
            port::Error::Failed("the emulation thread ended before it began".to_owned()),
            serve,
        )?);
        Ok(())
    }

    fn emulate(&mut self, input: Input) {
        if let Some(worker) = &self.worker {
            worker.send(Command::Emulate(input));
        }
    }

    fn release_all(&mut self) {
        if let Some(worker) = &self.worker {
            worker.send(Command::ReleaseAll);
        }
    }

    fn stop(&mut self) {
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
    let mut emulation = match input_emulation::InputEmulation::new(Some(BACKEND)).await {
        Ok(emulation) => emulation,
        Err(error) => {
            let _ = ready.send(Err(creation_error(&error)));
            return;
        }
    };
    // lan-mouse drops the keys of a handle it has not been given.
    emulation.create(HANDLE).await;
    tracing::info!("putting in the mouse and keyboard is ready");
    let _ = ready.send(Ok(()));
    let mut buttons = HashSet::new();
    while let Some(command) = commands.recv().await {
        match command {
            Command::Emulate(input) => emulate(&mut emulation, &mut buttons, input).await,
            Command::ReleaseAll => release_all(&mut emulation, &mut buttons).await,
        }
    }
    release_all(&mut emulation, &mut buttons).await;
    emulation.terminate().await;
}

/// `buttons` is the ones held down: lan-mouse lets go of keys by itself but not of buttons.
async fn emulate(
    emulation: &mut input_emulation::InputEmulation,
    buttons: &mut HashSet<ButtonCode>,
    input: Input,
) {
    if let Input::Button { button, press } = input {
        match press {
            Press::Down => buttons.insert(button),
            Press::Up => buttons.remove(&button),
        };
    }
    tracing::trace!(?input, "putting in");
    consume(emulation, convert::event_of(input)).await;
}

async fn release_all(
    emulation: &mut input_emulation::InputEmulation,
    buttons: &mut HashSet<ButtonCode>,
) {
    let held = buttons.len();
    for button in buttons.drain().collect::<Vec<_>>() {
        let up = Input::Button {
            button,
            press: Press::Up,
        };
        consume(emulation, convert::event_of(up)).await;
    }
    if let Err(error) = emulation.release_keys(HANDLE).await {
        tracing::warn!(%error, "keys were not let go");
        return;
    }
    tracing::info!(buttons = held, "every key and button put in was let go");
}

async fn consume(emulation: &mut input_emulation::InputEmulation, event: Event) {
    if let Err(error) = emulation.consume(event, HANDLE).await {
        tracing::warn!(%error, "an input was not put in");
    }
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
