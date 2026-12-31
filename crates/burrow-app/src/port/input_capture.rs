//! Capturing this computer's mouse and keyboard: once the pointer crosses an edge that leads to another computer, what
//! the user does goes there instead.

use std::time::Duration;

use burrow_domain::{Along, Edge, Input, InputPermission, InputStatus};

use super::Sink;

/// How long a capture lasts without `keep`. Whatever else holds it, a capture the core stops keeping is let go after
/// this, so a core that hangs cannot keep the user's pointer and keyboard: the core keeps it with every probe it sends
/// (`ReturnHome`), ten times as often.
pub const KEEP_FOR: Duration = Duration::from_secs(1);

/// The local session and its displays, independent of input permissions.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Screen {
    #[default]
    Ready,
    Locked,
    Asleep,
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    /// This computer's own pointer crossed `edge` of its screen, there `along` it. From now on the pointer and keyboard
    /// are captured: this computer's cursor stays at the edge, and what the user does comes as `Input` until
    /// `Released`.
    Crossed {
        edge: Edge,
        along: Along,
    },
    /// The pointer, moved by input put in from another computer, reached `edge` of this computer's screen, there `along`
    /// it. Nothing is captured. Told once each time it gets there, and again after each `InputEmulation::enter`.
    Reached {
        edge: Edge,
        along: Along,
    },
    /// What the user did while captured.
    Input(Input),
    /// The capture ended: the user took the pointer and keyboard back with the release keys (left Control, Shift, Alt
    /// and Meta together), `release` was called, or the OS ended it. The capture reports key and button releases and
    /// any gesture cancellation as `Input` first. Each `Crossed` is followed by one `Released`.
    Released,
    /// This computer's own mouse or keyboard was used while `watch_own_input` asked for it: a person here, not input
    /// another computer had put in. Told once for each asking.
    OwnInput,
    /// A permission was revoked while capture was running.
    AccessLost(InputStatus),
    ScreenChanged(Screen),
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

    /// Starts watching no edge. Returns the initial screen before any changes reported to `sink`.
    fn start(&mut self, sink: Sink<Event>) -> Result<Screen, Error>;

    /// The edges whose crossing captures, in place of those given before. Returns at once.
    fn watch(&mut self, edges: &[Edge]);

    /// Gives the pointer and keyboard back to this computer, the cursor where it crossed. Returns at once.
    fn release(&mut self);

    /// Gives the pointer and keyboard back to this computer, the cursor at its screen's `edge`, `along` it: where the
    /// pointer comes back from another computer. Returns at once.
    fn release_to(&mut self, edge: Edge, along: Along);

    /// Whether to tell the next use of this computer's own mouse or keyboard (`Event::OwnInput`). Returns at once.
    fn watch_own_input(&mut self, watch: bool);

    /// The core still runs and still sends: the capture holds for another `KEEP_FOR`. A capture not kept within
    /// `KEEP_FOR` of its crossing or of the last keeping is released, with no core and no network, as the release keys
    /// release it. Returns at once.
    fn keep(&mut self);

    /// Releases what it holds and stops. Nothing reaches the sink after it returns. Calling it when nothing was
    /// started does nothing.
    fn stop(&mut self);
}
