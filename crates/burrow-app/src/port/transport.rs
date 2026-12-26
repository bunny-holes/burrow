//! Connections to other computers: listening on a port, dialing an address, and who turned out to be at the other end.

use std::net::SocketAddr;
use std::time::Duration;

use burrow_domain::{
    Along, Cell, CertificateDigest, ComputerName, Copied, Edge, Fingerprint, Input, InputStatus,
    Os, PairingCode, PortNumber, PortRange, RemoteDesktopStatus, TailscaleWay,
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
    /// What this computer shows for its user to type on the other, when it placed that one (`PLAN.md` §1). Made up by
    /// this computer for this connection, and known to nobody else: the other end has one of its own, and learns this
    /// one only from whoever types it there.
    pub code: PairingCode,
}

/// What may cross this connection once the two computers have said that they trust each other.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pairing {
    /// Messages are paced and clipboards left unread.
    Unpaired,
    /// The two computers share a desk.
    OnDesk,
    /// The two computers can speak at full speed but share no clipboard.
    Elsewhere,
}

/// Whether the sender of `Message::Pair` trusts the receiver already.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trust {
    /// The user placed the receiver, and nothing proves yet that it is the computer they meant: the sender shows a code
    /// and waits until it is typed on the receiver.
    WaitsForCode,
    /// The code was typed there before, or the user gave the receiver's key.
    Given,
}

/// Which end of a connection a pairing code was typed on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Typed {
    /// On this computer: the other end shows it.
    Here,
    /// On the other: this computer shows it, as `Peer::code`.
    There,
}

/// Whether the code typed on one end of a connection is the one the other shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Right,
    Wrong,
}

/// How the two computers agreed their session keys. The window shows it, and a fall to classic is warned about
/// (`PLAN.md` §1).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum KeyExchange {
    PostQuantum,
    Classic,
}

