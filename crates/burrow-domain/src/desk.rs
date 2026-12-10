use crate::computer::Computer;

/// The board is five cells wide and three high.
pub const DESK_COLUMNS: u8 = 5;
pub const DESK_ROWS: u8 = 3;

/// A cell of the desk's board. Only a cell on the board can be made.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Cell {
    column: u8,
    row: u8,
}

impl Cell {
    /// The middle of the board, where this computer stands on a new desk.
    pub const MIDDLE: Self = Self { column: 2, row: 1 };

    /// `None` outside the board.
    pub fn new(column: u8, row: u8) -> Option<Self> {
        (column < DESK_COLUMNS && row < DESK_ROWS).then_some(Self { column, row })
    }

    pub fn column(self) -> u8 {
        self.column
    }

    pub fn row(self) -> u8 {
        self.row
    }
}

/// A computer on the desk, and its cell.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Placed {
    pub computer: Computer,
    pub cell: Cell,
}

/// The layout every computer shares: which computer stands in which cell. A new desk holds only this computer, in
/// the middle of the board.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Desk {
    placed: Vec<Placed>,
}

impl Desk {
    pub fn new(this_computer: Computer) -> Self {
        Self {
            placed: vec![Placed {
                computer: this_computer,
                cell: Cell::MIDDLE,
            }],
        }
    }

    pub fn placed(&self) -> &[Placed] {
        &self.placed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::computer::{ComputerId, ComputerName, Os};
    use proptest::prelude::*;

    #[test]
    fn a_new_desk_holds_only_this_computer_in_the_middle() {
        let this_computer = Computer {
            id: ComputerId::from_claim("me").expect("a test id is valid"),
            name: ComputerName::from_claim("studio-mac").expect("a test name is valid"),
            os: Os::Mac,
        };

        let desk = Desk::new(this_computer.clone());

        assert_eq!(
            desk.placed(),
            [Placed {
                computer: this_computer,
                cell: Cell::new(2, 1).expect("the middle is on the board"),
            }]
        );
        assert_eq!(Cell::MIDDLE, Cell::new(2, 1).expect("on the board"));
    }

    proptest! {
        #[test]
        fn a_cell_is_made_only_on_the_board(column in 0..=u8::MAX, row in 0..=u8::MAX) {
            let cell = Cell::new(column, row);

            prop_assert_eq!(cell.is_some(), column < 5 && row < 3);
            if let Some(cell) = cell {
                prop_assert_eq!((cell.column(), cell.row()), (column, row));
            }
        }
    }
}
