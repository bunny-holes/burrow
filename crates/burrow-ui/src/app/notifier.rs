//! The `Presenter` and `Notifier` adapters: both go from the core thread to one GPUI foreground task through one channel.

use async_channel::{Receiver, Sender};
use burrow_app::Snapshot;
use burrow_app::port::notifier::Notifier;
use burrow_app::port::presenter::Presenter;
use burrow_domain::{Notice, NoticeKind};
use saseon::{
    AnyWindowHandle, App, AsyncApp, SystemNotification, SystemNotificationResponse, WeakEntity,
};

use crate::app::root::Root;
use crate::app::window::{DebugWindow, Page};
use crate::entities::notice::who;

/// What the core sends to the UI thread. One channel keeps the order between a snapshot and the notice beside it.
pub(crate) enum ToUi {
    // Boxed: a snapshot is much bigger than a notice.
    Snapshot(Box<Snapshot>),
    Notice(Notice),
    BringForward,
}

/// What the core holds to show the screen: it pushes each snapshot into the channel and goes on.
pub struct UiPresenter {
    to_ui: Sender<ToUi>,
}

impl Presenter for UiPresenter {
    fn present(&mut self, snapshot: Snapshot) {
        // A send fails only when the receiving task is gone, which is only after the app quit. The core keeps running
        // without a UI (a later `--headless`), so this is not an error.
        let _ = self.to_ui.try_send(ToUi::Snapshot(Box::new(snapshot)));
    }

    fn bring_forward(&mut self) {
        // As in `present`.
        let _ = self.to_ui.try_send(ToUi::BringForward);
    }
}

/// What the core holds to tell the OS: it pushes each notice into the channel and goes on.
pub struct UiNotifier {
    to_ui: Sender<ToUi>,
}

impl Notifier for UiNotifier {
    fn notify(&mut self, notice: &Notice) {
        // As in `UiPresenter::present`, a send fails only after the app quit, which is not an error.
        let _ = self.to_ui.try_send(ToUi::Notice(notice.clone()));
    }
}

/// Both adapters of the window. The bin puts them in `Ports.presenter` and `Ports.notifier`.
pub struct UiAdapters {
    pub presenter: UiPresenter,
    pub notifier: UiNotifier,
}

pub(crate) fn channel() -> (UiAdapters, Receiver<ToUi>) {
    let (to_ui, from_core) = async_channel::unbounded();
    let adapters = UiAdapters {
        presenter: UiPresenter {
            to_ui: to_ui.clone(),
        },
        notifier: UiNotifier { to_ui },
    };
    (adapters, from_core)
}

/// Starts the foreground task that delivers what the core sent: banners to the OS, the newest snapshot to the window's
/// root. It ends only with the channel, that is, when the core ends. A closed window does not end it, because a banner
/// still has to go out from behind a window closed to the tray.
pub(crate) fn deliver(from_core: Receiver<ToUi>, root: WeakEntity<Root>, cx: &mut App) {
    cx.spawn(async move |cx| {
        while let Ok(first) = from_core.recv().await {
            if let Some(latest) = take_batch(first, &from_core, cx) {
                // A closed window has no root to show it on, so the snapshot is dropped.
                let _ = root.update(cx, |root, cx| root.show(&latest, cx));
            }
        }
    })
    .detach();
}

/// Handles `first` and everything that queued behind it. Every notice goes out, since each is its own news to the OS;
/// of the snapshots only the newest is returned, because what came meanwhile is already stale.
fn take_batch(first: ToUi, from_core: &Receiver<ToUi>, cx: &AsyncApp) -> Option<Snapshot> {
    let mut latest = None;
    let mut next = Some(first);
    while let Some(message) = next {
        match message {
            ToUi::Snapshot(snapshot) => latest = Some(*snapshot),
            ToUi::Notice(notice) => cx.update(|cx| cx.show_system_notification(banner(&notice))),
            ToUi::BringForward => cx.update(bring_desk_forward),
        }
        next = from_core.try_recv().ok();
    }
    latest
}

/// Shows the desk window, in front and with the keyboard, also when Close put it away. The Debug window that went with it
/// comes back over it.
pub fn bring_desk_forward(cx: &mut App) {
    cx.activate(true);
    let (mut desk, mut debug) = (None, None);
    for window in cx.windows() {
        if saseon::window::view::<Root>(window, cx).is_some() {
            desk = Some(window);
        } else if saseon::window::view::<DebugWindow>(window, cx).is_some()
            && is_put_away(window, cx)
        {
            debug = Some(window);
        }
    }
    // The desk last, for it takes the keyboard.
    for window in debug.into_iter().chain(desk) {
        // Fails only when the window has closed in the meantime, and then there is none to bring.
        let _ = window.update(cx, |_, window, _| window.activate_window());
    }
}

