//! Connections to other computers: listening on a port, dialing an address, and who turned out to be at the other end.

use std::net::SocketAddr;
use std::time::Duration;

use burrow_domain::{
    Along, Cell, ComputerName, Copied, Edge, Fingerprint, Input, InputStatus, Os, PairingCode,
    PortNumber, PortRange,
};
use serde::{Deserialize, Serialize};

use super::Sink;

/// One connection, from the end of its handshake to its close. The adapter numbers them and never reuses a number.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ConnectionId(u64);

impl ConnectionId {
    pub const fn new(number: u64) -> Self {
        Self(number)
    }
}

/// One asking of `Transport::check_wifi`. The core numbers them in order, so an answer that comes after a newer one is
/// known for what it is.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct WifiCheck(u64);

impl WifiCheck {
    pub const fn new(number: u64) -> Self {
        Self(number)
    }

    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

/// Who is at the other end of a connection, as TLS proved it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Peer {
    pub fingerprint: Fingerprint,
    pub key_exchange: KeyExchange,
    /// The code both ends of this connection read alike, and nobody else's (`PLAN.md` §1). The adapter works it out from
    /// both fingerprints and a random number from each end, which each end promised before it saw the other's, so a
    /// computer in the middle, with a connection to each, cannot make the two codes match. It never crosses the network.
    pub code: PairingCode,
}

/// How the two computers agreed their session keys. The window shows it, and a fall to classic is warned about
/// (`PLAN.md` §1).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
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
#[derive(Clone, PartialEq, Debug)]
pub enum Message {
    /// The pointer comes onto the receiving computer's screen over its `edge`, at the same place `along` it as it left
    /// the sender's screen. The sender is in control from now on, and its input follows (`PLAN.md` §0).
    Enter { edge: Edge, along: Along },
    /// What the user does on the computer in control, for the computer the pointer is on.
    Input(Input),
    /// The pointer, moved by the computer in control, reached the sender's `edge`, there `along` it. The computer in
    /// control decides where it goes next, and it comes in there at the same place along.
    ReachedEdge { edge: Edge, along: Along },
    /// The computer in control stops sending input, or the receiving computer takes control back.
    /// The receiver releases its keys and buttons and cancels any open gesture.
    Leave,
    /// What this computer can do, on pairing and on every change.
    Access(InputStatus),
    /// Keeps held keys alive and asks whether input is getting through, even when no key is down.
    Probe(u64),
    /// A reply to one probe. Being alive and actually putting input in are separate facts.
    Progress { probe: u64, put_in: bool },
    /// The sender placed the receiver in `cell` of its desk, so it trusts it and arranges the two (`PLAN.md` §1). A
    /// receiver that has the sender on its desk shows it in the mirrored cell; one that has not asks its user to place
    /// it, with the code the sender shows, and the name and OS are the sender's own, for that question. Said each time a
    /// connection to a computer it arranges stands, and each time the user places or moves that computer.
    Pair {
        name: ComputerName,
        os: Os,
        cell: Cell,
    },
    /// The sender has the receiver on its desk too, arranged by the receiver: the answer to `Pair` once the user typed
    /// the code, and said again each time a connection stands. From then on the two are paired.
    Accepted,
    /// The sender has the receiver on its desk too, as `Accepted` says, but not in the mirror of `cell`, the cell the
    /// receiver asked for with `Pair`: another computer, named `by`, stands there. The two desks disagree until the
    /// person takes that computer off the sender's desk or moves the pair on the receiver; the sender says `Accepted`
    /// once the cell is its.
    Taken { cell: Cell, by: ComputerName },
    /// The sender will not place the receiver: its user said no, typed a wrong code too often or did not answer in time.
    Decline,
    /// The sender took the receiver off its desk and trusts it no more; the receiver takes the sender off too. The next
    /// pairing starts again with a code.
    Unpair,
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
    /// The answer to `check_wifi`: which of the connections asked about go over Wi-Fi now.
    WifiChecked {
        check: WifiCheck,
        over_wifi: Vec<ConnectionId>,
    },
    /// What was copied on the other computer, received whole.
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
#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error, Serialize, Deserialize)]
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

    /// Hands over a clipboard and returns at once. Unknown or closed connections drop it. Messages go ahead of it. A
    /// newer clipboard takes the place of one still on its way, so the last one sent arrives, no older one arrives
    /// after it, and one in between may not arrive at all. Their order relative to messages is unspecified. It waits
    /// here until the other end takes clipboards.
    fn send_clipboard(&mut self, connection: ConnectionId, copied: Copied);

    /// Takes the clipboards of the other end from now on. A connection starts without: it can be to any computer on the
    /// network, and what such a one sends must not fill this one's memory (#143). An unknown or closed connection is
    /// left alone.
    fn take_clipboards(&mut self, connection: ConnectionId);

    /// Takes no clipboard of the other end any more. One on its way is let go of, and none is told after this returns
    /// but one that was whole already. An unknown or closed connection is left alone.
    fn refuse_clipboards(&mut self, connection: ConnectionId);

    /// Finds which of `connections` go over Wi-Fi now: through the interface their packets leave by today, not the one
    /// a connection stood on, as a connection can move. Returns at once; one `WifiChecked` with the same `check`
    /// follows. It names only connections asked about that stand and go over Wi-Fi for sure: one whose way out cannot
    /// be told is left out, and so is every connection where the system does not say which interface is Wi-Fi. Does
    /// nothing when not started.
    fn check_wifi(&mut self, check: WifiCheck, connections: Vec<ConnectionId>);

    /// Closes every connection, so each other computer hears `Closed` at once, and stops listening. Nothing reaches
    /// the sink after it returns. Calling it when nothing was started does nothing.
    fn stop(&mut self);
}
