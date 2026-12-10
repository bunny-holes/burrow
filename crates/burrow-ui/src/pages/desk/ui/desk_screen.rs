use burrow_app::{Msg, Outbox, Snapshot};
use gpui::{Context, FocusHandle, IntoElement, Render, Subscription, Window, div, prelude::*, px};

use super::board_view::{BoardState, BoardView};
use super::inspector_view::{InspectorState, InspectorView};
use super::shelf_view::{ShelfActions, ShelfState, ShelfView};
use crate::pages::desk::api;

/// The desk page's content. It draws the last snapshot's board, shelf and chosen computer and holds no rule: that a
/// computer is on the shelf or in a cell was decided by the core.
pub(crate) struct DeskScreen {
    board: BoardState,
    shelf: ShelfState,
    /// None until the first snapshot, so that no name is made up.
    inspector: Option<InspectorState>,
    /// Where the app's decisions go when a button on the shelf is pressed.
    to_core: Outbox,
    /// What the keyboard focus is on when the shelf has it, as when a notice about a computer is pressed.
    shelf_focus: FocusHandle,
    /// What the screen listens to: the focus coming and going decides where a ring shows.
    _focus_watch: [Subscription; 2],
}

impl DeskScreen {
    pub(crate) fn new(to_core: Outbox, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Not a stop of the Tab key, like the draft's `tabindex="-1"`: Tab goes to the buttons on the shelf, and a
        // pressed notice brings the focus here. The ring shows only when the keyboard brought it.
        let shelf_focus = cx.focus_handle();
        let focus_watch = [
            cx.on_focus_in(&shelf_focus, window, |_, _, cx| cx.notify()),
            cx.on_focus_out(&shelf_focus, window, |_, _, _, cx| cx.notify()),
        ];
        Self {
            to_core,
            shelf_focus,
            _focus_watch: focus_watch,
            board: BoardState::default(),
            shelf: ShelfState::default(),
            inspector: None,
        }
    }

    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        self.board = api::board_state(snapshot);
        self.shelf = api::shelf_state(snapshot);
        self.inspector = Some(api::inspector_state(snapshot));
        cx.notify();
    }

    /// Whether a computer waits on the shelf: the draft's `newcomers`.
    pub(crate) fn shelf_waiting(&self) -> bool {
        self.shelf.waiting() > 0
    }

    /// The shelf's buttons send what the user did to the core, which decides what it means.
    fn shelf_actions(&self) -> ShelfActions {
        let (ignoring, restoring) = (self.to_core.clone(), self.to_core.clone());
        ShelfActions {
            on_ignore: Box::new(move |id, _, _| ignoring.send(Msg::Ignore(id.clone()))),
            on_restore: Box::new(move |id, _, _| restoring.send(Msg::Restore(id.clone()))),
        }
    }

    /// Puts the keyboard focus on the shelf.
    pub(crate) fn show_shelf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shelf_focus.focus(window, cx);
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
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        // The draft's frame: the board and the shelf in the left column, the inspector at the right.
        div()
            .size_full()
            .p(px(24.))
            .flex()
            .gap(px(24.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .child(
                        div()
                            .pb(px(8.))
                            .child(BoardView::new(self.board.clone()))
                            .child(
                                div().mt(px(16.)).child(
                                    ShelfView::new(self.shelf.clone(), self.shelf_actions())
                                        .focus(&self.shelf_focus),
                                ),
                            ),
                    )
                    // The line under the board where a removed computer is said (slice 3); empty until then.
                    .child(div().debug_selector(|| "desk-hint".into()).h(px(28.))),
            )
            .children(self.inspector.clone().map(InspectorView::new))
    }
}
