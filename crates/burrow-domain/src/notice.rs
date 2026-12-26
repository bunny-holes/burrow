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

/// How long news that a computer came is held: the others that come with it are told with it.
const COMING_HELD_FOR: Duration = Duration::from_secs(3);

/// How long news that a computer dropped off is held. One whose Burrow only starts again, as after an update, is back by
/// then.
const GOING_HELD_FOR: Duration = Duration::from_secs(10);

impl NoticeKind {
    /// How long the news is held before it is told; `None` when somebody did it on purpose, which is told at once.
    ///
    /// Computers come and go by themselves, often several at once or one for a moment only. Held, the first are one
    /// notice and the second is none (#157).
    pub fn held_for(self) -> Option<Duration> {
        match self {
            Self::FoundNearby | Self::Connected => Some(COMING_HELD_FOR),
            Self::Disconnected => Some(GOING_HELD_FOR),
            Self::ClipboardTooBig | Self::PairingAsked | Self::PairingEnded => None,
        }
    }

    /// Whether this news takes back `before`, about the same computer, so that somebody who heard neither missed nothing.
    pub fn takes_back(self, before: Self) -> bool {
        matches!(
            (before, self),
            (Self::Connected, Self::Disconnected) | (Self::Disconnected, Self::Connected)
        )
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Notice {
    pub kind: NoticeKind,
    /// The computer it is about; the first of them when it is about several.
    pub computer: Computer,
    /// How many more it is about: what several computers did at once is one notice.
    pub others: usize,
}

impl Notice {
    /// News of one computer.
    pub fn of(kind: NoticeKind, computer: Computer) -> Self {
        Self {
            kind,
            computer,
            others: 0,
        }
    }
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

/// How long after an OS notification that a computer asks to pair before another such notification goes out (#188).
/// The question still shows in the window; only the OS notification pauses, so an unpaired computer cannot flood it by
/// asking and taking it back in a loop.
pub const PAIRING_ASK_PAUSE: Duration = Duration::from_secs(10);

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
    fn only_what_happens_by_itself_is_held() {
        for kind in [
            NoticeKind::FoundNearby,
            NoticeKind::Connected,
            NoticeKind::Disconnected,
        ] {
            assert!(kind.held_for().is_some(), "{kind:?}");
        }
        for kind in [
            NoticeKind::ClipboardTooBig,
            NoticeKind::PairingAsked,
            NoticeKind::PairingEnded,
        ] {
            assert_eq!(kind.held_for(), None, "{kind:?}");
        }
    }

    #[test]
    fn coming_back_takes_back_dropping_off_and_the_other_way_round() {
        assert!(NoticeKind::Connected.takes_back(NoticeKind::Disconnected));
        assert!(NoticeKind::Disconnected.takes_back(NoticeKind::Connected));
        assert!(!NoticeKind::Connected.takes_back(NoticeKind::FoundNearby));
        assert!(!NoticeKind::Connected.takes_back(NoticeKind::Connected));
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
