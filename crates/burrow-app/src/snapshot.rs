use std::net::SocketAddr;

use burrow_domain::{Cell, Computer, Join, Notice, OnShelf, PortNumber};

use crate::port::discovery;
use crate::port::transport::{self, Peer};

/// What the screen shows, as plain values. Handed over only when it changed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Snapshot {
    pub this_computer: Computer,
    /// The computers on the desk, this computer among them, and whether each can be reached.
    pub desk: Vec<OnDesk>,
    /// The computers on the desk that are side by side, in the desk's order.
    pub joins: Vec<DeskJoin>,
    /// The computers heard nearby, in the order they were first heard, and what the user made of each.
    pub shelf: Vec<OnShelf>,
    /// The last notice for the window, if any. The window decides how long it stays.
    pub notice: Option<WindowNotice>,
    pub discovery: DiscoveryStatus,
    /// Where this computer listens for connections.
    pub listening: ListeningStatus,
    /// The connections that stand, one to each computer, in the order they stood.
    pub connections: Vec<Connection>,
}

/// A computer on the desk as the screen shows it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OnDesk {
    pub computer: Computer,
    pub cell: Cell,
    pub status: ComputerStatus,
}

/// A join on the desk as the screen shows it: live when neither end is offline (the draft's `findLinks`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DeskJoin {
    pub join: Join,
    pub live: bool,
}

/// Whether a computer on the desk is this one, connected, or out of reach.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ComputerStatus {
    ThisComputer,
    /// A connection to it stands. Being on the desk is what makes this computer trust it (`PLAN.md` §1).
    Connected,
    Offline,
}

/// A notice for the window, numbered so that the same news again starts it over.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WindowNotice {
    pub number: u64,
    pub notice: Notice,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DiscoveryStatus {
    Off,
    Looking,
    /// It stopped and says why, so a blocked permission is shown rather than an empty shelf.
    Failed(discovery::Error),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ListeningStatus {
    Off,
    On(PortNumber),
    /// It could not, and says why.
    Failed(transport::Error),
}

/// A connection as the screen shows it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Connection {
    pub peer: Peer,
    pub address: SocketAddr,
}
