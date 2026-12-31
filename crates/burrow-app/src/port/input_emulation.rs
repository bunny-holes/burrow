//! Putting input from the computer in control into this one, as if the user did it here.

use burrow_domain::{Along, Edge, Input};

#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
pub enum Error {
    /// The OS asks the user first, such as macOS for Accessibility. Says where to allow it.
    #[error("Burrow needs a permission to put in the mouse and keyboard of another computer: {0}")]
    PermissionNeeded(String),
    #[error("putting in the mouse and keyboard of another computer failed: {0}")]
    Failed(String),
}

pub trait InputEmulation: Send {
    /// Whether the OS showed input since the previous check, not just a submission to the queue.
    fn take_progress(&mut self) -> bool;

    /// Readies the OS's way in. Asks for nothing yet: the OS asks the user when it needs to.
    fn start(&mut self) -> Result<(), Error>;

    /// Puts `input` into this computer. Returns at once. A key held down never repeats by itself: a repeat comes as
    /// `Input::KeyRepeat` and is put in as this computer's OS's own. A down for a key or button that is down already, a
    /// repeat or an up of one that is not, change nothing.
    fn emulate(&mut self, input: Input);

    /// Puts the cursor at this computer's screen's `edge`, `along` it, before the input that follows: where the pointer
    /// comes in from the computer in control. Returns at once. Reaching the edge it stands at is told again after it
    /// (`input_capture::Event::Reached`).
    /// Wakes a sleeping display on entry when supported. Returns false if the session cannot
    /// accept the crossing. A release also cancels an entry waiting for the display.
    fn enter(&mut self, edge: Edge, along: Along) -> bool;

    /// Cancels any open gesture and releases all keys and buttons (`PLAN.md` §0: when control leaves or the connection ends).
    fn release_all(&mut self);

    /// Releases what it holds and stops. Calling it when nothing was started does nothing.
    fn stop(&mut self);
}
