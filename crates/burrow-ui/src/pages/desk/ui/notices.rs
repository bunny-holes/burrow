//! News from outside, told over the window's top right as saseon's notifications, whichever page is open.

use burrow_app::Snapshot;
use burrow_domain::NoticeKind;
use saseon::notification::Notification;
use saseon::{Context, EventEmitter, IconName, SharedString, Window, WindowExt as _};

use crate::pages::desk::api;

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct NoticeState {
    /// The same news again has a new number, so it can be told from the one already shown.
    pub(crate) number: u64,
    /// The computer's name, or how many there are.
    pub(crate) who: SharedString,
    /// Whether it is about more than one.
    pub(crate) several: bool,
    pub(crate) kind: NoticeKind,
}

/// Asks the window to open the Desk page with the keyboard focus on the shelf, where the news waits.
pub(crate) struct ShowShelf;

/// Asks the window to open the Desk page, where the computer a notice is about stands on the board.
pub(crate) struct ShowDesk;

/// The notices of the desk window. It shows the last snapshot's notice and holds no rule: that the notice shows in the
/// window at all was decided by the core. How long it stays, and that the pointer and the focus hold it, is saseon's.
/// Where a pressed notice's news is, is the window's to open, so it says so through [`ShowShelf`] and [`ShowDesk`].
pub(crate) struct Notices {
    /// One that came since the window was drawn.
    waiting: Option<NoticeState>,
    /// The number of the newest notice shown, so that one that has gone does not come back with the next snapshot.
    last_number: Option<u64>,
}

impl EventEmitter<ShowShelf> for Notices {}
impl EventEmitter<ShowDesk> for Notices {}

impl Notices {
    pub(crate) fn new() -> Self {
        Self {
            waiting: None,
            last_number: None,
        }
    }

    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        let Some(latest) = api::notice_state(snapshot) else {
            // A core that gave a notice always shows its last one, so this is another core, which counts from one again.
            self.last_number = None;
            return;
        };
        if self.last_number == Some(latest.number) {
            return;
        }
        self.last_number = Some(latest.number);
        self.waiting = Some(latest);
        cx.notify();
    }

    /// Puts the notice that waits over the window, in place of the one before it. The window's root calls it once each
    /// frame is drawn.
    pub(crate) fn put(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.waiting.take() else {
            return;
        };
        let notices = cx.weak_entity();
        let note = notice(&state).id::<Notices>().on_click(move |_, _, cx| {
            // The window may be closing, and then there is nowhere to go.
            notices.update(cx, |_, cx| pressed(state.kind, cx)).ok();
        });
        window.push_notification(note, cx);
    }
}

/// Goes where the news is: the shelf for a computer that waits there, the desk for the others.
fn pressed(kind: NoticeKind, cx: &mut Context<Notices>) {
    match kind {
        NoticeKind::FoundNearby | NoticeKind::PairingEnded => cx.emit(ShowShelf),
        NoticeKind::Connected
        | NoticeKind::Disconnected
        | NoticeKind::ClipboardTooBig
        | NoticeKind::PairingAsked => cx.emit(ShowDesk),
    }
}

/// The notice as saseon draws it: who it is about over what happened.
pub(crate) fn notice(state: &NoticeState) -> Notification {
    let NoticeState {
        who, several, kind, ..
    } = state;
    Notification::new()
        .icon(symbol(*kind))
        .title(who.clone())
        .message(line(*kind))
        .accessibility_label(say(*kind, who, *several))
}

fn symbol(kind: NoticeKind) -> IconName {
    match kind {
        NoticeKind::FoundNearby => IconName::Spark,
        NoticeKind::Connected | NoticeKind::PairingAsked => IconName::Link,
        NoticeKind::ClipboardTooBig => IconName::Clipboard,
        NoticeKind::Disconnected | NoticeKind::PairingEnded => IconName::Off,
    }
}

fn line(kind: NoticeKind) -> &'static str {
    match kind {
        NoticeKind::FoundNearby => "Found nearby · on the shelf",
        NoticeKind::Connected => "Connected",
        NoticeKind::Disconnected => "Disconnected",
        NoticeKind::ClipboardTooBig => "Clipboard too big to share",
        NoticeKind::PairingAsked => "Asks to pair",
        NoticeKind::PairingEnded => "Ended the pairing · on the shelf",
    }
}

/// The news as a sentence, for a screen reader.
fn say(kind: NoticeKind, who: &str, several: bool) -> String {
    match kind {
        NoticeKind::FoundNearby if several => {
            format!("{who} found nearby. They wait on the shelf below the board.")
        }
        NoticeKind::FoundNearby => {
            format!("{who} found nearby. It waits on the shelf below the board.")
        }
        NoticeKind::Connected => format!("{who} connected."),
        NoticeKind::Disconnected => format!("{who} disconnected."),
        NoticeKind::ClipboardTooBig => format!(
            "{who} copied something too big to share. Pasting here gives the last thing that came over."
        ),
        NoticeKind::PairingAsked => format!("{who} asks to pair."),
        NoticeKind::PairingEnded => format!(
            "{who} ended the pairing, so it is off the desk here too. It waits on the shelf below the board."
        ),
    }
}
