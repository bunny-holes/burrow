use crate::computer::{Computer, ComputerId};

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
    this_computer: ComputerId,
    placed: Vec<Placed>,
}

impl Desk {
    pub fn new(this_computer: Computer) -> Self {
        Self {
            this_computer: this_computer.id.clone(),
            placed: vec![Placed {
                computer: this_computer,
                cell: Cell::MIDDLE,
            }],
        }
    }

    pub fn placed(&self) -> &[Placed] {
        &self.placed
    }

    /// Whether the computer is on the desk.
    pub fn holds(&self, id: &ComputerId) -> bool {
        self.placed.iter().any(|placed| &placed.computer.id == id)
    }

    /// Puts a computer in a free cell. A computer stands on the desk once and a cell holds one computer, so when
    /// either is taken nothing changes. Whether it was placed.
    pub fn place(&mut self, computer: Computer, cell: Cell) -> bool {
        if self.holds(&computer.id) || self.placed.iter().any(|placed| placed.cell == cell) {
            return false;
        }
        self.placed.push(Placed { computer, cell });
        true
    }

    /// Takes a computer off the desk; this computer never leaves its own desk. Whether it was taken off.
    pub fn remove(&mut self, id: &ComputerId) -> bool {
        if *id == self.this_computer {
            return false;
        }
        let before = self.placed.len();
        self.placed.retain(|placed| &placed.computer.id != id);
        self.placed.len() != before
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

    fn computer(key: &str) -> Computer {
        Computer {
            id: ComputerId::from_claim(key).expect("a test id is valid"),
            name: ComputerName::from_claim("pc").expect("a test name is valid"),
            os: Os::Mac,
        }
    }

    fn cell(column: u8, row: u8) -> Cell {
        Cell::new(column, row).expect("a test cell is on the board")
    }

    #[test]
    fn a_computer_goes_only_into_a_free_cell_and_only_once() {
        let mut desk = Desk::new(computer("me"));

        assert!(desk.place(computer("air"), cell(3, 1)));
        assert!(!desk.place(computer("pi"), cell(3, 1)), "the cell is taken");
        assert!(
            !desk.place(computer("pi"), Cell::MIDDLE),
            "this computer's cell"
        );
        assert!(
            !desk.place(computer("air"), cell(4, 1)),
            "already on the desk"
        );

        let cells: Vec<_> = desk.placed().iter().map(|placed| placed.cell).collect();
        assert_eq!(cells, [Cell::MIDDLE, cell(3, 1)]);
        assert!(desk.holds(&computer("air").id));
        assert!(!desk.holds(&computer("pi").id));
    }

    #[test]
    fn a_placed_computer_comes_off_but_this_computer_never_does() {
        let mut desk = Desk::new(computer("me"));
        desk.place(computer("air"), cell(3, 1));

        assert!(desk.remove(&computer("air").id));
        assert!(!desk.remove(&computer("air").id), "already off");
        assert!(!desk.remove(&computer("me").id), "this computer stays");

        assert_eq!(desk.placed().len(), 1);
        assert!(desk.holds(&computer("me").id));
    }

    proptest! {
        #[test]
        fn placing_never_puts_two_computers_in_one_cell_or_one_computer_twice(
            tries in proptest::collection::vec((0u8..6, 0u8..5, 0u8..3), 0..20)
        ) {
            let mut desk = Desk::new(computer("me"));

            for (key, column, row) in tries {
                if let Some(cell) = Cell::new(column, row) {
                    desk.place(computer(&format!("c{key}")), cell);
                }
                let cells: Vec<_> = desk.placed().iter().map(|placed| placed.cell).collect();
                let ids: Vec<_> = desk.placed().iter().map(|placed| &placed.computer.id).collect();
                for (at, cell) in cells.iter().enumerate() {
                    prop_assert!(!cells[..at].contains(cell), "one cell, two computers");
                    prop_assert!(!ids[..at].contains(&ids[at]), "one computer, twice");
                }
                prop_assert_eq!(
                    desk.placed().iter().find(|placed| placed.computer.id == computer("me").id).map(|placed| placed.cell),
                    Some(Cell::MIDDLE)
                );
            }
        }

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
