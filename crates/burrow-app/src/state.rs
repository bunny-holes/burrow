use burrow_domain::{Computer, Desk, Fingerprint, Placed, Shelf, Timestamp, WindowFocus};

use crate::connections::Connections;
use crate::dialing::Dialing;
use crate::snapshot::{
    ComputerStatus, DeskJoin, DiscoveryStatus, ListeningStatus, OnDesk, Snapshot, WindowNotice,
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
    pub(crate) notices_shown: u64,
    pub(crate) discovery: DiscoveryStatus,
    pub(crate) listening: ListeningStatus,
    pub(crate) connections: Connections,
    pub(crate) dialing: Dialing,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Phase {
    NotStarted,
    Running { since: Timestamp },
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
            notices_shown: 0,
            discovery: DiscoveryStatus::Off,
            listening: ListeningStatus::Off,
            connections: Connections::new(),
            dialing: Dialing::new(),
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
            joins: self.desk_joins(&desk),
            desk,
            shelf: self.shelf.computers(&self.desk),
            notice: self.notice.clone(),
            discovery: self.discovery.clone(),
            listening: self.listening.clone(),
            connections: self.connections.snapshot(),
            key_exchange: self.connections.weakest_key_exchange(),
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
            .map(|join| DeskJoin {
                join,
                live: reachable(join.from()) && reachable(join.to()),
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
        }
    }

    pub fn has_quit(&self) -> bool {
        self.phase == Phase::Quit
    }
}
