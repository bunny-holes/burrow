//! Connections to other computers: listening on a port, dialing an address, and who turned out to be at the other end.

use std::net::SocketAddr;
use std::time::Duration;

use burrow_domain::{Copied, Edge, Fingerprint, Input, PortNumber, PortRange};

use super::Sink;

/// One connection, from the end of its handshake to its close. The adapter numbers them and never reuses a number.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ConnectionId(u64);

impl ConnectionId {
    pub const fn new(number: u64) -> Self {
        Self(number)
    }
}

/// Who is at the other end of a connection, as TLS proved it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Peer {
    pub fingerprint: Fingerprint,
    pub key_exchange: KeyExchange,
}

/// How the two computers agreed their session keys. The window shows it, and a fall to classic is warned about
/// (`PLAN.md` §1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyExchange {
    PostQuantum,
    Classic,
}

/// Which computer dialed a connection. Both ends of one connection see opposite sides, so two computers that each
/// dialed the other can agree on which connection to keep.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Dialed,
    Accepted,
}

/// What one computer tells another on a standing connection. Messages on one connection arrive in the order they were
/// sent.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Message {
    /// The pointer comes onto the receiving computer's screen over its `edge`. The sender is in control from now on, and
    /// its input follows. It says nothing of where along the edge: the pointer goes on from where this computer's own
    /// cursor is (`PLAN.md` §0).
    Enter { edge: Edge },
    /// What the user does on the computer in control, for the computer the pointer is on.
    Input(Input),
    /// The pointer, moved by the computer in control, reached the sender's `edge`. The computer in control decides where
    /// it goes next.
    ReachedEdge { edge: Edge },
    /// Control between the two ends. From the computer in control: it sends no more input, and the receiver lets go of
    /// every key and button it holds. From the computer the pointer is on: its own mouse or keyboard was used, so it took
    /// control back, and the computer in control gives its pointer and keyboard back to itself.
    Leave,
    /// The computer in control is still there: it says so while keys or buttons are held and nothing else is sent, so the
    /// computer the pointer is on lets go of them when it goes quiet.
    KeepAlive,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    /// A handshake ended, whichever side dialed. `address` is where the other computer is; an IPv4 address is written
    /// as IPv4. The side that dialed hears the address it dialed (the contract checks it).
    Connected {
        connection: ConnectionId,
        peer: Peer,
        direction: Direction,
        address: SocketAddr,
    },
    /// Dialing `address` ended without a connection. `reason` is for the log.
    Unreachable { address: SocketAddr, reason: String },
    /// A connection ended: the other computer closed it or stopped, or the network went quiet.
    Closed { connection: ConnectionId },
    /// How long the way to the other computer and back took on this connection, as last measured. A standing connection
    /// tells it about once a second, measured on the keep-alive (`PLAN.md` §5). Never after its `Closed`.
    RoundTrip {
        connection: ConnectionId,
        round_trip: Duration,
    },
    /// What was copied on the other computer, received on its clipboard stream.
    ClipboardReceived {
        connection: ConnectionId,
        copied: Copied,
    },
    /// The other computer said `message` on this connection.
    Received {
        connection: ConnectionId,
        message: Message,
    },
}

/// Listening needs no permission on any OS, so there is no `PermissionNeeded` here.
#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
pub enum Error {
    #[error("no port in {0} is free")]
    NoFreePort(PortRange),
    #[error("listening failed: {0}")]
    Failed(String),
}

pub trait Transport: Send {
    /// Listens on the first free port of `ports`, on IPv6 and IPv4 at once, and takes connections from now on. What
    /// happens goes to `sink`. Returns the port it listens on. Starting again stops first.
    fn start(&mut self, ports: PortRange, sink: Sink<Event>) -> Result<PortNumber, Error>;

    /// Dials `address`. Returns at once; `Connected` or `Unreachable` follows. Does nothing when not started.
    fn connect(&mut self, address: SocketAddr);

    /// Closes one connection. Both computers hear `Closed` for it, this one too. A connection it does not know, or one
    /// already closed, is left alone.
    fn close(&mut self, connection: ConnectionId);

    /// Sends `message` to the other end. Returns at once. A connection it does not know, or one already closed, drops it.
    fn send(&mut self, connection: ConnectionId, message: Message);

    /// Queues a clipboard on its own stream and returns at once. Unknown or closed connections drop it.
    /// Clipboards on one connection arrive in send order. Their order relative to messages is unspecified.
    fn send_clipboard(&mut self, connection: ConnectionId, copied: Copied);

    /// Closes every connection, so each other computer hears `Closed` at once, and stops listening. Nothing reaches
    /// the sink after it returns. Calling it when nothing was started does nothing.
    fn stop(&mut self);
}
