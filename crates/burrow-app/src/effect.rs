use std::net::SocketAddr;

use burrow_domain::{Computer, Notice, PortNumber, PortRange};

use crate::port::transport::ConnectionId;

/// Everything the app wants done. The loop hands each one to a port.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Effect {
    /// Tell computers nearby about this one and the port it listens on, and listen for them.
    StartDiscovery {
        this_computer: Computer,
        port: PortNumber,
    },
    /// Take this computer off the network and stop listening.
    StopDiscovery,
    /// Listen for connections on the first free port of the range.
    Listen(PortRange),
    /// Close every connection and stop listening.
    StopListening,
    /// Dial a computer at this address.
    Connect(SocketAddr),
    /// Close one connection, as when another to the same computer is kept.
    CloseConnection(ConnectionId),
    /// Show an OS notification.
    Notify(Notice),
}
