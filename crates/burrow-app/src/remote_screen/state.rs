use std::net::SocketAddr;
use std::time::Duration;

use burrow_domain::{
    Button, Computer, ComputerId, KeyCode, RemoteDesktopStatus, ScreenSize, Timestamp,
};

use crate::port::remote_screen::{End, Picture, Pointer, SignIn};
use crate::snapshot::{CertificateThere, ComputerStatus, Reach, RemoteDesktopThere};

/// Where Windows takes Remote Desktop connections.
const PORT: u16 = 3389;

/// What the desk knows of the computer whose screen this is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct There {
    /// None while it is not connected and paired, or its Remote Desktop is not on.
    pub(super) address: Option<SocketAddr>,
    pub(super) certificate: CertificateThere,
    pub(super) round_trip: Option<Duration>,
}

impl There {
    /// Before the desk said anything.
    pub(super) const UNKNOWN: Self = Self {
        address: None,
        certificate: CertificateThere::NotAsked,
        round_trip: None,
    };

    /// What `desk` says of `computer`, connected nearby or over Tailscale.
    pub fn of(desk: &crate::Snapshot, computer: &ComputerId) -> Self {
        let nearby = desk.desk.iter().find(|on_desk| {
            &on_desk.computer.id == computer && on_desk.status == ComputerStatus::Connected
        });
        let linked = || {
            let mut elsewhere = desk.elsewhere.iter();
            let far = elsewhere.find(|far| &far.computer.id == computer)?;
            match far.reach {
                Reach::Tailscale { round_trip } => Some(round_trip),
                Reach::Nearby | Reach::Silent | Reach::OutOfReach | Reach::NoWay => None,
            }
        };
        let measured = nearby.map(|on_desk| on_desk.round_trips.last().copied());
        let Some(round_trip) = measured.or_else(linked) else {
            return Self::UNKNOWN;
        };
        desk.connections
            .iter()
            .find(|connection| {
                computer.is_fingerprint(connection.peer.fingerprint)
                    && connection.remote_desktop
                        == RemoteDesktopThere::Said(RemoteDesktopStatus::On)
            })
            .map_or(Self::UNKNOWN, |connection| Self {
                address: Some(SocketAddr::new(connection.address.ip(), PORT)),
                certificate: connection.remote_desktop_certificate,
                round_trip,
            })
    }
}

/// What the window knows. It changes only in `update`.
pub struct State {
    pub(super) computer: Computer,
    pub(super) room: ScreenSize,
    pub(super) there: There,
    /// The desk was asked for the certificate and has not said that it asks.
    pub(super) asked: bool,
    pub(super) phase: Phase,
    pub(super) typing: bool,
    pub(super) down: Vec<Down>,
}

pub(super) enum Phase {
    /// The user is asked who signs in, and told why when it was tried before.
    Asking {
        trouble: Option<Trouble>,
    },
    /// The user said who signs in, and the certificate has not come.
    Waiting {
        sign_in: SignIn,
        until: Timestamp,
    },
    Connecting,
    /// Signed in. There is no picture until the other computer has drawn one.
    Open {
        picture: Option<Picture>,
        pointer: Pointer,
    },
    /// The window is closed, and so is the screen.
    Closed,
}

/// A key or a button that is down there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Down {
    Key(KeyCode),
    Button(Button),
}

impl State {
    /// A window with `room` for the screen of `computer`.
    pub fn new(computer: Computer, room: ScreenSize) -> Self {
        Self {
            computer,
            room,
            there: There::UNKNOWN,
            asked: false,
            phase: Phase::Asking { trouble: None },
            typing: false,
            down: Vec::new(),
        }
    }

    /// When to wake the loop if nothing happens before.
    pub fn wake_at(&self) -> Option<Timestamp> {
        match self.phase {
            Phase::Waiting { until, .. } => Some(until),
            _ => None,
        }
    }

    pub fn is_closed(&self) -> bool {
        matches!(self.phase, Phase::Closed)
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            computer: self.computer.clone(),
            is_reachable: self.there.address.is_some(),
            round_trip: self.there.round_trip,
            stage: match &self.phase {
                Phase::Asking { trouble } => Stage::SignIn {
                    trouble: trouble.clone(),
                },
                Phase::Open {
                    picture: Some(picture),
                    pointer,
                } => Stage::Shown {
                    picture: picture.clone(),
                    pointer: pointer.clone(),
                },
                Phase::Waiting { .. }
                | Phase::Connecting
                | Phase::Open { picture: None, .. }
                | Phase::Closed => Stage::SigningIn,
            },
            typing: self.typing,
        }
    }
}

/// What the window shows, as plain values.
#[derive(Clone, PartialEq, Debug)]
pub struct Snapshot {
    pub computer: Computer,
    /// Whether its Burrow is connected. The screen may go on without it, and may not be there with it.
    pub is_reachable: bool,
    /// The last one measured, while it is connected.
    pub round_trip: Option<Duration>,
    pub stage: Stage,
    /// Whether the keyboard types on the screen. It does not any more once the user pressed the keys that give it back.
    pub typing: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Stage {
    /// Nobody is signed in, so the window asks who does. `trouble` says how it ended when it was tried before.
    SignIn {
        trouble: Option<Trouble>,
    },
    SigningIn,
    Shown {
        picture: Picture,
        pointer: Pointer,
    },
}

/// Why there is no screen.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Trouble {
    /// The two computers are not connected, or Remote Desktop is not on there any more, so nobody says how to know it.
    NotConnected,
    /// The other computer is there and does not say what its Remote Desktop shows.
    NoCertificate,
    Ended(End),
}
