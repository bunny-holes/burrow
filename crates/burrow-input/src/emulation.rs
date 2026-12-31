//! The `InputEmulation` port over jeopseon's `Emulator`, which runs on a thread of its own.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use burrow_app::port::input_emulation as port;
use burrow_domain::{Along, Edge, Input};
use jeopseon::input::{Emulator, Kind, Releaser};

use crate::convert;
use crate::progress::Progress;

/// The releaser of the emulator running now, for `LetGo`.
type Current = Arc<Mutex<Option<Releaser>>>;

/// The `InputEmulation` port over jeopseon. Each start makes an emulator and stop ends it.
pub struct SystemInputEmulation {
    emulator: Option<(Emulator, Progress)>,
    #[cfg(target_os = "macos")]
    display: crate::wake::Display,
    current: Current,
    /// The kinds of input the OS refused that were logged since the emulator started, so each is logged once.
    refused: Vec<Kind>,
    leaves_secure_desktop: bool,
}

impl SystemInputEmulation {
    pub fn new() -> Self {
        Self {
            emulator: None,
            #[cfg(target_os = "macos")]
            display: crate::wake::Display::default(),
            current: Arc::default(),
            refused: Vec::new(),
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
        #[cfg(target_os = "macos")]
        if self.display.waiting() {
            if let Some(crossing) = self.display.ready()
                && let Some((emulator, progress)) = &mut self.emulator
            {
                tracing::info!("the display woke for the shared pointer");
                progress.take();
                emulator.enter(convert::edge_to(crossing.edge), crossing.along.fraction());
                for input in crossing.inputs {
                    self.emulate(input);
                }
            }
            // Waking alone never acknowledges an input.
            return false;
        }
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
        self.refused.clear();
        tracing::info!("putting in the mouse and keyboard is ready");
        Ok(())
    }

    fn emulate(&mut self, input: Input) {
        #[cfg(target_os = "macos")]
        if self.display.defer(input) {
            return;
        }
        let Some((emulator, _)) = &mut self.emulator else {
            return;
        };
        tracing::trace!(?input, "putting in");
        if let Some(input) = convert::to_put_in(input) {
            emulator.put(input);
        } else {
            tracing::trace!(?input, "a key jeopseon has no usage for: left out");
        }
        // jeopseon's own lines are kept quiet (`INPUT_QUIET` in the bin): what the OS refused is said here, by kind
        // only. The emulator puts input in on its own thread, so a refusal shows at the next input.
        for kind in not_yet_said(&mut self.refused, emulator.take_refused().kinds()) {
            tracing::warn!(
                kind = ?kind,
                "the OS refused input put in here; said once for each kind until the emulator starts again"
            );
        }
    }

    fn enter(&mut self, edge: Edge, along: Along) -> bool {
        let Some((emulator, progress)) = &mut self.emulator else {
            return false;
        };
        #[cfg(target_os = "macos")]
        {
            if !self.display.enter(edge, along) {
                return false;
            }
            if self.display.waiting() {
                return true;
            }
        }
        // Discard progress from the previous crossing, including automatic releases.
        progress.take();
        tracing::trace!(?edge, along = along.fraction(), "the pointer comes in");
        emulator.enter(convert::edge_to(edge), along.fraction());
        true
    }

    fn release_all(&mut self) {
        if let Some((emulator, _)) = &self.emulator {
            #[cfg(target_os = "macos")]
            self.display.cancel();
            emulator.release_all();
            tracing::info!("asked to release keys and buttons and cancel any open gesture");
        }
    }

    /// Dropping the emulator lets go of what it holds and waits for its thread.
    fn stop(&mut self) {
        #[cfg(target_os = "macos")]
        self.display.cancel();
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

/// The kinds in `kinds` that `said` does not hold yet, now added to it: each kind is said once.
fn not_yet_said(said: &mut Vec<Kind>, kinds: impl IntoIterator<Item = Kind>) -> Vec<Kind> {
    let mut new = Vec::new();
    for kind in kinds {
        if !said.contains(&kind) {
            said.push(kind);
            new.push(kind);
        }
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_refused_kind_is_said_once() {
        let mut said = Vec::new();
        assert_eq!(
            not_yet_said(&mut said, [Kind::Key, Kind::Scroll]),
            [Kind::Key, Kind::Scroll]
        );
        assert_eq!(
            not_yet_said(&mut said, [Kind::Key, Kind::Gesture]),
            [Kind::Gesture]
        );
        assert_eq!(not_yet_said(&mut said, [Kind::Scroll]), []);
    }
}
