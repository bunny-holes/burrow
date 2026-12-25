use std::time::Duration;

use burrow_app::Snapshot;
use burrow_domain::NoticeKind;
use saseon::{
    ClickEvent, Context, EventEmitter, FocusHandle, IntoElement, Render, Subscription, Task,
    Window, div, prelude::*, px,
};

use super::notice_card_view::{
    NOTICE_FADE, NoticeCardActions, NoticeCardState, NoticeCardView, NoticeMotion,
};
use crate::pages::desk::api;

/// How long a notice stays, as in the web draft: long enough to read a name and a line, short enough to be gone before
/// it gets in the way.
const NOTICE_SHOWN_FOR: Duration = Duration::from_secs(4);

/// Why a notice stays: the pointer is on it, or the keyboard focus is. Either one is enough, and the notice's four
/// seconds start over only when both have left.
#[derive(Clone, Copy, Default)]
struct NoticeHolds {
    pointer: bool,
    focus: bool,
}

impl NoticeHolds {
    fn any(self) -> bool {
        self.pointer || self.focus
    }
}

/// Asks the window to open the Desk page with the keyboard focus on the shelf, where the news waits.
pub(crate) struct ShowShelf;

/// Asks the window to open the Desk page, where the computer a notice is about stands on the board.
pub(crate) struct ShowDesk;

/// The notice over the window's panel. It draws the last snapshot's notice and holds no rule: that the notice shows
/// in the window at all was decided by the core. It floats over whichever page is open, so the window puts it in the
/// panel beside the pages and hears from it through [`ShowShelf`] and [`ShowDesk`].
pub(crate) struct NoticeScreen {
    /// The notice on show and whether it is arriving or fading out; none when nothing is shown.
    notice: Option<(NoticeCardState, NoticeMotion)>,
    /// The number of the newest notice shown, so that a pressed or timed-out notice does not come back with the next
    /// snapshot.
    last_notice_number: Option<u64>,
    holds: NoticeHolds,
    /// Ends the notice when it finishes. Replacing or dropping it cancels the wait.
    dismissal: Option<Task<()>>,
    /// What the keyboard focus is on when the notice has it. The notice is a tab stop after the page, as in the draft.
    notice_focus: FocusHandle,
    /// What the screen listens to: the focus coming and going decides whether the notice stays and where a ring shows.
    _focus_watch: [Subscription; 2],
}

impl EventEmitter<ShowShelf> for NoticeScreen {}
impl EventEmitter<ShowDesk> for NoticeScreen {}

impl NoticeScreen {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let notice_focus = cx.focus_handle().tab_stop(true);
        let focus_watch = [
            cx.on_focus_in(&notice_focus, window, |notice, _, cx| {
                notice.hold_by_focus(true, cx);
            }),
            cx.on_focus_out(&notice_focus, window, |notice, _, _, cx| {
                notice.hold_by_focus(false, cx);
            }),
        ];
        Self {
            notice_focus,
            _focus_watch: focus_watch,
            notice: None,
            last_notice_number: None,
            holds: NoticeHolds::default(),
            dismissal: None,
        }
    }

    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        self.show_notice(api::notice_state(snapshot), cx);
        cx.notify();
    }

    fn show_notice(&mut self, latest: Option<NoticeCardState>, cx: &mut Context<Self>) {
        let Some(latest) = latest else {
            // A core that gave a notice always shows its last one, so this is another core, which counts from one again.
            self.last_notice_number = None;
            return;
        };
        if self.last_notice_number == Some(latest.number) {
            return;
        }
        self.last_notice_number = Some(latest.number);
        self.notice = Some((latest, NoticeMotion::Arriving));
        self.wait_to_close(cx);
    }

    /// Starts the notice's four seconds over, unless something holds it. A leaving notice has no seconds left.
    fn wait_to_close(&mut self, cx: &mut Context<Self>) {
        // A leaving notice keeps the timer that takes it away.
        if !matches!(self.notice, Some((_, NoticeMotion::Arriving))) {
            return;
        }
        self.dismissal = None;
        if self.holds.any() {
            return;
        }
        self.dismissal = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(NOTICE_SHOWN_FOR).await;
            // The screen may be gone by now, and then nothing is left to close.
            this.update(cx, Self::close).ok();
        }));
    }

    fn hold_by_pointer(&mut self, over: bool, cx: &mut Context<Self>) {
        self.holds.pointer = over;
        self.wait_to_close(cx);
    }

    fn hold_by_focus(&mut self, focused: bool, cx: &mut Context<Self>) {
        self.holds.focus = focused;
        self.wait_to_close(cx);
        cx.notify();
    }

    /// Lets the notice fade out and then takes it away. A notice already leaving is left to finish.
    fn close(&mut self, cx: &mut Context<Self>) {
        let Some((_, motion @ NoticeMotion::Arriving)) = &mut self.notice else {
            return;
        };
        *motion = NoticeMotion::Leaving;
        self.holds = NoticeHolds::default();
        self.dismissal = None;
        if cx.reduce_motion() {
            self.remove(cx);
            return;
        }
        self.dismissal = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(NOTICE_FADE).await;
            this.update(cx, Self::remove).ok();
        }));
        cx.notify();
    }

    /// Answers a press: the notice goes, and the window is asked to go where its news is. The draft also picks the
    /// computer's card on the board, but the board has no way to pick one yet, so the Desk page just opens.
    fn press(&mut self, cx: &mut Context<Self>) {
        let kind = self.notice.as_ref().map(|(state, _)| state.kind);
        self.close(cx);
        match kind {
            Some(NoticeKind::FoundNearby | NoticeKind::PairingEnded) => cx.emit(ShowShelf),
            Some(
                NoticeKind::Connected
                | NoticeKind::Disconnected
                | NoticeKind::ClipboardTooBig
                | NoticeKind::PairingAsked,
            ) => cx.emit(ShowDesk),
            None => {}
        }
    }

    fn remove(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        self.dismissal = None;
        cx.notify();
    }

    fn actions(cx: &mut Context<Self>) -> NoticeCardActions {
        NoticeCardActions {
            // Where the news waits is the window's to open, so the screen only says it was pressed.
            on_press: Box::new(cx.listener(|notice, _: &ClickEvent, _, cx| notice.press(cx))),
            on_hover: Box::new(
                cx.listener(|notice, over: &bool, _, cx| notice.hold_by_pointer(*over, cx)),
            ),
        }
    }

    #[cfg(test)]
    pub(crate) fn notice_is_focused(&self, window: &Window) -> bool {
        self.notice_focus.is_focused(window)
    }
}

impl Render for NoticeScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let notice = self.notice.clone().map(|(state, motion)| {
            NoticeCardView::new(state, motion, Self::actions(cx)).focus(&self.notice_focus)
        });
        // It floats over the panel's corner, so nothing under it moves, and with no notice the box has no size.
        div()
            .absolute()
            .top(px(16.))
            .right(px(24.))
            .children(notice)
    }
}
