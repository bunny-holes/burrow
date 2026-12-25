use std::rc::Rc;

use burrow_domain::{Cell, ComputerId, DESK_COLUMNS, DESK_ROWS, Edge, Toward};
use saseon::board::{self, Board, BoardDrag, Join, Slot};
use saseon::{ActiveTheme as _, App, IntoElement, RenderOnce, SharedString, Window};

use super::board_card_view::{BoardCardState, board_card};
use crate::shared::callback::Callback;

/// What a join says: both ends are on, with the round trip when it was measured; or one end is off.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum JoinLook {
    Live { latency_ms: Option<u32> },
    Down,
}

/// Two computers next to each other on the board, drawn as the line between their screens.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct JoinState {
    pub(crate) from: Cell,
    pub(crate) toward: Toward,
    pub(crate) look: JoinLook,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct BoardState {
    pub(crate) cards: Vec<BoardCardState>,
    pub(crate) joins: Vec<JoinState>,
}

/// A computer being placed: the board shows where it can go.
pub(crate) enum BoardPicking {
    Choosing {
        name: SharedString,
        on_put: Callback<Cell>,
    },
    FromShelf {
        name: SharedString,
        over: Option<Cell>,
    },
}

/// What the user does with the cards.
pub(super) enum BoardInput {
    /// A card was pressed and let go, or chosen with the keyboard.
    Chosen(ComputerId),
    /// A card that may be moved was pressed: a drag may follow.
    Lifted(ComputerId),
    Moved(Option<Cell>),
    Released(Option<Cell>),
    Cancelled,
    Nudged(ComputerId, Edge),
}

pub(super) type OnBoardInput = Rc<dyn Fn(&BoardInput, &mut Window, &mut App)>;

/// The desk's board: five cells across and three down, with a computer in each cell it holds, and a join between
/// those that are next to each other. While a computer is being placed (`picking`), every cell answers: a free one
/// takes it and a filled one refuses.
#[derive(IntoElement)]
pub(crate) struct BoardView {
    state: BoardState,
    picking: Option<BoardPicking>,
    dragging: Option<(ComputerId, Cell)>,
    on_input: Option<OnBoardInput>,
}

impl BoardView {
    pub(crate) fn new(state: BoardState) -> Self {
        Self {
            state,
            picking: None,
            dragging: None,
            on_input: None,
        }
    }

    /// The board as the Library shows it: its cards can be pressed as on the desk, and nothing comes of it.
    #[cfg(debug_assertions)]
    pub(crate) fn sample(state: BoardState) -> Self {
        Self::new(state).on_input(Rc::new(|_, _, _| {}))
    }

    /// Shows where the computer being placed can go.
    pub(crate) fn picking(mut self, picking: BoardPicking) -> Self {
        self.picking = Some(picking);
        self
    }

    pub(crate) fn dragging(mut self, computer: ComputerId, cell: Cell) -> Self {
        self.dragging = Some((computer, cell));
        self
    }

    pub(super) fn on_input(mut self, action: OnBoardInput) -> Self {
        self.on_input = Some(action);
        self
    }
}

impl RenderOnce for BoardView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let Self {
            state: BoardState { cards, joins },
            picking,
            dragging,
            on_input,
        } = self;
        let slots = picking.map_or_else(Vec::new, |picking| slots(picking, &cards));
        let board = Board::new("board", DESK_COLUMNS.into(), DESK_ROWS.into())
            .joins(joins.iter().map(join))
            .pieces(cards.into_iter().map(|card| {
                let held = dragging.as_ref().filter(|(id, _)| *id == card.id);
                let cell = held.map_or(card.cell, |(_, over)| *over);
                let card = board_card(card, held.is_some(), on_input.as_ref(), &theme);
                (on_board(cell), card)
            }))
            .slots(slots);
        match on_input {
            Some(on_input) => board.on_drag(move |drag, window, cx| {
                let input = match *drag {
                    BoardDrag::Over(cell) => BoardInput::Moved(cell.and_then(on_desk)),
                    BoardDrag::Dropped(cell) => BoardInput::Released(cell.and_then(on_desk)),
                    _ => BoardInput::Cancelled,
                };
                on_input(&input, window, cx);
            }),
            None => board,
        }
    }
}

