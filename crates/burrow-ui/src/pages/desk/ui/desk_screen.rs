use burrow_app::Snapshot;
use gpui::{Context, FocusHandle, IntoElement, Render, Subscription, Window, div, prelude::*, px};

use super::board_view::{BoardState, BoardView};
use super::inspector_view::{InspectorState, InspectorView};
use super::shelf_view::{ShelfState, ShelfView};
use crate::pages::desk::api;

/// The desk page's content. It draws the last snapshot's board, shelf and chosen computer and holds no rule: that a
/// computer is on the shelf or in a cell was decided by the core.
pub(crate) struct DeskScreen {
    board: BoardState,
    shelf: ShelfState,
    /// None until the first snapshot, so that no name is made up.
    inspector: Option<InspectorState>,
    /// What the keyboard focus is on when the shelf has it, as when a notice about a computer is pressed.
    shelf_focus: FocusHandle,
    /// What the screen listens to: the focus coming and going decides where a ring shows.
    _focus_watch: [Subscription; 2],
}

impl DeskScreen {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shelf_focus = cx.focus_handle().tab_stop(true);
        let focus_watch = [
            cx.on_focus_in(&shelf_focus, window, |_, _, cx| cx.notify()),
            cx.on_focus_out(&shelf_focus, window, |_, _, _, cx| cx.notify()),
        ];
        Self {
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

    /// Whether a computer waits on the shelf: the draft's `newcomers`. Until computers can be ignored (U4), every
    /// computer on the shelf is new.
    pub(crate) fn shelf_waiting(&self) -> bool {
        !self.shelf.cards.is_empty()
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
                            .child(div().mt(px(16.)).child(
                                ShelfView::new(self.shelf.clone()).focus(&self.shelf_focus),
                            )),
                    )
                    // The line under the board where a removed computer is said (slice 3); empty until then.
                    .child(div().debug_selector(|| "desk-hint".into()).h(px(28.))),
            )
            .children(self.inspector.clone().map(InspectorView::new))
    }
}
