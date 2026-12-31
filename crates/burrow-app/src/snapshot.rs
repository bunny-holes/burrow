use std::net::SocketAddr;
use std::time::Duration;

use burrow_domain::{
    Arranger, Cell, CertificateDigest, Computer, ComputerKey, ComputerName, Fingerprint, Join,
    Mark, Notice, OnShelf, PairingCode, PlaceId, PlaceName, PortNumber, RemoteDesktopStatus,
    Tailscale, Whereabouts,
};
use serde::{Deserialize, Serialize};

use crate::port::commands::{Refusal, Trusted};
use crate::port::discovery;
use crate::port::remote::Host;
use crate::port::transport::{self, KeyExchange, Peer};
pub use burrow_domain::InputStatus;

/// What the screen shows, as plain values. Handed over only when it changed.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub this_computer: Computer,
    /// This computer's fingerprint, for the user to read out when a computer is first trusted.
    pub this_fingerprint: Fingerprint,
    /// The run button controls sharing. An update keeps it stopped if the user stopped it.
    pub sharing: Sharing,
    pub automatic_updates: AutomaticUpdates,
    /// Where this computer is, by the network it is on. Only at a place does it share.
    pub whereabouts: Whereabouts,
    /// The places the user named, in the order they were made.
    pub places: Vec<NamedPlace>,
    /// The mark to offer for one more place.
    pub suggested_mark: Mark,
    /// How the Tailscale on this computer is, over which computers of other places are reached. None until it was told,
    /// and for good on a system that does not say.
    pub tailscale: Option<Tailscale>,
    /// The paired computers that are not on the desk in sight, in the order of their places, and last those of it that
    /// are linked from somewhere else.
    pub elsewhere: Vec<Far>,
    /// The computers on the desk in sight, this computer among them, and whether each can be reached. It is the desk of
    /// the place this computer is at, or was at until its network changed; outside, this computer is alone on it.
    pub desk: Vec<OnDesk>,
    /// The computers on the desk that are side by side, in the desk's order.
    pub joins: Vec<DeskJoin>,
    /// The computers heard nearby, in the order they were first heard, and what the user made of each.
    pub shelf: Vec<OnShelf>,
    /// The last notice for the window, if any. The window decides how long it stays.
    pub notice: Option<WindowNotice>,
    /// The last toast, which answers what the user did. The window decides how long it stays.
    pub toast: Option<WindowToast>,
    /// A computer that placed this one asks the user to place it too, the first of any that ask.
    pub pairing: Option<PairingAsk>,
    /// The key the user pasted, which waits for their yes before it is trusted.
    pub trusting: Option<TrustAsk>,
    /// The host a pairing over SSH runs with, while it runs.
    pub pairing_over_ssh: Option<Host>,
    /// The last clipboard that crossed between computers, shown in the debug window without its contents.
    pub last_clipboard: Option<LastClipboard>,
    pub discovery: DiscoveryStatus,
    /// Where this computer listens for connections.
    pub listening: ListeningStatus,
    /// The connections that stand, in the order they stood: first those nearby, one to each computer, and then those over
    /// Tailscale.
    pub connections: Vec<Connection>,
    /// How the connections that stand agreed their keys. One that fell back to classic makes it `Classic`, so the
    /// fall is seen (`PLAN.md` §1). `None` while no connection stands.
    pub key_exchange: Option<KeyExchange>,
    /// Whether the OS lets Burrow use the mouse and keyboard.
    pub input: InputStatus,
    /// Whether other computers can use the lock screen here, as Burrow's service on Windows was installed. None on
    /// another system, where nobody chose.
    pub secure_desktop: Option<SecureDesktop>,
    /// Whether to say that `AirDrop` slows the connection: it lets nearby devices find this computer, and a connection
    /// that stands goes over Wi-Fi.
    pub airdrop_notice: bool,
    /// Whose mouse and keyboard drive which computer.
    pub in_control: InControl,
}