/// Whom this computer is connected with, whichever of the two dials.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Callers {
    Everyone,
    /// Only who is at an address of Tailscale's (`burrow_domain::is_of_tailscale`). Whoever is not is neither heard nor
    /// answered, so nobody else on the network learns that this computer listens.
    OverTailscale,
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
    /// Whether the sender takes Remote Desktop connections, on pairing and on every change. Never said by a system that
    /// has none.
    RemoteDesktop(RemoteDesktopStatus),
    /// The sender's user asks the receiver to turn Remote Desktop to it on. Heard only from a paired computer.
    TurnOnRemoteDesktop,
    /// The answer to `TurnOnRemoteDesktop`: what the receiver of it read once it had tried.
    TriedRemoteDesktop(RemoteDesktopStatus),
    /// The sender's user opens Remote Desktop to the receiver, and asks how to know it. Heard only from a paired
    /// computer.
    OpenRemoteDesktop,
    /// The answer to `OpenRemoteDesktop`: the certificate its Remote Desktop shows. None when it could not be read.
    RemoteDesktopShows(Option<CertificateDigest>),
    /// Keeps held keys alive and asks whether input is getting through, even when no key is down.
    Probe(u64),
    /// A reply to one probe. Being alive and actually putting input in are separate facts.
    Progress { probe: u64, put_in: bool },
    /// The sender placed the receiver in `cell` of its desk and arranges the two (`PLAN.md` §1). A receiver that trusts
    /// the sender shows it in the mirrored cell. One that does not, or that the sender does not trust yet, asks its user
    /// for the code the sender shows, and the name and OS are the sender's own, for that question. Said each time a
    /// connection to a computer it arranges stands, and each time the user places or moves that computer.
    Pair {
        name: ComputerName,
        os: Os,
        cell: Cell,
        trust: Trust,
    },
    /// The sender trusts the receiver and has it on its desk, arranged by the receiver: the answer to `Pair` once the
    /// user typed the code, and said again each time a connection stands. It is only what the sender says: a receiver
    /// that still waits for its code to be typed there does not take it for proof (#126).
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
    /// The sender trusts the receiver. Said over Tailscale, where the two share nothing and no desk is meant, each time
    /// a connection stands. A receiver that does not trust the sender answers `Unpair`.
    Trusts,
    /// Where the sender answers over Tailscale, on pairing and on every change: the receiver dials it there once it is
    /// not nearby. Heard only from a paired computer.
    AnswersAt(TailscaleWay),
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
    /// A code typed on one end was held against the one the other shows. Both ends hear the same verdict, each about its
    /// own part, and neither learns the code of the other from it. The end that shows the code hears it before anything
    /// the other says because of it.
    CodeChecked {
        connection: ConnectionId,
        typed: Typed,
        verdict: Verdict,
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
    /// Listens on the first free port of `ports`, on IPv6 and IPv4 at once, and takes the connections of `callers` from
    /// now on. What happens goes to `sink`. Returns the port it listens on. Starting again stops first, and listens on
    /// the port it had when that is one of `ports`: a computer that is far away knows no other.
    fn start(
        &mut self,
        ports: PortRange,
        callers: Callers,
        sink: Sink<Event>,
    ) -> Result<PortNumber, Error>;

    /// Dials `address`. Returns at once; `Connected` or `Unreachable` follows. Does nothing when not started.
    fn connect(&mut self, address: SocketAddr);

    /// Closes one connection. Both computers hear `Closed` for it, this one too. A connection it does not know, or one
    /// already closed, is left alone.
    fn close(&mut self, connection: ConnectionId);

    /// Sends `message` to the other end. Returns at once. A connection it does not know, or one already closed, drops it.
    fn send(&mut self, connection: ConnectionId, message: Message);

    /// Holds `code`, which the user typed here, against the one the other end shows. Returns at once; `CodeChecked` with
    /// `Typed::Here` follows once the other end expects a code, or the connection closes. Whoever does not know the code
    /// gets one guess at it for each time, and nothing that helps to guess it later. An unknown or closed connection
    /// drops it.
    fn check_code(&mut self, connection: ConnectionId, code: PairingCode);

    /// Lets one code typed on the other end be held against `Peer::code`, which the user is shown now. A connection
    /// starts without: it can be to any computer on the network, and one that got a verdict on every guess would know
    /// the code before the user places it (#126). A code typed before one is expected waits, and saying this again
    /// before one was typed changes nothing. An unknown or closed connection is left alone.
    fn expect_code(&mut self, connection: ConnectionId);

    /// Hands over a clipboard and returns at once. Unknown or closed connections drop it. Messages go ahead of it. A
    /// newer clipboard takes the place of one still on its way, so the last one sent arrives, no older one arrives
    /// after it, and one in between may not arrive at all. Their order relative to messages is unspecified. It waits
    /// here until the other end takes clipboards.
    fn send_clipboard(&mut self, connection: ConnectionId, copied: Copied);

    /// A connection starts unpaired. Read messages at full speed once paired (#188), and accept clipboards
    /// only from a computer on this desk (#143, #185). When permission ends, drop any clipboard still arriving.
    /// Leave an unknown or closed connection alone.
    fn set_pairing(&mut self, connection: ConnectionId, pairing: Pairing);

    /// Finds which of `connections` go over Wi-Fi now: through the interface their packets leave by today, not the one
    /// a connection stood on, as a connection can move. Returns at once; one `WifiChecked` with the same `check`
    /// follows. It names only connections asked about that stand and go over Wi-Fi for sure: one whose way out cannot
    /// be told is left out, and so is every connection where the system does not say which interface is Wi-Fi. Does
    /// nothing when not started.
    fn check_wifi(&mut self, check: WifiCheck, connections: Vec<ConnectionId>);

    /// Closes every connection, so each other computer hears `Closed` at once, and stops listening: nobody is answered
    /// any more. Nothing reaches the sink after it returns. Calling it when nothing was started does nothing.
    fn stop(&mut self);
}
