//! Capturing this computer's mouse and keyboard: once the pointer crosses an edge that leads to another computer, what
//! the user does goes there instead.

use burrow_domain::{Edge, Input, InputPermission, InputStatus};

use super::Sink;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    /// This computer's own pointer crossed `edge` of its screen. From now on the pointer and keyboard are captured:
    /// this computer's cursor stays at the edge, and what the user does comes as `Input` until `Released`.
    Crossed { edge: Edge },
    /// The pointer, moved by input put in from another computer, reached `edge` of this computer's screen. Nothing is
    /// captured. Told once each time it gets there.
    Reached { edge: Edge },
    /// What the user did while captured.
    Input(Input),
    /// The capture ended: the user took the pointer and keyboard back with the release keys (left Control, Shift, Alt
    /// and Meta together), `release` was called, or the OS ended it. Keys and buttons still down then were let go with
    /// `Input` just before. Each `Crossed` is followed by one `Released`.
    Released,
    /// This computer's own mouse or keyboard was used while `watch_own_input` asked for it: a person here, not input
    /// another computer had put in. Told once for each asking.
    OwnInput,
    /// A permission was revoked while capture was running.
    AccessLost(InputStatus),
}

#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
pub enum Error {
    /// The OS asks the user first, such as macOS for Accessibility or Input Monitoring. Says where to allow it.
    #[error("Burrow needs a permission to use the mouse and keyboard: {0}")]
    PermissionNeeded(String),
    #[error("capturing the mouse and keyboard failed: {0}")]
    Failed(String),
}

pub trait InputCapture: Send {
    /// Check both permissions with the OS, even if starting failed at the first one.
    fn permissions(&self) -> InputStatus;

    fn open_settings(&self, permission: InputPermission);

    /// Starts, watching no edge. What happens goes to `sink`. Starting again stops first.
    fn start(&mut self, sink: Sink<Event>) -> Result<(), Error>;

    /// The edges whose crossing captures, in place of those given before. Returns at once.
    fn watch(&mut self, edges: &[Edge]);

    /// Gives the pointer and keyboard back to this computer, the cursor where it crossed. Returns at once.
    fn release(&mut self);

    /// Whether to tell the next use of this computer's own mouse or keyboard (`Event::OwnInput`). Returns at once.
    fn watch_own_input(&mut self, watch: bool);

    /// Releases what it holds and stops. Nothing reaches the sink after it returns. Calling it when nothing was
    /// started does nothing.
    fn stop(&mut self);
}