fn on_board(cell: Cell) -> board::Cell {
    board::Cell::new(cell.column().into(), cell.row().into())
}

fn on_desk(cell: board::Cell) -> Option<Cell> {
    Cell::new(
        u8::try_from(cell.column()).ok()?,
        u8::try_from(cell.row()).ok()?,
    )
}

fn join(state: &JoinState) -> Join {
    let from = on_board(state.from);
    let join = match state.toward {
        Toward::Right => Join::right(from),
        Toward::Down => Join::below(from),
    };
    match state.look {
        JoinLook::Live {
            latency_ms: Some(ms),
        } => join.words(format!("{ms} ms")),
        JoinLook::Live { latency_ms: None } => join,
        JoinLook::Down => join.live(false),
    }
}

/// What a cell is called: its column's letter and its row's number, as in the draft's `C2`.
fn cell_name(cell: Cell) -> String {
    format!("{}{}", char::from(b'A' + cell.column()), cell.row() + 1)
}

/// Every cell of the board, row by row.
fn every_cell() -> impl Iterator<Item = Cell> {
    (0..DESK_ROWS)
        .flat_map(|row| (0..DESK_COLUMNS).filter_map(move |column| Cell::new(column, row)))
}

/// What each cell says of the computer being placed: a free one takes it, a filled one refuses it.
fn slots(picking: BoardPicking, cards: &[BoardCardState]) -> Vec<(board::Cell, Slot)> {
    let (name, over, on_put) = match picking {
        BoardPicking::Choosing { name, on_put } => (name, None, Some(Rc::new(on_put))),
        BoardPicking::FromShelf { name, over } => (name, over, None),
    };
    every_cell()
        .map(|cell| {
            let called = cell_name(cell);
            let slot = if let Some(card) = cards.iter().find(|card| card.cell == cell) {
                Slot::taken(
                    format!("board-taken-{called}"),
                    format!("{called} is taken by {}", card.name),
                )
            } else {
                let free = Slot::free(format!("board-put-{called}"), format!("Put {name} here"))
                    .words(name.clone());
                match on_put.clone() {
                    Some(on_put) => free.on_click(move |_, window, cx| on_put(&cell, window, cx)),
                    None => free,
                }
            };
            (on_board(cell), slot.over(over == Some(cell)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(column: u8, row: u8) -> Cell {
        Cell::new(column, row).expect("on the board")
    }

    #[test]
    fn cells_are_named_by_column_letter_and_row_number() {
        assert_eq!(cell_name(cell(0, 0)), "A1");
        assert_eq!(cell_name(cell(2, 1)), "C2");
        assert_eq!(cell_name(cell(4, 2)), "E3");
    }

    #[test]
    fn every_cell_is_answered_row_by_row() {
        let names: Vec<String> = every_cell().map(cell_name).collect();

        assert_eq!(names.len(), 15);
        assert_eq!(names[..6], ["A1", "B1", "C1", "D1", "E1", "A2"]);
    }

    #[test]
    fn a_cell_of_the_desk_is_the_same_one_on_the_board() {
        for cell in every_cell() {
            assert_eq!(on_desk(on_board(cell)), Some(cell));
        }
        assert_eq!(on_desk(board::Cell::new(5, 0)), None, "past the desk");
    }

    #[test]
    fn a_join_says_its_round_trip_while_both_ends_are_on() {
        let from = cell(2, 1);
        let state = |toward, look| JoinState { from, toward, look };
        let at = on_board(from);

        assert_eq!(
            join(&state(
                Toward::Right,
                JoinLook::Live {
                    latency_ms: Some(2)
                }
            )),
            Join::right(at).words("2 ms")
        );
        assert_eq!(
            join(&state(Toward::Down, JoinLook::Live { latency_ms: None })),
            Join::below(at)
        );
        assert_eq!(
            join(&state(Toward::Down, JoinLook::Down)),
            Join::below(at).live(false)
        );
    }
}