impl Snapshot {
    /// What still holds of it once the core that gave it is gone: this computer, its places, and the desk as it was
    /// arranged. Which network this computer is on is not known, nobody is connected, nothing is heard and nobody is asked
    /// anything, until the next core gives its own.
    #[must_use]
    pub fn without_core(self) -> Self {
        Self {
            sharing: Sharing::Stopped,
            whereabouts: Whereabouts::Between {
                last: self.whereabouts.place(),
            },
            elsewhere: self.elsewhere.into_iter().map(Far::out_of_reach).collect(),
            joins: self
                .joins
                .into_iter()
                .map(|joined| DeskJoin {
                    live: false,
                    round_trip: None,
                    ..joined
                })
                .collect(),
            desk: self.desk.into_iter().map(OnDesk::out_of_reach).collect(),
            shelf: Vec::new(),
            notice: None,
            toast: None,
            pairing: None,
            trusting: None,
            pairing_over_ssh: None,
            discovery: DiscoveryStatus::Off,
            listening: ListeningStatus::Off,
            connections: Vec::new(),
            key_exchange: None,
            input: InputStatus::Checking,
            airdrop_notice: false,
            in_control: InControl::Here,
            ..self
        }
    }
}

/// Whether other computers can use what Windows shows on its secure desktop: the lock screen, the sign-in screen and
/// elevation prompts.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum SecureDesktop {
    Open,
    /// Left to whoever is at the computer.
    Shut,
}

/// A place as the screen lists it.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct NamedPlace {
    pub id: PlaceId,
    pub name: PlaceName,
    pub mark: Mark,
    /// How many networks open it.
    pub networks: usize,
    /// The other computers on its desk. One that waits for its code is not among them yet.
    pub computers: Vec<Computer>,
}

/// A paired computer that is not on the desk in sight, or is on it and somewhere else now.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Far {
    pub computer: Computer,
    /// The first place it stands at. None when it stands on no desk, since its place was forgotten.
    pub place: Option<PlaceId>,
    pub reach: Reach,
}

impl Far {
    fn out_of_reach(self) -> Self {
        Self {
            reach: Reach::OutOfReach,
            ..self
        }
    }
}

/// Whether a paired computer that is not on the desk in sight can be reached.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Reach {
    /// It is on this network too, and a connection to it stands: the user can put it on this desk from the shelf.
    Nearby,
    /// It is linked over Tailscale: Remote Desktop to it opens, and nothing is shared. With the last round trip, once it
    /// was measured.
    Tailscale { round_trip: Option<Duration> },
    /// There is a way to it over Tailscale, and it does not answer.
    Silent,
    /// There is a way to it over Tailscale, and this computer is not on that now: it is off here, or sharing is stopped.
    OutOfReach,
    /// It never said where it answers over Tailscale. It does once it is connected at one place with this computer, with
    /// Tailscale on both.
    NoWay,
}

/// Whose mouse and keyboard drive which computer, by the other computer's name.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum InControl {
    /// Each computer has its own.
    Here,
    /// This computer's mouse and keyboard drive the computer named `to`.
    Sending { to: String },
    /// The computer named `from` drives this one.
    Receiving { from: String },
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct LastClipboard {
    pub from: Computer,
    pub size: ClipboardSize,
}

/// What crossed the connection and its size in bytes, or that only the size did.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ClipboardSize {
    Text { bytes: u64 },
    Image { bytes: u64 },
    TooBig { bytes: u64 },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct AutomaticUpdates {
    pub enabled: bool,
    pub status: UpdateStatus,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum UpdateStatus {
    #[default]
    Unsupported,
    Ready,
    Failed,
    PermissionNeeded,
    Unreadable,
    NotSaved,
}

/// An update restarts with the user's sharing choice intact.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Sharing {
    On,
    /// Not listening, not told to computers nearby, and no connection stands.
    Stopped,
}

/// A computer on the desk as the screen shows it.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct OnDesk {
    pub computer: Computer,
    pub cell: Cell,
    /// Which of the two arranges where they stand: one that arranges itself cannot be moved here, only its pairing
    /// ended.
    pub arranger: Arranger,
    pub status: ComputerStatus,
    /// The round trips measured on its connection, oldest first, at most 40. Empty unless it is connected and measured.
    pub round_trips: Vec<Duration>,
    /// Where this desk and the other computer's disagree on where the two stand; none while they agree.
    pub disagreement: Option<Disagreement>,
    /// The host of the user's SSH config that has its name, through which it can be paired without the code.
    pub ssh_host: Option<Host>,
    /// Another computer on this desk with its name and system, and no connection now: maybe it under a key it had
    /// before. Pairing it over SSH takes that one's place, as the window says first.
    pub namesake: Option<Computer>,
}

