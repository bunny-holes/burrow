use burrow_domain::{Computer, Desk, Shelf, Timestamp, WindowFocus};

use crate::snapshot::{DiscoveryStatus, Snapshot, WindowNotice};

/// Everything the core knows. Only `update` changes it.
pub struct State {
    pub(crate) this_computer: Computer,
    pub(crate) phase: Phase,
    pub(crate) desk: Desk,
    pub(crate) shelf: Shelf,
    pub(crate) window: WindowFocus,
    pub(crate) notice: Option<WindowNotice>,
    pub(crate) notices_shown: u64,
    pub(crate) discovery: DiscoveryStatus,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Phase {
    NotStarted,
    Running { since: Timestamp },
    Quit,
}

impl State {
    pub fn new(this_computer: Computer) -> Self {
        Self {
            desk: Desk::new(this_computer.clone()),
            shelf: Shelf::new(this_computer.id.clone()),
            this_computer,
            phase: Phase::NotStarted,
            window: WindowFocus::default(),
            notice: None,
            notices_shown: 0,
            discovery: DiscoveryStatus::Off,
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            this_computer: self.this_computer.clone(),
            desk: self.desk.placed().to_vec(),
            shelf: self.shelf.computers().to_vec(),
            notice: self.notice.clone(),
            discovery: self.discovery.clone(),
        }
    }

    pub fn has_quit(&self) -> bool {
        self.phase == Phase::Quit
    }
}
