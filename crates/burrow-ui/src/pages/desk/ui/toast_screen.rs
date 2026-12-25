use std::time::Duration;

use burrow_app::Snapshot;
use saseon::IconName;
use saseon::notification::Notification;
use saseon::{Context, IntoElement, Render, SharedString, Task, Window, div, prelude::*};

use crate::pages::desk::api;

/// How long a toast stays, as in the draft: a short answer, gone before the next thing the user does.
const TOAST_SHOWN_FOR: Duration = Duration::from_millis(2600);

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

/// The draft's toast for `news`: an icon, its parts split by lines, and a sentence for a screen reader.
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

/// The toast over the window. It draws the last snapshot's toast, and the answers the desk gives to a press itself;
/// whichever came last stays for `TOAST_SHOWN_FOR`. The window places it, so it floats over whichever page is open.
pub(crate) struct ToastScreen {
    shown: Option<ToastNews>,
    /// The number of the newest toast the core presented, so that a toast that timed out does not come back with the
    /// next snapshot.
    last_number: Option<u64>,
    /// Takes the toast away when its time is up. Replacing or dropping it cancels the wait.
    hiding: Option<Task<()>>,
}

impl ToastScreen {
    pub(crate) fn new() -> Self {
        Self {
            shown: None,
            last_number: None,
            hiding: None,
        }
    }

    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        let Some(latest) = api::toast_state(snapshot) else {
            // As for the notice: a core with no toast has given none yet, and counts from one.
            self.last_number = None;
            return;
        };
        if self.last_number == Some(latest.number) {
            return;
        }
        self.last_number = Some(latest.number);
        self.say(latest.news, cx);
    }

    /// Shows `news` now, in place of any toast on show.
    pub(crate) fn say(&mut self, news: ToastNews, cx: &mut Context<Self>) {
        self.shown = Some(news);
        self.hiding = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TOAST_SHOWN_FOR).await;
            // The screen may be gone by now, and then nothing is left to hide.
            this.update(cx, |toast, cx| {
                toast.shown = None;
                toast.hiding = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn shown(&self) -> Option<&ToastNews> {
        self.shown.as_ref()
    }
}

impl Render for ToastScreen {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        // With no toast the box has no size, so nothing under it is covered.
        div().children(self.shown.clone().map(toast))
    }
}
