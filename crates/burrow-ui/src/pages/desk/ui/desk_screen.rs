use std::rc::Rc;

use burrow_app::{Msg, Snapshot};
use burrow_domain::{Cell, ComputerId};
use gpui::{Context, FocusHandle, IntoElement, Render, Subscription, Window, div, prelude::*, px};

use super::board_view::{BoardInput, BoardPicking, BoardState, BoardView};
use super::inspector_view::{InspectorState, InspectorView};
use super::shelf_card_view::ShelfCardLook;
use super::shelf_view::{ShelfActions, ShelfState, ShelfView};
use crate::pages::desk::api;

#[cfg(test)]
mod tests;

enum Drag {
    Board {
        computer: ComputerId,
        from: Cell,
        at: Cell,
    },
    Shelf {
        computer: ComputerId,
        over: Option<Cell>,
    },
}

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
    drag: Option<Drag>,
    to_core: Box<dyn Fn(Msg)>,
    /// What the keyboard focus is on when the shelf has it, as when a notice about a computer is pressed.
    shelf_focus: FocusHandle,
    _focus_watch: [Subscription; 3],
}

impl DeskScreen {
    pub(crate) fn new(
        to_core: impl Fn(Msg) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // Not a stop of the Tab key, like the draft's `tabindex="-1"`: Tab goes to the buttons on the shelf, and a
        // pressed notice brings the focus here. The ring shows only when the keyboard brought it.
        let shelf_focus = cx.focus_handle();
        let focus_watch = [
            cx.on_focus_in(&shelf_focus, window, |_, _, cx| cx.notify()),
            cx.on_focus_out(&shelf_focus, window, |_, _, _, cx| cx.notify()),
            cx.observe_window_activation(window, |screen, window, cx| {
                if !window.is_window_active() {
                    screen.cancel_drag(cx);
                }
            }),
        ];
        Self {
            to_core: Box::new(to_core),
            shelf_focus,
            _focus_watch: focus_watch,
            board: BoardState::default(),
            shelf: ShelfState::default(),
            inspector: None,
            picking: None,
            drag: None,
        }
    }

    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        self.board = api::board_state(snapshot);
        self.shelf = api::shelf_state(snapshot);
        self.inspector = Some(api::inspector_state(snapshot));
        // A computer that is no longer new on the shelf (gone, ignored or placed) is not being placed any more.
        if self
            .picking
            .as_ref()
            .is_some_and(|picked| !self.new_on_shelf(picked))
        {
            self.picking = None;
        }
        if self.drag.as_ref().is_some_and(|drag| match drag {
            Drag::Shelf { computer, .. } => !self.new_on_shelf(computer),
            Drag::Board { computer, from, .. } => self.board_cell(computer) != Some(*from),
        }) {
            self.drag = None;
        }
        cx.notify();
    }

    fn new_on_shelf(&self, id: &ComputerId) -> bool {
        self.shelf
            .cards
            .iter()
            .any(|card| &card.id == id && card.look == ShelfCardLook::New)
    }

    fn board_cell(&self, id: &ComputerId) -> Option<Cell> {
        self.board
            .cards
            .iter()
            .find(|card| &card.id == id)
            .map(|card| card.cell)
    }

    /// Escape ends either way of choosing a cell.
    pub(crate) fn stop_picking(&mut self, cx: &mut Context<Self>) {
        self.picking = None;
        self.drag = None;
        cx.notify();
    }

    pub(crate) fn cancel_drag(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            cx.notify();
        }
    }

    fn board_input(&mut self, input: &BoardInput, _: &mut Window, cx: &mut Context<Self>) {
        match input {
            BoardInput::Pressed(computer) => {
                if let Some(from) = self.board_cell(computer) {
                    self.drag = Some(Drag::Board {
                        computer: computer.clone(),
                        from,
                        at: from,
                    });
                    cx.notify();
                }
            }
            BoardInput::Moved(cell) => match (&mut self.drag, *cell) {
                (Some(Drag::Board { at, .. }), Some(to)) if *at != to => {
                    *at = to;
                    cx.notify();
                }
                (Some(Drag::Shelf { over, .. }), to) if *over != to => {
                    *over = to;
                    cx.notify();
                }
                _ => {}
            },
            BoardInput::Released(cell) => self.release_drag(*cell, cx),
            BoardInput::Cancelled => self.cancel_drag(cx),
            BoardInput::Nudged(id, toward) => (self.to_core)(Msg::Nudge {
                computer: id.clone(),
                toward: *toward,
            }),
        }
    }

    fn release_drag(&mut self, cell: Option<Cell>, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else { return };
        // A release belongs to the card that was pressed, even over another control.
        cx.stop_propagation();
        match (drag, cell) {
            // As in the draft, a card let go past the board goes to the last cell it was drawn in.
            (Drag::Board { computer, from, at }, cell) => {
                let cell = cell.unwrap_or(at);
                if cell != from {
                    (self.to_core)(Msg::Move { computer, cell });
                }
            }
            (Drag::Shelf { computer, .. }, Some(cell))
                if !self.board.cards.iter().any(|card| card.cell == cell) =>
            {
                (self.to_core)(Msg::Place { computer, cell });
                self.picking = None;
            }
            _ => {}
        }
        cx.notify();
    }

    /// Whether a computer waits on the shelf: the draft's `newcomers`.
    pub(crate) fn shelf_waiting(&self) -> bool {
        self.shelf.waiting() > 0
    }

    /// The shelf's buttons send what the user did to the core, which decides what it means. Place only starts or stops
    /// choosing a cell, which is how this screen looks.
    fn shelf_actions(cx: &Context<Self>) -> ShelfActions {
        ShelfActions {
            on_drag: Box::new(cx.listener(|desk, id: &ComputerId, _, cx| {
                if desk.new_on_shelf(id) {
                    desk.drag = Some(Drag::Shelf {
                        computer: id.clone(),
                        over: None,
                    });
                    cx.notify();
                }
            })),
            on_ignore: Box::new(cx.listener(|desk, id: &ComputerId, _, cx| {
                (desk.to_core)(Msg::Ignore(id.clone()));
                if desk.picking.as_ref() == Some(id) {
                    desk.stop_picking(cx);
                }
            })),
            on_restore: Box::new(
                cx.listener(|desk, id: &ComputerId, _, _| (desk.to_core)(Msg::Restore(id.clone()))),
            ),
            on_place: Box::new(cx.listener(|desk, id: &ComputerId, _, cx| {
                desk.picking = (desk.picking.as_ref() != Some(id)).then(|| id.clone());
                cx.notify();
            })),
            on_undo: Box::new(cx.listener(|desk, id: &ComputerId, _, _| {
                (desk.to_core)(Msg::UndoPlace(id.clone()));
            })),
        }
    }

    /// The same targets answer a shelf drag and the Place button.
    fn board_picking(&self, cx: &Context<Self>) -> Option<BoardPicking> {
        let name_of = |id: &ComputerId| {
            self.shelf
                .cards
                .iter()
                .find(|card| &card.id == id)
                .map(|card| card.name.clone())
        };
        if let Some(Drag::Shelf { computer, over }) = &self.drag {
            return Some(BoardPicking::FromShelf {
                name: name_of(computer)?,
                over: *over,
            });
        }
        let computer = self.picking.clone()?;
        let name = name_of(&computer)?;
        Some(BoardPicking::Choosing {
            name,
            on_put: Box::new(cx.listener(move |desk, &cell, _, cx| {
                (desk.to_core)(Msg::Place {
                    computer: computer.clone(),
                    cell,
                });
                desk.stop_picking(cx);
            })),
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
        let mut board =
            BoardView::new(self.board.clone()).on_input(Rc::new(cx.listener(Self::board_input)));
        let mut shelf_view = ShelfView::new(self.shelf.clone(), Self::shelf_actions(cx))
            .picking(self.picking.clone())
            .focus(&self.shelf_focus);
        match &self.drag {
            Some(Drag::Board { computer, at, .. }) => board = board.dragging(computer.clone(), *at),
            Some(Drag::Shelf { computer, .. }) => {
                shelf_view = shelf_view.dragging(computer.clone());
            }
            None => {}
        }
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
                        div()
                            .pb(px(8.))
                            .child(board)
                            .child(div().mt(px(16.)).child(shelf_view)),
                    )
                    // The line under the board where a removed computer is said (slice 3); empty until then.
                    .child(div().debug_selector(|| "desk-hint".into()).h(px(28.))),
            )
            .children(self.inspector.clone().map(InspectorView::new))
    }
}