fn is_put_away(window: AnyWindowHandle, cx: &mut App) -> bool {
    window
        .update(cx, |_, window, _| saseon::window::is_put_away(window))
        .unwrap_or(false)
}

/// An OS banner carries content only: the computer's name, or how many there are, over one line.
fn banner(notice: &Notice) -> SystemNotification {
    SystemNotification {
        // The same news about the same computer replaces the banner before it instead of stacking up.
        tag: format!("{}:{}", kind_tag(notice.kind), notice.computer.id.as_str()).into(),
        title: who(notice).into(),
        body: line(notice.kind).into(),
        actions: Vec::new(),
    }
}

fn kind_tag(kind: NoticeKind) -> &'static str {
    match kind {
        NoticeKind::FoundNearby => "found-nearby",
        NoticeKind::Connected => "connected",
        NoticeKind::Disconnected => "disconnected",
        NoticeKind::ClipboardTooBig => "clipboard-too-big",
        NoticeKind::PairingAsked => "pairing-asked",
        NoticeKind::PairingEnded => "pairing-ended",
    }
}

/// The kind of notice a banner's tag tells of, read back: the other half of `kind_tag`. A tag this app did not make
/// has none.
fn kind_of(tag: &str) -> Option<NoticeKind> {
    let (kind, _computer) = tag.split_once(':')?;
    match kind {
        "found-nearby" => Some(NoticeKind::FoundNearby),
        "connected" => Some(NoticeKind::Connected),
        "disconnected" => Some(NoticeKind::Disconnected),
        "clipboard-too-big" => Some(NoticeKind::ClipboardTooBig),
        "pairing-asked" => Some(NoticeKind::PairingAsked),
        "pairing-ended" => Some(NoticeKind::PairingEnded),
        _ => None,
    }
}

/// Answers a press on a banner by going where its news is. For a computer found nearby that is the shelf: the app and
/// the window come forward, the Desk page opens and the keyboard focus goes to the shelf, and so for one that ended the
/// pairing. For one that connected, dropped off or asks to pair it is the desk: the same, without the focus on the
/// shelf; the pairing dialog stands over the window. A window put away by Close comes back; one that is gone stays
/// gone; and a press this app cannot read does nothing.
pub(crate) fn answer_presses(window: AnyWindowHandle, root: WeakEntity<Root>, cx: &mut App) {
    cx.on_system_notification_response(move |response: SystemNotificationResponse, cx| {
        let Some(kind) = kind_of(&response.tag) else {
            return;
        };
        cx.activate(true);
        // Fails when the window is closed, and then there is nothing to bring forward.
        let _ = window.update(cx, |_, window, cx| {
            window.activate_window();
            // The root is gone only with its window, so there is nothing to tell when it is.
            let _ = root.update(cx, |root, cx| match kind {
                NoticeKind::FoundNearby | NoticeKind::PairingEnded => root.show_shelf(window, cx),
                NoticeKind::Connected
                | NoticeKind::Disconnected
                | NoticeKind::ClipboardTooBig
                | NoticeKind::PairingAsked => root.open(Page::Desk, cx),
            });
        });
    });
}

fn line(kind: NoticeKind) -> &'static str {
    match kind {
        NoticeKind::FoundNearby => "Found nearby, waiting on the shelf.",
        NoticeKind::Connected => "Connected.",
        NoticeKind::Disconnected => "Disconnected.",
        NoticeKind::ClipboardTooBig => "Clipboard too big to share.",
        NoticeKind::PairingAsked => "Wants to share this keyboard and mouse.",
        NoticeKind::PairingEnded => "Ended the pairing, so it is off the desk here too.",
    }
}

#[cfg(test)]
mod tests {
    use burrow_testkit::build::computer;

    use super::*;

    #[test]
    fn every_kind_reads_back_from_its_banner_tag() {
        for kind in [
            NoticeKind::FoundNearby,
            NoticeKind::Connected,
            NoticeKind::Disconnected,
            NoticeKind::ClipboardTooBig,
            NoticeKind::PairingAsked,
            NoticeKind::PairingEnded,
        ] {
            let notice = Notice::of(kind, computer("pi", "pi-zero"));

            assert_eq!(kind_of(&banner(&notice).tag), Some(kind), "{kind:?}");
        }
    }

    #[test]
    fn a_banner_about_several_says_how_many() {
        let several = Notice {
            others: 2,
            ..Notice::of(NoticeKind::FoundNearby, computer("pi", "pi-zero"))
        };

        assert_eq!(banner(&several).title, "3 computers");
    }

    #[test]
    fn a_tag_this_app_did_not_make_reads_as_no_kind() {
        for tag in ["", "found-nearby", "other:1"] {
            assert_eq!(kind_of(tag), None, "{tag:?}");
        }
    }
}
