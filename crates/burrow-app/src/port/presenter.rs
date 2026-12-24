//! Handing what changed to the screen.

use crate::Snapshot;

pub trait Presenter: Send {
    /// Called only when something on screen changed. Must not wait for the screen to draw.
    fn present(&mut self, snapshot: Snapshot);

    /// Brings the desk window to the user, in front of the other windows and back when it was put away. Must not wait
    /// for it.
    fn bring_forward(&mut self);
}
