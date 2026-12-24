use serde::{Deserialize, Serialize};

/// Whether a computer takes Remote Desktop connections, as it reads its own settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RemoteDesktopStatus {
    /// Connections are allowed, and the firewall lets them in.
    On,
    /// They are not allowed, or the firewall keeps them out. Burrow can turn both on.
    Off,
    /// An administrator's policy holds it off, which Burrow does not change.
    HeldOff,
    /// Nothing on the system takes the connections, as on Windows Home.
    NoHost,
    /// The settings could not be read.
    Unreadable,
}
