use burrow_app::{Msg, Outbox, Snapshot};
use burrow_domain::ComputerId;
use gpui::{Context, FocusHandle, IntoElement, Render, Subscription, Window, div, prelude::*, px};

use super::board_view::{BoardPicking, BoardState, BoardView};
use super::inspector_view::{InspectorState, InspectorView};
use super::shelf_card_view::ShelfCardLook;
use super::shelf_view::{ShelfActions, ShelfState, ShelfView};
use crate::pages::desk::api;

/// The desk page's content. It draws the last snapshot's board, shelf and chosen computer and holds no rule: that a
/// computer is on the shelf or in a cell was decided by the core.
pub(crate) struct DeskScreen {
    board: BoardState,
    shelf: ShelfState,
    /// None until the first snapshot, so that no name is made up.
    inspector: Option<InspectorState>,
    /// The draft's `picking`: the computer whose cell the user is choosing, so the board shows where it can go. How the
    /// desk looks right now, so it is never sent to the core; the core decides whether the cell takes it.
    picking: Option<ComputerId>,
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
            picking: None,
        }
    }

    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        self.board = api::board_state(snapshot);
        self.shelf = api::shelf_state(snapshot);
        self.inspector = Some(api::inspector_state(snapshot));
        // A computer that is no longer new on the shelf (gone, ignored or placed) is not being placed any more.
        if self.picking.as_ref().is_some_and(|picked| {
            !self
                .shelf
                .cards
                .iter()
                .any(|card| card.id == *picked && card.look == ShelfCardLook::New)
        }) {
            self.picking = None;
        }
        cx.notify();
    }

    /// Ends choosing a cell, if the user is.
    pub(crate) fn stop_picking(&mut self, cx: &mut Context<Self>) {
        self.picking = None;
        cx.notify();
    }

    /// Whether a computer waits on the shelf: the draft's `newcomers`.
    pub(crate) fn shelf_waiting(&self) -> bool {
        self.shelf.waiting() > 0
    }

    /// The shelf's buttons send what the user did to the core, which decides what it means. Place only starts or stops
    /// choosing a cell, which is how this screen looks.
    fn shelf_actions(&self, cx: &Context<Self>) -> ShelfActions {
        let (ignoring, restoring, undoing) = (
            self.to_core.clone(),
            self.to_core.clone(),
            self.to_core.clone(),
        );
        let (ignored_picking, placing) = (cx.entity().downgrade(), cx.entity().downgrade());
        ShelfActions {
            on_ignore: Box::new(move |id, _, cx| {
                ignoring.send(Msg::Ignore(id.clone()));
                ignored_picking
                    .update(cx, |desk, cx| {
                        if desk.picking.as_ref() == Some(id) {
                            desk.stop_picking(cx);
                        }
                    })
                    .ok();
            }),
            on_restore: Box::new(move |id, _, _| restoring.send(Msg::Restore(id.clone()))),
            on_place: Box::new(move |id, _, cx| {
                placing
                    .update(cx, |desk, cx| {
                        desk.picking = if desk.picking.as_ref() == Some(id) {
                            None
                        } else {
                            Some(id.clone())
                        };
                        cx.notify();
                    })
                    .ok();
            }),
            on_undo: Box::new(move |id, _, _| undoing.send(Msg::UndoPlace(id.clone()))),
        }
    }

    /// Where the board takes the computer being placed: a press on a free cell sends the place and ends the choosing.
    fn board_picking(&self, cx: &Context<Self>) -> Option<BoardPicking> {
        let computer = self.picking.clone()?;
        let name = self
            .shelf
            .cards
            .iter()
            .find(|card| card.id == computer)?
            .name
            .clone();
        let (placing, choosing) = (self.to_core.clone(), cx.entity().downgrade());
        Some(BoardPicking {
            name,
            on_put: Box::new(move |&cell, _, cx| {
                placing.send(Msg::Place {
                    computer: computer.clone(),
                    cell,
                });
                choosing.update(cx, Self::stop_picking).ok();
            }),
        })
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let board = BoardView::new(self.board.clone());
        let board = match self.board_picking(cx) {
            Some(picking) => board.picking(picking),
            None => board,
        };
        // The draft's frame: the board and the shelf in the left column, the inspector at the right.
        div()
            .size_full()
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
                        div().pb(px(8.)).child(board).child(
                            div().mt(px(16.)).child(
                                ShelfView::new(self.shelf.clone(), self.shelf_actions(cx))
                                    .picking(self.picking.clone())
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
