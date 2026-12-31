use std::net::SocketAddr;
use std::time::Duration;

use burrow_domain::{
    Along, Cell, CertificateDigest, ComputerId, ComputerKey, Copied, Edge, Input, InputPermission,
    InputStatus, KeptPlaces, Mark, Nearby, NetworkId, PairingCode, PlaceId, PlaceName, PortNumber,
    RemoteDesktopStatus, Tailscale, WindowFocus,
};

use crate::port::airdrop::{self, Visibility};
use crate::port::commands::{self, Command, CommandId};
use crate::port::remote::{self, Host};
use crate::port::transport::{
    self, ConnectionId, Direction, Message, Peer, Typed, Verdict, WifiCheck,
};
use crate::port::{
    clipboard, discovery, input_capture, network, remote_desktop, shown_certificate, store,
};

/// Everything that happens to the app.
#[derive(Clone, PartialEq, Debug)]
pub enum Msg {
    /// The loop began. `run` sends it first, itself.
    Started,
    SetAutomaticUpdates(bool),
    AutomaticUpdatesNotKept(store::Error),
    Update(crate::port::updates::Event),
    UpdateInstalled(Result<(), crate::port::updates::Error>),
    /// The network this computer was on went away or changed, and which one it is on now is not known yet.
    NetworkLeft,
    /// This computer is on this network, or on none that can be told from another.
    NetworkSettled(Option<NetworkId>),
    /// Which network this computer is on cannot be told.
    NetworkFailed(network::Error),
    /// How the Tailscale on this computer is.
    TailscaleTold(Tailscale),
    NearbyHeard(Nearby),
    NearbyGone(ComputerId),
    DiscoveryFailed(discovery::Error),
    /// This computer listens for connections on this port.
    Listening(PortNumber),
    /// No port of the range could be listened on.
    ListeningFailed(transport::Error),
    /// A connection stood: TLS proved who is at the other end.
    Connected {
        connection: ConnectionId,
        peer: Peer,
        direction: Direction,
        address: SocketAddr,
    },
    /// Dialing `address` reached no Burrow.
    Unreachable {
        address: SocketAddr,
        reason: String,
    },
    /// A connection ended, whoever ended it.
    ConnectionClosed(ConnectionId),
    /// A connection measured how long the way to the other computer and back takes.
    RoundTrip {
        connection: ConnectionId,
        round_trip: Duration,
    },
    /// A code typed on one end of this connection was held against the one the other shows.
    CodeChecked {
        connection: ConnectionId,
        typed: Typed,
        verdict: Verdict,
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
    /// This computer's own pointer crossed `edge` of its screen, there `along` it, and is captured.
    Crossed {
        edge: Edge,
        along: Along,
    },
    /// The pointer put in from another computer reached `edge` of this computer's screen, there `along` it.
    Reached {
        edge: Edge,
        along: Along,
    },
    /// What the user did while the pointer and keyboard are captured.
    Captured(Input),
    /// The capture ended: the release keys, the core's own release, or the OS.
    CaptureReleased,
    /// This computer's own mouse or keyboard was used while it was watched for.
    OwnInput,
    ScreenChanged(input_capture::Screen),
    /// The screen became unavailable before the pointer could enter.
    EntryRefused,
    InputChecked(InputStatus),
    /// The user asked to see `permission` in the system's settings, whether it is on or not.
    OpenInputSettings(InputPermission),
    /// The user asked to see `AirDrop`'s pane in the system's settings, from the notice that `AirDrop` is on.
    OpenAirDropSettings,
    /// Whether `AirDrop` lets nearby devices find this computer, as one check read it.
    AirDropChecked(Visibility),
    /// Which of the connections one Wi-Fi check asked about go over Wi-Fi now.
    WifiChecked {
        check: WifiCheck,
        over_wifi: Vec<ConnectionId>,
    },
    /// Whether this computer takes Remote Desktop connections, as one check read it.
    RemoteDesktopChecked(RemoteDesktopStatus),
    /// The same, read after this computer tried to turn it on.
    RemoteDesktopTried(RemoteDesktopStatus),
    /// The certificate that Remote Desktop to this computer shows, as one reading found it.
    RemoteDesktopShows(Option<CertificateDigest>),
    /// The user said yes to turning on Remote Desktop to a connected computer.
    TurnOnRemoteDesktop(ComputerId),
    /// The user opens Remote Desktop to a connected computer. The window that shows it runs on its own
    /// (`remote_screen`); from here it needs the certificate to know that computer by.
    OpenRemoteDesktop(ComputerId),
    ProgressRead {
        connection: ConnectionId,
        probe: u64,
        put_in: bool,
    },
    /// Something was copied on this computer, its size already held against the limit.
    Copied(Copied),
    /// Watching the clipboard could not start.
    ClipboardFailed(clipboard::Error),
    /// The window gained or lost the OS focus.
    WindowFocus(WindowFocus),
    /// The user set a computer on the shelf aside.
    Ignore(ComputerId),
    /// The user took back ignoring a computer.
    Restore(ComputerId),
    /// The user put a new computer from the shelf in a free cell of the desk.
    Place {
        computer: ComputerId,
        cell: Cell,
    },
    /// The user dragged a board card and dropped it in this cell.
    Move {
        computer: ComputerId,
        cell: Cell,
    },
    /// The user nudged a board card with an arrow key.
    Nudge {
        computer: ComputerId,
        toward: Edge,
    },
    /// The user took back placing a computer on this desk: it waits on the shelf again. That ends the pairing too, unless
    /// the two were paired before, as at another place.
    UndoPlace(ComputerId),
    /// The user ended the pairing with a computer, here or elsewhere: it comes off the desk of every place.
    EndPairing(ComputerId),
    /// The user said `network`, the one this computer is on, is a new place.
    MakePlace {
        network: NetworkId,
        name: PlaceName,
        mark: Mark,
    },
    /// The user said `network`, the one this computer is on, belongs to a place they have.
    JoinPlace {
        network: NetworkId,
        place: PlaceId,
    },
    /// The user said this network, the one this computer is on, is not the place it opened.
    ForgetNetwork(NetworkId),
    /// The user gave a place a name and a mark.
    RenamePlace {
        place: PlaceId,
        name: PlaceName,
        mark: Mark,
    },
    /// The user deleted a place, with its desk and its networks. The computers on it stay paired.
    ForgetPlace(PlaceId),
    /// The user typed the code a computer that asks to pair shows. `replacing` is the computer of the same name the user
    /// said it replaces, which comes off the desk.
    EnterPairingCode {
        computer: ComputerId,
        code: PairingCode,
        replacing: Option<ComputerId>,
    },
    /// The user will not pair with a computer that asks.
    DeclinePairing(ComputerId),
    /// The user asked for this computer's key on the clipboard, to paste on another computer.
    CopyKey,
    /// The user pasted text to trust the computer whose key it holds; the window asks before it is trusted. None when it
    /// holds no key: a clipboard can hold anything, so the text itself goes no further than the window.
    KeyPasted(Option<ComputerKey>),
    /// The user said yes to trusting the key they pasted.
    TrustPastedKey,
    /// The user said no to trusting the key they pasted.
    ForgetPastedKey,
    /// The user asked to pair with a computer on the desk over SSH, through the host of their SSH config that has its
    /// name. `replace` is the user's yes to the window saying it takes the place of the computer of the same name.
    PairOverSsh {
        computer: ComputerId,
        replace: bool,
    },
    /// The hosts of the user's SSH config.
    SshHosts(Vec<Host>),
    /// What the Burrow at `host` said its key is, over SSH.
    RemoteKeyHeard {
        host: Host,
        key: Result<ComputerKey, remote::Error>,
    },
    /// Whether the Burrow at `host` trusts this computer now.
    Introduced {
        host: Host,
        result: Result<(), remote::Error>,
    },
    /// The user asked this from a terminal.
    Command {
        command: CommandId,
        asked: Command,
    },
    /// Commands from a terminal cannot be taken.
    CommandsFailed(commands::Error),
    /// What the store answered when asked for the kept places.
    PlacesRecalled(Result<KeptPlaces, store::Error>),
    /// The places could not be kept.
    PlacesNotKept(store::Error),
    /// The user held the run button to start sharing again.
    StartSharing,
    /// The user held the run button to stop sharing.
    StopSharing,
    /// The user asked for the mouse and keyboard back, from the menu or the Dock: whichever way
    /// they went, each computer has its own again.
    BringPointerBack,
    /// The moment the core asked to be woken at (`State::wake_at`) came with nothing else to do. `run` sends it itself.
    Woke,
    Quit,
    /// The user has Burrow end and start again, as macOS wants it for a change of Input Monitoring.
    StartAgain,
}

impl From<crate::port::updates::Event> for Msg {
    fn from(event: crate::port::updates::Event) -> Self {
        Self::Update(event)
    }
}

impl From<transport::Event> for Msg {
    fn from(event: transport::Event) -> Self {
        match event {
            transport::Event::Connected {
                connection,
                peer,
                direction,
                address,
            } => Self::Connected {
                connection,
                peer,
                direction,
                address,
            },
            transport::Event::Unreachable { address, reason } => {
                Self::Unreachable { address, reason }
            }
            transport::Event::Closed { connection } => Self::ConnectionClosed(connection),
            transport::Event::RoundTrip {
                connection,
                round_trip,
            } => Self::RoundTrip {
                connection,
                round_trip,
            },
            transport::Event::WifiChecked { check, over_wifi } => {
                Self::WifiChecked { check, over_wifi }
            }
            transport::Event::CodeChecked {
                connection,
                typed,
                verdict,
            } => Self::CodeChecked {
                connection,
                typed,
                verdict,
            },
            transport::Event::ClipboardReceived { connection, copied } => {
                Self::ClipboardReceived { connection, copied }
            }
            transport::Event::Received {
                connection,
                message,
            } => Self::Received {
                connection,
                message,
            },
        }
    }
}

impl From<network::Event> for Msg {
    fn from(event: network::Event) -> Self {
        match event {
            network::Event::Left => Self::NetworkLeft,
            network::Event::Settled(network) => Self::NetworkSettled(network),
            network::Event::Tailscale(tailscale) => Self::TailscaleTold(tailscale),
        }
    }
}

impl From<airdrop::Event> for Msg {
    fn from(airdrop::Event::Checked(visibility): airdrop::Event) -> Self {
        Self::AirDropChecked(visibility)
    }
}

impl From<remote_desktop::Event> for Msg {
    fn from(event: remote_desktop::Event) -> Self {
        match event {
            remote_desktop::Event::Checked(status) => Self::RemoteDesktopChecked(status),
            remote_desktop::Event::Tried(status) => Self::RemoteDesktopTried(status),
        }
    }
}

impl From<shown_certificate::Event> for Msg {
    fn from(shown_certificate::Event::Read(certificate): shown_certificate::Event) -> Self {
        Self::RemoteDesktopShows(certificate)
    }
}

impl From<commands::Event> for Msg {
    fn from(commands::Event::Asked { command, asked }: commands::Event) -> Self {
        Self::Command { command, asked }
    }
}

impl From<remote::Event> for Msg {
    fn from(event: remote::Event) -> Self {
        match event {
            remote::Event::KeyHeard { host, key } => Self::RemoteKeyHeard { host, key },
            remote::Event::Introduced { host, result } => Self::Introduced { host, result },
        }
    }
}

impl From<clipboard::Event> for Msg {
    fn from(clipboard::Event::Copied(copied): clipboard::Event) -> Self {
        Self::Copied(copied)
    }
}

impl From<discovery::Event> for Msg {
    fn from(event: discovery::Event) -> Self {
        match event {
            discovery::Event::Heard(nearby) => Self::NearbyHeard(nearby),
            discovery::Event::Gone(id) => Self::NearbyGone(id),
        }
    }
}

impl From<input_capture::Event> for Msg {
    fn from(event: input_capture::Event) -> Self {
        match event {
            input_capture::Event::Crossed { edge, along } => Self::Crossed { edge, along },
            input_capture::Event::Reached { edge, along } => Self::Reached { edge, along },
            input_capture::Event::Input(input) => Self::Captured(input),
            input_capture::Event::Released => Self::CaptureReleased,
            input_capture::Event::OwnInput => Self::OwnInput,
            input_capture::Event::ScreenChanged(screen) => Self::ScreenChanged(screen),
            input_capture::Event::AccessLost(status) => Self::InputChecked(status),
        }
    }
}
