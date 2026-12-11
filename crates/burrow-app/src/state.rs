use std::time::Duration;

use burrow_domain::{
    Cell, Computer, Desk, Edge, Fingerprint, Join, Placed, Shelf, Timestamp, WindowFocus,
};

use crate::connections::Connections;
use crate::dialing::Dialing;
use crate::snapshot::{
    ComputerStatus, DeskJoin, DiscoveryStatus, LastClipboard, ListeningStatus, OnDesk, Sharing,
    Snapshot, WindowNotice,
};

/// Everything the core knows. Only `update` changes it.
pub struct State {
    pub(crate) this_computer: Computer,
    pub(crate) this_fingerprint: Fingerprint,
    pub(crate) phase: Phase,
    pub(crate) desk: Desk,
    pub(crate) shelf: Shelf,
    pub(crate) window: WindowFocus,
    pub(crate) notice: Option<WindowNotice>,
    pub(crate) last_clipboard: Option<LastClipboard>,
    pub(crate) notices_shown: u64,
    pub(crate) discovery: DiscoveryStatus,
    pub(crate) listening: ListeningStatus,
    pub(crate) connections: Connections,
    pub(crate) dialing: Dialing,
    pub(crate) control: Control,
    /// How many inputs were sent, or put in, since `control` last changed. Only for the log.
    pub(crate) inputs: u64,
    /// Which edges are watched now, in the order of `Edge::ALL`.
    pub(crate) watched: [bool; Edge::ALL.len()],
}

/// Who holds the mouse and keyboard the user is touching, and where the pointer is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Control {
    /// The pointer is on this computer and this computer is in control of itself.
    Here,
    /// This computer is in control and the pointer is on `to`. This computer's capture holds the mouse and keyboard.
    Sending { to: Fingerprint },
    /// `from` is in control and the pointer is on this computer. Its input is put in.
    Receiving { from: Fingerprint },
}

impl Control {
    /// The other computer this control is with, if any.
    pub(crate) fn peer(self) -> Option<Fingerprint> {
        match self {
            Self::Here => None,
            Self::Sending { to: other } | Self::Receiving { from: other } => Some(other),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Phase {
    NotStarted,
    /// Sharing since the last start, at launch or by the user.
    Sharing {
        since: Timestamp,
    },
    /// The user stopped sharing. The app runs on: the desk can still be changed.
    Stopped,
    Quit,
}

impl State {
    pub fn new(this_computer: Computer, this_fingerprint: Fingerprint) -> Self {
        Self {
            desk: Desk::new(this_computer.clone()),
            shelf: Shelf::new(this_computer.id.clone()),
            this_computer,
            this_fingerprint,
            phase: Phase::NotStarted,
            window: WindowFocus::default(),
            notice: None,
            last_clipboard: None,
            notices_shown: 0,
            discovery: DiscoveryStatus::Off,
            listening: ListeningStatus::Off,
            connections: Connections::new(),
            dialing: Dialing::new(),
            control: Control::Here,
            inputs: 0,
            watched: [false; Edge::ALL.len()],
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let desk: Vec<OnDesk> = self
            .desk
            .placed()
            .iter()
            .map(|placed| self.on_desk(placed))
            .collect();
        Snapshot {
            this_computer: self.this_computer.clone(),
            this_fingerprint: self.this_fingerprint,
            sharing: self.sharing(),
            joins: self.desk_joins(&desk),
            desk,
            shelf: self.shelf.computers(&self.desk),
            notice: self.notice.clone(),
            last_clipboard: self.last_clipboard.clone(),
            discovery: self.discovery.clone(),
            listening: self.listening.clone(),
            connections: self.connections.snapshot(),
            key_exchange: self.connections.weakest_key_exchange(),
        }
    }

    fn sharing(&self) -> Sharing {
        match self.phase {
            Phase::Sharing { .. } => Sharing::On,
            Phase::NotStarted | Phase::Stopped | Phase::Quit => Sharing::Stopped,
        }
    }

    fn desk_joins(&self, desk: &[OnDesk]) -> Vec<DeskJoin> {
        let reachable = |cell| {
            desk.iter()
                .find(|on_desk| on_desk.cell == cell)
                .is_some_and(|on_desk| on_desk.status != ComputerStatus::Offline)
        };
        self.desk
            .joins()
            .into_iter()
            .map(|join| {
                let live = reachable(join.from()) && reachable(join.to());
                DeskJoin {
                    join,
                    live,
                    round_trip: if live {
                        far_round_trip(join, desk)
                    } else {
                        None
                    },
                }
            })
            .collect()
    }

    fn on_desk(&self, placed: &Placed) -> OnDesk {
        let id = &placed.computer.id;
        let status = if *id == self.this_computer.id {
            ComputerStatus::ThisComputer
        } else if self.connections.is_connected_to(id) {
            ComputerStatus::Connected
        } else {
            ComputerStatus::Offline
        };
        OnDesk {
            computer: placed.computer.clone(),
            cell: placed.cell,
            status,
            round_trips: self.connections.round_trips_to(id),
        }
    }

    /// Only a placed computer with this proved fingerprint is trusted with input or clipboard data.
    pub(crate) fn computer_on_desk(&self, fingerprint: Fingerprint) -> Option<&Computer> {
        self.desk
            .placed()
            .iter()
            .map(|placed| &placed.computer)
            .find(|computer| computer.id.is_fingerprint(fingerprint))
    }

    pub fn has_quit(&self) -> bool {
        self.phase == Phase::Quit
    }
}

/// The last round trip to the end of `join` that is not this computer: the one it runs to when it runs from this
/// computer (the draft's `findLinks`), and the one it runs from otherwise.
fn far_round_trip(join: Join, desk: &[OnDesk]) -> Option<Duration> {
    let on_desk = |cell: Cell| desk.iter().find(|on_desk| on_desk.cell == cell);
    let from_this_computer =
        on_desk(join.from()).is_some_and(|from| from.status == ComputerStatus::ThisComputer);
    let far = if from_this_computer {
        join.to()
    } else {
        join.from()
    };
    on_desk(far)?.round_trips.last().copied()
}
