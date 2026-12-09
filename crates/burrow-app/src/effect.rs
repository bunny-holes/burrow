use burrow_domain::{Computer, Notice};

/// Everything the app wants done. The loop hands each one to a port.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Effect {
    /// Tell computers nearby about this one, and listen for them.
    StartDiscovery(Computer),
    /// Take this computer off the network and stop listening.
    StopDiscovery,
    /// Show an OS notification.
    Notify(Notice),
}
