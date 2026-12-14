//! `AirDrop` on this computer, read and never changed. While `AirDrop` lets nearby devices find a Mac, it takes the
//! Mac's one Wi-Fi radio off the network's channel now and then, and a connection over Wi-Fi stalls for 50–138 ms
//! (#100).

use super::Sink;

/// Whether `AirDrop` lets nearby devices find this computer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Visibility {
    /// `AirDrop` is off: receiving from No One.
    Hidden,
    /// Receiving from contacts only or from everyone: `AirDrop` looks for nearby devices.
    Discoverable,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// What one `check` read.
    Checked(Visibility),
}

pub trait AirDrop: Send {
    /// Whether this computer has `AirDrop` at all. The core never checks one that has not.
    fn exists(&self) -> bool;

    /// Reads whether `AirDrop` lets nearby devices find this computer. Returns at once; one `Checked` follows. A
    /// setting that is not there or cannot be read is `Hidden`.
    fn check(&mut self, sink: Sink<Event>);

    /// Opens `AirDrop`'s pane in the system's settings. Changes nothing.
    fn open_settings(&self);
}
