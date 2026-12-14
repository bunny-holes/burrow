//! Finding computers nearby, and telling them about this one.

use burrow_domain::{Computer, ComputerId, Nearby, PortNumber};
use serde::{Deserialize, Serialize};

use super::Sink;

/// What the network says about computers nearby. It is a claim: the adapter cleans it into domain types first.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    Heard(Nearby),
    Gone(ComputerId),
}

#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error, Serialize, Deserialize)]
pub enum Error {
    /// The OS asks the user first, such as macOS for the local network. Says where to allow it.
    #[error("Burrow needs a permission to look nearby: {0}")]
    PermissionNeeded(String),
    #[error("looking nearby failed: {0}")]
    Failed(String),
}

pub trait Discovery: Send {
    /// Tells computers nearby about this one and the `port` it waits for connections on, and starts listening for
    /// them. What it hears goes to `sink`.
    fn start(
        &mut self,
        this_computer: &Computer,
        port: PortNumber,
        sink: Sink<Event>,
    ) -> Result<(), Error>;

    /// Takes this computer off the network, so the others drop it at once, and stops listening. Calling it when
    /// nothing was started does nothing.
    fn stop(&mut self);
}
