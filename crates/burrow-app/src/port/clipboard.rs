//! Watching copies on this computer and writing what another one copied.

use super::Sink;
use burrow_domain::{Contents, Copied};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A local copy, already size-checked: its text, or its picture when it has no text. A copy marked concealed is
    /// never reported, nor are copied files. The same copy made twice in a row is reported once.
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
    /// Queues `contents` for this computer and returns at once. This write produces no copy event.
    fn write(&mut self, contents: &Contents);
    /// Ends delivery before returning. Stopping before starting does nothing.
    fn stop(&mut self);
}
