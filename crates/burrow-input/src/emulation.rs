//! The `InputEmulation` port over jeopseon's `Emulator`, which runs on a thread of its own.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use burrow_app::port::input_emulation as port;
use burrow_domain::{Along, Edge, Input};
use jeopseon::input::{Emulator, Releaser};

use crate::convert;
use crate::progress::Progress;

/// The releaser of the emulator running now, for `LetGo`.
type Current = Arc<Mutex<Option<Releaser>>>;

/// The `InputEmulation` port over jeopseon. Each start makes an emulator and stop ends it.
pub struct SystemInputEmulation {
    emulator: Option<(Emulator, Progress)>,
    first: bool,
    current: Current,
    leaves_secure_desktop: bool,
}

impl SystemInputEmulation {
    pub fn new() -> Self {
        Self {
            emulator: None,
            first: true,
            current: Arc::default(),
            leaves_secure_desktop: false,
        }
    }

    /// One that leaves the lock screen, the sign-in screen and elevation prompts of Windows to whoever is at the
    /// computer, also where this process gets there.
    pub fn without_secure_desktop() -> Self {
        let mut emulation = Self::new();
        emulation.leaves_secure_desktop = true;
        emulation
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
    fn take_progress(&mut self) -> bool {
        self.emulator
            .as_mut()
            .is_some_and(|(_, progress)| progress.take())
    }

    fn start(&mut self) -> Result<(), port::Error> {
        self.stop();
        let emulator = if self.leaves_secure_desktop {
            Emulator::start_without_secure_desktop()
        } else {
            Emulator::start()
        }
        .map_err(|error| convert::emulation_error(&error))?;
        let progress = Progress::start()?;
        *lock(&self.current) = Some(emulator.releaser());
        self.emulator = Some((emulator, progress));
        self.first = true;
        tracing::info!("putting in the mouse and keyboard is ready");
        Ok(())
    }

    fn emulate(&mut self, input: Input) {
        let Some((emulator, progress)) = &mut self.emulator else {
            return;
        };
        if std::mem::take(&mut self.first) {
            // Discard progress from before this crossing, including automatic key releases.
            progress.take();
        }
        tracing::trace!(?input, "putting in");
        if let Some(input) = convert::to_put_in(input) {
            emulator.put(input);
        } else {
            tracing::trace!(?input, "a key jeopseon has no usage for: left out");
        }
    }

    fn enter(&mut self, edge: Edge, along: Along) {
        let Some((emulator, _)) = &self.emulator else {
            return;
        };
        tracing::trace!(?edge, along = along.fraction(), "the pointer comes in");
        emulator.enter(convert::edge_to(edge), along.fraction());
    }

    fn release_all(&mut self) {
        if let Some((emulator, _)) = &self.emulator {
            self.first = true;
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
