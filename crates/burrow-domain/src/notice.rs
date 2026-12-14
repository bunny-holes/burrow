use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::computer::Computer;
use crate::time::Timestamp;

/// News from outside that Burrow announces. Control moving and what the user did on this computer are never news.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum NoticeKind {
    FoundNearby,
    /// A computer on the desk connected.
    Connected,
    /// A computer on the desk that was connected dropped off.
    Disconnected,
    /// A computer on the desk copied more than the limit, so its clipboard did not come over.
    ClipboardTooBig,
    /// A computer that placed this one on its desk asks this one's user to place it too, with the code it shows.
    PairingAsked,
    /// A computer on the desk ended the pairing, so it is off the desk here too.
    PairingEnded,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Notice {
    pub kind: NoticeKind,
    /// The computer it is about.
    pub computer: Computer,
}

/// Whether Burrow's window has the OS focus. Only the window knows, so it says so in a message.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum WindowFocus {
    Active,
    /// Another app is in front, or the window is minimised or only in the tray.
    #[default]
    Inactive,
}

/// Where a notice shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Delivery {
    /// At the top right of the window's panel.
    InWindow,
    /// As an OS notification.
    Os,
}

impl WindowFocus {
    /// A notice shows in the window only while the window is active. Whether a window is covered cannot be known on
    /// Windows, X11 or older Wayland, so it is not asked.
    pub fn delivery(self) -> Delivery {
        match self {
            Self::Active => Delivery::InWindow,
            Self::Inactive => Delivery::Os,
        }
    }
}

/// How long after starting Burrow stays quiet. Every computer nearby answers and connects at once when Burrow starts,
/// and announcing each would greet every login with a burst of notifications; it all happens without a word.
pub const STARTUP_QUIET: Duration = Duration::from_secs(5);

/// Whether something that happens at `now` is part of the burst that follows starting at `started`.
pub fn is_startup_burst(started: Timestamp, now: Timestamp) -> bool {
    now.since(started) < STARTUP_QUIET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notice_shows_in_the_window_only_while_it_is_active() {
        assert_eq!(WindowFocus::Active.delivery(), Delivery::InWindow);
        assert_eq!(WindowFocus::Inactive.delivery(), Delivery::Os);
    }

    #[test]
    fn the_first_seconds_after_starting_are_quiet() {
        let started = Timestamp::from_start(Duration::from_secs(10));
        let at = |secs| Timestamp::from_start(Duration::from_secs(secs));
        assert!(is_startup_burst(started, at(10)));
        assert!(is_startup_burst(started, at(14)));
        assert!(!is_startup_burst(started, at(15)));
    }
}
