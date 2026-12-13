//! The `InputEmulation` port over jeopseon's `Emulator`, which runs on a thread of its own.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use burrow_app::port::input_emulation as port;
use burrow_domain::Input;
use jeopseon::input::{Emulator, Releaser};

use crate::convert;

/// The releaser of the emulator running now, for `LetGo`.
type Current = Arc<Mutex<Option<Releaser>>>;

/// The `InputEmulation` port over jeopseon. Each start makes an emulator and stop ends it.
pub struct SystemInputEmulation {
    emulator: Option<Emulator>,
    current: Current,
}

impl SystemInputEmulation {
    pub fn new() -> Self {
        Self {
            emulator: None,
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

impl Default for SystemInputEmulation {
    fn default() -> Self {
        Self::new()
    }
}

/// Releases keys and buttons and cancels the open gesture from any thread.
#[derive(Clone)]
pub struct LetGo {
    current: Current,
}

impl LetGo {
    /// Asks the emulator to let go of everything, and waits for it at most `patience`: its thread may be the one that is
    /// panicking. Says whether it let go in time; true when nothing is put in.
    pub fn now(&self, patience: Duration) -> bool {
        let releaser = lock(&self.current).clone();
        releaser.is_none_or(|releaser| releaser.release_all(patience))
    }
}

impl port::InputEmulation for SystemInputEmulation {
    fn start(&mut self) -> Result<(), port::Error> {
        self.stop();
        let emulator = Emulator::start().map_err(|error| convert::emulation_error(&error))?;
        *lock(&self.current) = Some(emulator.releaser());
        self.emulator = Some(emulator);
        tracing::info!("putting in the mouse and keyboard is ready");
        Ok(())
    }

    fn emulate(&mut self, input: Input) {
        let Some(emulator) = &self.emulator else {
            return;
        };
        tracing::trace!(?input, "putting in");
        if let Some(input) = convert::to_put_in(input) {
            emulator.put(input);
        } else {
            tracing::trace!(?input, "a key jeopseon has no usage for: left out");
        }
    }

    fn release_all(&mut self) {
        if let Some(emulator) = &self.emulator {
            emulator.release_all();
            tracing::info!("asked to release keys and buttons and cancel any open gesture");
        }
    }

    /// Dropping the emulator lets go of what it holds and waits for its thread.
    fn stop(&mut self) {
        *lock(&self.current) = None;
        self.emulator = None;
    }
}

impl Drop for SystemInputEmulation {
    fn drop(&mut self) {
        port::InputEmulation::stop(self);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
