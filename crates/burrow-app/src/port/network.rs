//! Which network this computer is on. The app knows by it at which place it is (#135). And how the Tailscale on it is, over
//! which computers of other places are reached (#185).

use burrow_domain::{NetworkId, Tailscale};

use super::Sink;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// This computer is no longer on the network told last, and which one it is on now is not known yet. `Settled`
    /// follows, for the same network again when it was only away.
    Left,
    /// This computer is on this network: told once after each start, and after each `Left`. None: on no network, or on
    /// one that nothing tells from another.
    Settled(Option<NetworkId>),
    /// How the Tailscale on this computer is: told once after each start and then at every change, and never by a system
    /// that does not say.
    Tailscale(Tailscale),
}

/// Telling the network needs no permission on any OS, so there is no `PermissionNeeded` here.
#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
pub enum Error {
    #[error("this system does not say which network it is on")]
    Unsupported,
    #[error("the network cannot be told: {0}")]
    Failed(String),
}

pub trait Network: Send {
    /// Starts telling `sink` which network this computer is on, from the one it is on now. A network keeps its id
    /// between starts of the app on this computer, and has another on any other computer. Starting again stops first.
    fn start(&mut self, sink: Sink<Event>) -> Result<(), Error>;

    /// Stops telling. Nothing reaches the sink after it returns. Calling it when nothing was started does nothing.
    fn stop(&mut self);
}
