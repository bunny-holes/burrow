use burrow_domain::{Computer, Desk, Fingerprint, Shelf, Timestamp, WindowFocus};

use crate::connections::Connections;
use crate::dialing::Dialing;
use crate::snapshot::{DiscoveryStatus, ListeningStatus, Snapshot, WindowNotice};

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
        Snapshot {
            this_computer: self.this_computer.clone(),
            desk: self.desk.placed().to_vec(),
            shelf: self.shelf.computers(),
            notice: self.notice.clone(),
            discovery: self.discovery.clone(),
            listening: self.listening.clone(),
            connections: self.connections.snapshot(),
        }
    }

    pub fn has_quit(&self) -> bool {
        self.phase == Phase::Quit
    }
}
