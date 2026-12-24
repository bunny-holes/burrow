//! What the user asks of the running Burrow from a terminal, on this computer or over SSH from another (`burrow key`,
//! `burrow trust`, `burrow pair --ssh`), and the answers (#73). The running app owns the desk, so a terminal changes it
//! only through here.

use burrow_domain::{Cell, Computer, ComputerKey, ComputerName};
use serde::{Deserialize, Serialize};

use super::Sink;
use super::remote::{self, Host};

/// One command, from its asking to its answer. The adapter numbers them in the order they come and never reuses a number.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CommandId(u64);

impl CommandId {
    pub const fn new(number: u64) -> Self {
        Self(number)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Command {
    /// Bring the desk window to the user: Burrow was opened again while it runs (#72).
    Show,
    /// This computer's key, to pass on.
    Key,
    /// Trust the computer whose key this is. `at` is where that computer has this one, when it arranges the two and
    /// says so, as it does over SSH; none when the user typed the command. `replace` says the computer of the same
    /// name and system on this desk is that one under an old key.
    Trust {
        key: ComputerKey,
        at: Option<Cell>,
        replace: bool,
    },
    /// Swap keys with the Burrow at `host` over SSH, so each trusts the other.
    PairOverSsh { host: Host, replace: bool },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Answer {
    /// The desk window was told to come forward.
    Shown,
    Key(ComputerKey),
    Trusted {
        computer: Computer,
        how: Trusted,
    },
    /// Each computer trusts the other now. They are paired once a connection between them stands.
    PairedOverSsh {
        computer: Computer,
        host: Host,
    },
    Refused(Refusal),
}

/// What trusting a key did on this desk.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Trusted {
    /// Placed in this cell; this computer arranges the two.
    Placed(Cell),
    /// Shown in this cell, the mirror of where the other computer has this one: it arranges the two.
    Followed(Cell),
    /// It was on the desk already.
    AlreadyOnDesk,
}

/// Why a key was not trusted, or a pairing over SSH did not end in both computers trusting each other.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Refusal {
    /// The key is this computer's own.
    OwnKey,
    /// This computer is at no place, so it has no desk to put another on.
    Outside,
    /// No cell of the desk is free.
    DeskFull,
    /// A pairing over SSH runs already, with this host.
    Busy { host: Host },
    /// SSH reached this very computer.
    ReachedItself { host: Host },
    /// The Burrow at `host` has another key than the computer the pairing started from, `card`, as the network
    /// claims it. Nothing was trusted.
    NotTheCard { host: Host, card: ComputerName },
    /// No `Host` of the SSH config matches the computer's name.
    NoHost { card: ComputerName },
    /// SSH, or the Burrow at its other end, failed. `trusted_here` is the computer this desk trusts by then.
    Remote {
        host: Host,
        error: remote::Error,
        trusted_here: Option<Computer>,
    },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    Asked { command: CommandId, asked: Command },
}

#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
pub enum Error {
    /// The OS would not let Burrow open the channel where it belongs.
    #[error("not allowed to answer commands at {0}")]
    PermissionNeeded(String),
    /// Another Burrow of this user answers already, or something else holds the place.
    #[error("another program answers commands at {0}")]
    Taken(String),
    #[error("answering commands failed: {0}")]
    Failed(String),
}

pub trait Commands: Send {
    /// Starts taking commands; each goes to `sink`. Starting again stops first.
    fn start(&mut self, sink: Sink<Event>) -> Result<(), Error>;

    /// Answers a command. One that is unknown, answered already or whose terminal left is dropped.
    fn answer(&mut self, command: CommandId, answer: Answer);

    /// Stops taking commands; a terminal still waiting hears the channel close. Nothing reaches the sink after it
    /// returns. Calling it when nothing was started does nothing.
    fn stop(&mut self);
}
