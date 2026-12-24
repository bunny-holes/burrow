//! Remote Desktop to this computer: whether it takes connections, and turning it on when a paired computer asks.
//! Opening a session to another computer is not this port's.

use burrow_domain::RemoteDesktopStatus;

use super::Sink;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// What one `check` read.
    Checked(RemoteDesktopStatus),
    /// What was read after one `turn_on`, whether it turned it on or not.
    Tried(RemoteDesktopStatus),
}

pub trait RemoteDesktop: Send {
    /// Whether this system can have Remote Desktop at all, as Windows can. The core never asks one that cannot.
    fn exists(&self) -> bool;

    /// Reads whether this computer takes Remote Desktop connections. Returns at once; one `Checked` follows. Events
    /// come in the order their settings were read, so an older reading never follows a newer one.
    fn check(&mut self, sink: Sink<Event>);

    /// Lets Remote Desktop connections in, as the system's own switch does: the setting and the firewall. Whoever
    /// connects signs in before a session starts. Returns at once; one `Tried` follows. Only what is `Off` is turned on,
    /// and when that fails no connection is let in.
    fn turn_on(&mut self, sink: Sink<Event>);
}
