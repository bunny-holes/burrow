//! Handing what changed to the screen.

use crate::Snapshot;

pub trait Presenter: Send {
    /// Called only when something on screen changed. Must not wait for the screen to draw.
    fn present(&mut self, snapshot: Snapshot);
}
