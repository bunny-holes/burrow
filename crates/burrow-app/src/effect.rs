use std::net::SocketAddr;

use burrow_domain::{
    Along, Cell, Computer, ComputerKey, Contents, Copied, Edge, Input, InputPermission, KeptPlaces,
    Notice, PairingCode, PortNumber, PortRange,
};

use crate::port::commands::{Answer, CommandId};
use crate::port::remote::Host;
use crate::port::transport::{Callers, ConnectionId, Message, Pairing, WifiCheck};

/// Everything the app wants done. The loop hands each one to a port.
#[derive(Clone, PartialEq, Debug)]
pub enum Effect {
    KeepAutomaticUpdates(bool),
    ListUpdates,
    PrepareUpdate(crate::port::updates::Release),
    InstallUpdate,
    CancelUpdate,
    /// Tell which network this computer is on, from now on.
    WatchNetwork,
    /// Tell it no more.
    StopNetwork,
    /// Tell computers nearby about this one and the port it listens on, and listen for them.
    StartDiscovery {
        this_computer: Computer,
        port: PortNumber,
    },
    /// Take this computer off the network and stop listening.
    StopDiscovery,
    /// Listen on the first free port of the range, for the connections of these callers.
    Listen {
        ports: PortRange,
        callers: Callers,
    },
    /// Close every connection and stop listening.
    StopListening,
    /// Dial a computer at this address.
    Connect(SocketAddr),
    /// Close one connection, as when another to the same computer is kept.
    CloseConnection(ConnectionId),
    /// Show an OS notification.
    Notify(Notice),
    /// Bring the desk window to the user, who opened Burrow again.
    BringForward,
    /// Ready the mouse and keyboard of this computer: capturing them and putting in those of another.
    StartInput,
    OpenInputSettings(InputPermission),
    /// Open `AirDrop`'s pane in the system's settings.
    OpenAirDropSettings,
    /// Read whether `AirDrop` lets nearby devices find this computer.
    CheckAirDrop,
    /// Read whether this computer takes Remote Desktop connections.
    CheckRemoteDesktop,
    /// Let Remote Desktop connections in to this computer, as a paired one asked.
    TurnOnRemoteDesktop,
    /// Read the certificate that Remote Desktop to this computer shows, for a paired computer that connects next.
    ReadRemoteDesktopCertificate,
    /// Find which of these connections go over Wi-Fi now.
    CheckWifi {
        check: WifiCheck,
        connections: Vec<ConnectionId>,
    },
    ReadProgress {
        connection: ConnectionId,
        probe: u64,
    },
    /// Let go of the mouse and keyboard and stop.
    StopInput,
    /// Watch this computer's clipboard for copies.
    StartClipboard,
    /// Stop watching the clipboard.
    StopClipboard,
    /// Hold the code the user typed for the computer at the other end against the one that computer shows.
    CheckCode {
        connection: ConnectionId,
        code: PairingCode,
    },
    /// Let one code typed on the computer at the other end be held against the one this computer shows.
    ExpectCode(ConnectionId),
    /// Send a local copy, or its size if too big, over a standing connection.
    SendClipboard {
        connection: ConnectionId,
        copied: Copied,
    },
    /// Tell the transport which messages and clipboards the pairing allows.
    SetPairing {
        connection: ConnectionId,
        pairing: Pairing,
    },
    /// Put what a trusted computer copied onto this computer's clipboard.
    WriteClipboard(Contents),
    /// Capture the pointer when it crosses one of these edges of this computer's screen. Replaces the ones before.
    WatchEdges(Vec<Edge>),
    /// Say `message` to the computer at the other end of a connection.
    Send {
        connection: ConnectionId,
        message: Message,
    },
    /// Give the captured pointer and keyboard back to this computer.
    ReleaseCapture,
    /// Give the captured pointer and keyboard back to this computer, the cursor coming back in at its `edge`, `along`
    /// it.
    ReleaseCaptureTo {
        edge: Edge,
        along: Along,
    },
    /// The core runs and the pointer is still sent: hold the capture for another `KEEP_FOR`.
    KeepCapture,
    /// Whether to be told when this computer's own mouse or keyboard is used: while another computer's input is put in.
    WatchOwnInput(bool),
    /// Put the cursor where the pointer comes in from the computer in control: at this computer's `edge`, `along` it.
    Enter {
        edge: Edge,
        along: Along,
    },
    /// Put the input of the computer in control into this computer.
    Emulate(Input),
    /// Cancel any open gesture and release every key and button still down.
    ReleaseEmulated,
    /// Read the places kept at an earlier start.
    RecallPlaces,
    /// Keep the places and their desks as they are now, for the next start.
    KeepPlaces(KeptPlaces),
    /// Take commands from a terminal.
    StartCommands,
    /// Take no more commands.
    StopCommands,
    /// Answer a command from a terminal.
    Answer {
        command: CommandId,
        answer: Answer,
    },
    /// Read the hosts of the user's SSH config.
    ReadSshHosts,
    /// Ask the Burrow at `host`, over SSH, for its key.
    FetchRemoteKey(Host),
    /// Ask the Burrow at `host`, over SSH, to trust this computer's `key`, as `Remote::introduce` says.
    Introduce {
        host: Host,
        key: ComputerKey,
        at: Option<Cell>,
        replace: bool,
    },
}
