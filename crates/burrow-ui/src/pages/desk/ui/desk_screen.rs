use std::time::Duration;

use burrow_app::Snapshot;
use gpui::{
    ClickEvent, Context, FocusHandle, IntoElement, Render, Subscription, Task, Window, div,
    prelude::*, px,
};

use super::notice_card_view::{
    NOTICE_FADE, NoticeCardActions, NoticeCardState, NoticeCardView, NoticeMotion,
};
use super::shelf_view::{ShelfState, ShelfView};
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

/// The desk window's content. It draws the last snapshot's shelf and notice and holds no rule: that the notice shows
/// in the window at all was decided by the core.
pub(crate) struct DeskScreen {
    shelf: ShelfState,
    /// The notice on show and whether it is arriving or fading out; none when nothing is shown.
    notice: Option<(NoticeCardState, NoticeMotion)>,
    /// The number of the newest notice shown, so that a pressed or timed-out notice does not come back with the next
    /// snapshot.
    last_notice_number: Option<u64>,
    holds: NoticeHolds,
    /// Ends the notice when it finishes. Replacing or dropping it cancels the wait.
    dismissal: Option<Task<()>>,
    /// What the keyboard focus is on when the shelf has it, as when a notice about a computer is pressed.
    shelf_focus: FocusHandle,
    /// What the keyboard focus is on when the notice has it. The notice is a tab stop after the shelf, as in the draft.
    notice_focus: FocusHandle,
    /// What the screen listens to: the focus coming and going decides whether the notice stays and where a ring shows.
    _focus_watch: [Subscription; 4],
}

impl DeskScreen {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shelf_focus = cx.focus_handle().tab_stop(true);
        let notice_focus = cx.focus_handle().tab_stop(true);
        let focus_watch = [
            cx.on_focus_in(&shelf_focus, window, |_, _, cx| cx.notify()),
            cx.on_focus_out(&shelf_focus, window, |_, _, _, cx| cx.notify()),
            cx.on_focus_in(&notice_focus, window, |desk, _, cx| {
                desk.hold_notice_by_focus(true, cx);
            }),
            cx.on_focus_out(&notice_focus, window, |desk, _, _, cx| {
                desk.hold_notice_by_focus(false, cx);
            }),
        ];
        Self {
            shelf_focus,
            notice_focus,
            _focus_watch: focus_watch,
            shelf: ShelfState::default(),
            notice: None,
            last_notice_number: None,
            holds: NoticeHolds::default(),
            dismissal: None,
        }
    }

    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        self.shelf = api::shelf_state(snapshot);
        self.show_notice(api::notice_state(snapshot), cx);
        cx.notify();
    }

    fn show_notice(&mut self, latest: Option<NoticeCardState>, cx: &mut Context<Self>) {
        let Some(latest) = latest else { return };
        if self.last_notice_number == Some(latest.number) {
            return;
        }
        self.last_notice_number = Some(latest.number);
        self.notice = Some((latest, NoticeMotion::Arriving));
        self.wait_to_close_notice(cx);
    }

    /// Starts the notice's four seconds over, unless something holds it. A leaving notice has no seconds left.
    fn wait_to_close_notice(&mut self, cx: &mut Context<Self>) {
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
            this.update(cx, Self::close_notice).ok();
        }));
    }

    /// Puts the keyboard focus on the shelf. It leaves the notice alone: closing it is up to whoever pressed it.
    pub(crate) fn show_shelf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shelf_focus.focus(window, cx);
    }

    fn hold_notice_by_pointer(&mut self, over: bool, cx: &mut Context<Self>) {
        self.holds.pointer = over;
        self.wait_to_close_notice(cx);
    }

    fn hold_notice_by_focus(&mut self, focused: bool, cx: &mut Context<Self>) {
        self.holds.focus = focused;
        self.wait_to_close_notice(cx);
        cx.notify();
    }

    /// Lets the notice fade out and then takes it away. A notice already leaving is left to finish.
    fn close_notice(&mut self, cx: &mut Context<Self>) {
        let Some((_, motion @ NoticeMotion::Arriving)) = &mut self.notice else {
            return;
        };
        *motion = NoticeMotion::Leaving;
        self.holds = NoticeHolds::default();
        self.dismissal = None;
        if cx.reduce_motion() {
            self.remove_notice(cx);
            return;
        }
        self.dismissal = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(NOTICE_FADE).await;
            this.update(cx, Self::remove_notice).ok();
        }));
        cx.notify();
    }

    fn remove_notice(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        self.dismissal = None;
        cx.notify();
    }

    fn notice_actions(cx: &mut Context<Self>) -> NoticeCardActions {
        NoticeCardActions {
            on_press: Box::new(cx.listener(|desk, _: &ClickEvent, window, cx| {
                desk.close_notice(cx);
                desk.show_shelf(window, cx);
            })),
            on_hover: Box::new(
                cx.listener(|desk, over: &bool, _, cx| desk.hold_notice_by_pointer(*over, cx)),
            ),
        }
    }

    #[cfg(test)]
    pub(crate) fn shelf_is_focused(&self, window: &Window) -> bool {
        self.shelf_focus.is_focused(window)
    }

    #[cfg(test)]
    pub(crate) fn notice_is_focused(&self, window: &Window) -> bool {
        self.notice_focus.is_focused(window)
    }

    #[cfg(test)]
    pub(crate) fn card_names(&self) -> Vec<String> {
        self.shelf.card_names()
    }
}

impl Render for DeskScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let notice = self.notice.clone().map(|(state, motion)| {
            // It floats over the corner, so nothing under it moves.
            div().absolute().top(px(16.)).right(px(24.)).child(
                NoticeCardView::new(state, motion, Self::notice_actions(cx))
                    .focus(&self.notice_focus),
            )
        });
        div()
            .relative()
            .size_full()
            .p(px(24.))
            .child(ShelfView::new(self.shelf.clone()).focus(&self.shelf_focus))
            .children(notice)
    }
}