impl OnDesk {
    fn out_of_reach(self) -> Self {
        Self {
            status: match self.status {
                ComputerStatus::ThisComputer => ComputerStatus::ThisComputer,
                ComputerStatus::Connected
                | ComputerStatus::Waiting(_)
                | ComputerStatus::Offline => ComputerStatus::Offline,
            },
            round_trips: Vec::new(),
            disagreement: None,
            ..self
        }
    }
}

/// How the desks of two paired computers disagree on where they stand. Neither puts a computer over another, so only
/// the person settles it: by taking the computer in the way off its desk, or by moving the pair on the computer that
/// arranges it.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Disagreement {
    /// It arranges the two and has this computer where, mirrored, `by` stands on this desk; so it stands elsewhere
    /// here, and moves to that cell once it is free.
    Here { by: Computer },
    /// This computer arranges the two, and on the other computer's desk `by` stands where this one belongs.
    There { by: ComputerName },
}

/// A join is live only when input can cross it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct DeskJoin {
    pub join: Join,
    pub live: bool,
    /// Only while live: the last round trip to the end that is not this computer, which is the one the join runs to
    /// when it runs from this computer and the one it runs from otherwise. None before it was measured.
    pub round_trip: Option<Duration>,
}

/// Whether a computer on the desk is this one, connected, waiting to be paired, or out of reach.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ComputerStatus {
    ThisComputer,
    /// A connection to it stands and it placed this computer too, so the two are paired. Being on the desk is what makes
    /// this computer trust it (`PLAN.md` §1).
    Connected,
    /// A connection to it stands, but it has not placed this computer yet: its user is asked to type this code there.
    Waiting(PairingCode),
    Offline,
}

/// A computer that placed this one on its desk asks the user to place it too, with the code it shows.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PairingAsk {
    /// Named as it named itself.
    pub computer: Computer,
    /// How many wrong codes were typed for it so far.
    pub wrong: u8,
    /// A computer on this desk with its name and system, and no connection now: maybe the same computer under a key it
    /// had before. Only the user can say it is; then the code replaces it.
    pub namesake: Option<Computer>,
}

/// A key the user pasted, before they say yes to trusting it.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct TrustAsk {
    pub key: ComputerKey,
    /// A computer on this desk with its name and system, and no connection now: trusting the key takes its place.
    pub namesake: Option<Computer>,
}

/// A toast for the window, numbered so that the same news again starts it over.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct WindowToast {
    pub number: u64,
    pub toast: Toast,
}

/// What a toast says: the answer to something the user did.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Toast {
    /// The computer the user placed will not place this one, so it went back to the shelf.
    Declined(Computer),
    /// This computer's key is on the clipboard.
    KeyCopied,
    /// What was pasted holds no key.
    NotAKey,
    /// A key the user gave is trusted, which did this.
    Trusted { computer: Computer, how: Trusted },
    /// Each of the two computers trusts the other now, after swapping keys over SSH.
    PairedOverSsh { computer: Computer, host: Host },
    /// This computer was asked to turn Remote Desktop on and it is still not on.
    RemoteDesktopNotOn(Computer),
    /// A key was not trusted, or a pairing over SSH did not end in both computers trusting each other.
    Refused(Refusal),
}

/// A notice for the window, numbered so that the same news again starts it over.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct WindowNotice {
    pub number: u64,
    pub notice: Notice,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum DiscoveryStatus {
    Off,
    Looking,
    /// It stopped and says why, so a blocked permission is shown rather than an empty shelf.
    Failed(discovery::Error),
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ListeningStatus {
    Off,
    On(PortNumber),
    /// It could not, and says why.
    Failed(transport::Error),
}

/// A connection as the screen shows it.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Connection {
    pub peer: Peer,
    pub address: SocketAddr,
    pub input: InputStatus,
    pub remote_desktop: RemoteDesktopThere,
    pub remote_desktop_certificate: CertificateThere,
}

/// Remote Desktop to the computer at the other end of a connection, as far as that computer said.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum RemoteDesktopThere {
    /// Nothing yet, or its system has none.
    NotSaid,
    Said(RemoteDesktopStatus),
    /// The user asked for it, and the answer has not come.
    TurningOn,
}

/// How to know Remote Desktop to the computer at the other end of a connection from another's: by the certificate that
/// its own Burrow says it shows. Asked for each time the user opens it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum CertificateThere {
    NotAsked,
    /// The answer has not come.
    Asked,
    /// None when that computer could not read it.
    Said(Option<CertificateDigest>),
}
