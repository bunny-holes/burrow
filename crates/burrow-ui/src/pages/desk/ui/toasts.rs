//! The short answers to what the user just did, at the window's bottom as saseon's notifications.

use saseon::notification::Notification;
use saseon::{Anchor, App, IconName, SharedString, Window, WindowExt as _};

/// What a toast answers.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum ToastNews {
    /// The computer the user placed would not place this one, so its card went back to the shelf.
    Declined { name: SharedString },
    /// The user pressed a card the other computer arranges: only that one moves it.
    Arranged { on: SharedString },
    /// Anything else the core said: its icon, a few short parts, and the sentence a screen reader reads.
    Said {
        icon: IconName,
        say: SharedString,
        parts: Vec<SharedString>,
    },
}

/// The toast for `news`: an icon, its parts split by lines, and a sentence for a screen reader.
pub(crate) fn toast(news: ToastNews) -> Notification {
    let (icon, say, parts) = match news {
        ToastNews::Declined { name } => (
            IconName::Close,
            SharedString::from(format!("{name} declined.")),
            vec![name, "declined".into()],
        ),
        ToastNews::Arranged { on } => (
            IconName::Layout,
            format!("This card is arranged on {on}, so only {on} moves it.").into(),
            vec![format!("Arranged on {on}").into()],
        ),
        ToastNews::Said { icon, say, parts } => (icon, say, parts),
    };
    parts.into_iter().fold(
        Notification::new().icon(icon).accessibility_label(say),
        Notification::part,
    )
}

/// A toast the core presented, numbered so that the same news again starts it over.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct ToastState {
    pub(crate) number: u64,
    pub(crate) news: ToastNews,
}

/// The toasts of the desk window: the last snapshot's, and the answers the desk gives to a press itself. Whichever came
/// last takes the place of the one before it.
#[derive(Default)]
pub(super) struct Toasts {
    /// One that came since the window was drawn.
    waiting: Option<ToastNews>,
    /// The number of the newest toast the core presented, so that one that has gone does not come back with the next
    /// snapshot.
    last_number: Option<u64>,
    /// What was said last, for a test to read.
    #[cfg(test)]
    pub(super) said: Option<ToastNews>,
}

impl Toasts {
    pub(super) fn show(&mut self, latest: Option<ToastState>) {
        let Some(latest) = latest else {
            // As for the notice: a core with no toast has given none yet, and counts from one.
            self.last_number = None;
            return;
        };
        if self.last_number != Some(latest.number) {
            self.last_number = Some(latest.number);
            self.say(latest.news);
        }
    }

    pub(super) fn say(&mut self, news: ToastNews) {
        #[cfg(test)]
        {
            self.said = Some(news.clone());
        }
        self.waiting = Some(news);
    }

    /// Puts the toast that waits over the window.
    pub(super) fn put(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(news) = self.waiting.take() {
            let toast = toast(news)
                .id::<ToastNews>()
                .placement(Anchor::BottomCenter);
            window.push_notification(toast, cx);
        }
    }
}
