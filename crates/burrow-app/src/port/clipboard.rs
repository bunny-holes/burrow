//! Watching copies on this computer and writing text received from another.

use super::Sink;
use burrow_domain::{ClipboardText, Copied};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A local copy, already size-checked. A copy marked concealed is never reported.
    Copied(Copied),
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("Burrow needs a permission to read the clipboard: {0}")]
    PermissionNeeded(String),
    #[error("watching the clipboard failed: {0}")]
    Failed(String),
}

pub trait Clipboard: Send {
    /// Watches new copies. Starting again stops the previous watch first.
    fn start(&mut self, sink: Sink<Event>) -> Result<(), Error>;
    /// Queues text for this computer and returns at once. This write produces no copy event.
    fn write(&mut self, text: &ClipboardText);
    /// Ends delivery before returning. Stopping before starting does nothing.
    fn stop(&mut self);
}
