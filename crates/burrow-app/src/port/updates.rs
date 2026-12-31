//! Releases available for this installation. Only the adapter handles files, signatures and paths.

use super::Sink;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Release {
    pub version: [u64; 3],
    pub channel: Channel,
}

/// A stable release follows every preview of the same version.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Channel {
    Preview(u64),
    Stable,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, thiserror::Error)]
pub enum Error {
    #[error("could not reach the release or download it")]
    Download,
    #[error("the update could not be verified")]
    Invalid,
    #[error("the app folder is not writable")]
    PermissionNeeded,
    #[error("could not replace the app")]
    Install,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    Listed(Vec<Release>),
    Prepared,
    Failed(Error),
}

pub trait Updates: Send {
    /// None when this copy has no trusted source of updates for its platform.
    fn installed(&self) -> Option<Release>;
    fn list(&mut self, sink: Sink<Event>);
    /// Download, authenticate and stage the whole release. The installed app stays untouched.
    fn prepare(&mut self, release: Release, sink: Sink<Event>);
    /// Commit the staged replacement in one local operation.
    fn install(&mut self) -> Result<(), Error>;
    /// Stop pending requests and discard anything staged.
    fn cancel(&mut self);
}
