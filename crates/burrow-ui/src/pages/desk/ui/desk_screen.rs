use std::time::Duration;

use burrow_app::Snapshot;
use gpui::{
    ClickEvent, Context, FocusHandle, IntoElement, Render, Task, Window, div, prelude::*, px,
};

use super::notice_card_view::{NoticeCardActions, NoticeCardState, NoticeCardView};
use super::shelf_view::{ShelfState, ShelfView};
use crate::pages::desk::api;

/// How long a notice stays, as in the web draft: long enough to read a name and a line, short enough to be gone before
/// it gets in the way.
const NOTICE_SHOWN_FOR: Duration = Duration::from_secs(4);

/// The desk window's content. It draws the last snapshot's shelf and notice and holds no rule: that the notice shows
/// in the window at all was decided by the core.
pub(crate) struct DeskScreen {
    shelf: ShelfState,
    notice: Option<NoticeCardState>,
    /// The number of the newest notice shown, so that a pressed or timed-out notice does not come back with the next
    /// snapshot.
    last_notice_number: Option<u64>,
    pointer_on_notice: bool,
    /// Ends the notice when it finishes. Replacing or dropping it cancels the wait.
    dismissal: Option<Task<()>>,
    /// What the keyboard focus is on when the shelf has it, as when a notice about a computer is pressed.
    shelf_focus: FocusHandle,
}

impl DeskScreen {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            shelf_focus: cx.focus_handle(),
            shelf: ShelfState::default(),
            notice: None,
            last_notice_number: None,
            pointer_on_notice: false,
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
        self.notice = Some(latest);
        self.wait_to_close_notice(cx);
    }

    /// Starts the notice's four seconds over, unless the pointer holds it.
    fn wait_to_close_notice(&mut self, cx: &mut Context<Self>) {
        self.dismissal = None;
        if self.notice.is_none() || self.pointer_on_notice {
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

    fn hold_notice(&mut self, pointer_on_it: bool, cx: &mut Context<Self>) {
        self.pointer_on_notice = pointer_on_it;
        self.wait_to_close_notice(cx);
    }

    fn close_notice(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        self.pointer_on_notice = false;
        self.dismissal = None;
        cx.notify();
    }

    fn notice_actions(cx: &mut Context<Self>) -> NoticeCardActions {
        NoticeCardActions {
            on_press: Box::new(cx.listener(|desk, _: &ClickEvent, window, cx| {
                desk.close_notice(cx);
                desk.show_shelf(window, cx);
            })),
            on_hover: Box::new(cx.listener(|desk, over: &bool, _, cx| desk.hold_notice(*over, cx))),
        }
    }

    #[cfg(test)]
    pub(crate) fn shelf_is_focused(&self, window: &Window) -> bool {
        self.shelf_focus.is_focused(window)
    }

    #[cfg(test)]
    pub(crate) fn card_names(&self) -> Vec<String> {
        self.shelf.card_names()
    }
}

impl Render for DeskScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let notice = self.notice.clone().map(|state| {
            // It floats over the corner, so nothing under it moves.
            div()
                .absolute()
                .top(px(16.))
                .right(px(24.))
                .child(NoticeCardView::new(state, Self::notice_actions(cx)))
        });
        div()
            .relative()
            .size_full()
            .p(px(24.))
            .child(ShelfView::new(self.shelf.clone()).focus(&self.shelf_focus))
            .children(notice)
    }
}
