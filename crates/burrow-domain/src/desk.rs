use serde::{Deserialize, Serialize};

use crate::computer::{Computer, ComputerId};
use crate::input::Edge;

/// The board is five cells wide and three high.
pub const DESK_COLUMNS: u8 = 5;
pub const DESK_ROWS: u8 = 3;

/// A cell of the desk's board. Only a cell on the board can be made.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(try_from = "(u8, u8)", into = "(u8, u8)")]
pub struct Cell {
    column: u8,
    row: u8,
}

/// Read back as its column and row, only on the board: what is read may come from another process.
impl TryFrom<(u8, u8)> for Cell {
    type Error = &'static str;

    fn try_from((column, row): (u8, u8)) -> Result<Self, Self::Error> {
        Self::new(column, row).ok_or("a cell off the board")
    }
}

impl From<Cell> for (u8, u8) {
    fn from(cell: Cell) -> Self {
        (cell.column, cell.row)
    }
}

impl Cell {
    /// The middle of the board, where this computer always stands on its own desk.
    pub const MIDDLE: Self = Self { column: 2, row: 1 };

    /// `None` outside the board.
    pub fn new(column: u8, row: u8) -> Option<Self> {
        (column < DESK_COLUMNS && row < DESK_ROWS).then_some(Self { column, row })
    }

    /// The cell at a place that may be past the board.
    fn on_board((column, row): (i16, i16)) -> Option<Self> {
        Self::new(u8::try_from(column).ok()?, u8::try_from(row).ok()?)
    }

    pub fn column(self) -> u8 {
        self.column
    }

    pub fn row(self) -> u8 {
        self.row
    }

    /// The cell across the middle from this one: where a computer that stands here on another computer's desk sees that
    /// computer on its own. Right there is left here, above there is below here. Always on the board, as the board is
    /// as wide on both sides of the middle.
    #[must_use]
    pub fn mirrored(self) -> Self {
        Self {
            column: 2 * Self::MIDDLE.column - self.column,
            row: 2 * Self::MIDDLE.row - self.row,
        }
    }

    /// The adjacent cell on this side, if the board continues there.
    fn toward(self, edge: Edge) -> Option<Self> {
        match edge {
            Edge::Left => Self::new(self.column.checked_sub(1)?, self.row),
            Edge::Right => Self::new(self.column + 1, self.row),
            Edge::Top => Self::new(self.column, self.row.checked_sub(1)?),
            Edge::Bottom => Self::new(self.column, self.row + 1),
        }
    }
}

/// Which way a join runs from its first computer: to the one on its right, or to the one below.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Toward {
    Right,
    Down,
}

/// Two computers next to each other on the desk, from the left or upper one: where the cursor will cross between
/// them. Only a desk makes one, so its cells are always on the board and both hold a computer.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Join {
    from: Cell,
    toward: Toward,
}

impl Join {
    pub fn from(self) -> Cell {
        self.from
    }

    pub fn toward(self) -> Toward {
        self.toward
    }

    /// The cell of the computer it runs to.
    pub fn to(self) -> Cell {
        match self.toward {
            Toward::Right => Cell {
                column: self.from.column + 1,
                row: self.from.row,
            },
            Toward::Down => Cell {
                column: self.from.column,
                row: self.from.row + 1,
            },
        }
    }
}

/// A computer on the desk, its cell, and which of the two computers arranges where they stand (`PLAN.md` §1).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Placed {
    pub computer: Computer,
    pub cell: Cell,
    pub arranger: Arranger,
}

/// Which computer arranges two paired computers: the one whose user placed the other. The other shows it in the
/// mirrored cell and cannot move it, only end the pairing. This computer arranges its own place, and any computer it
/// placed itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Arranger {
    #[default]
    ThisComputer,
    /// The computer itself placed this one, so its desk decides and this one mirrors it.
    Other,
}

/// Where a computer that arranges the two stands once it asked for a cell of this desk.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Followed {
    /// In the cell it asked for: the two desks agree.
    AsAsked(Cell),
    /// The cell it asked for holds another computer, `by`, so it stands in `stands`: the two desks disagree until
    /// the person takes `by` off, or moves the pair on the computer that arranges it.
    Taken { stands: Cell, by: ComputerId },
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
                arranger: Arranger::ThisComputer,
            }],
        }
    }

    pub fn placed(&self) -> &[Placed] {
        &self.placed
    }

    /// Every computer on the desk but this one.
    pub fn others(&self) -> impl Iterator<Item = &Placed> {
        self.placed
            .iter()
            .filter(|placed| placed.computer.id != self.this_computer)
    }

    /// The computer in a cell, if any.
    pub fn at(&self, cell: Cell) -> Option<&Placed> {
        self.placed.iter().find(|placed| placed.cell == cell)
    }

    /// Every pair of computers side by side, in the order the desk holds them: for each computer, the one on its
    /// right and then the one below it.
    pub fn joins(&self) -> Vec<Join> {
        self.placed
            .iter()
            .flat_map(|placed| {
                [Toward::Right, Toward::Down].map(|toward| Join {
                    from: placed.cell,
                    toward,
                })
            })
            .filter(|join| {
                Cell::new(join.to().column, join.to().row).is_some_and(|to| self.at(to).is_some())
            })
            .collect()
    }

    /// The desk as it was kept: this computer in the middle, under the name it has now, then every other kept computer
    /// that still fits. A desk kept by an earlier build may have this computer elsewhere: every cell moves by as much as
    /// brings it to the middle, and one pushed past the board goes to the free cell nearest the edge it went past. A kept
    /// desk comes from a file, so a computer in it twice, or two in one cell, are left out rather than believed.
    pub fn restore(this_computer: Computer, kept: Vec<Placed>) -> Self {
        let this_cell = kept
            .iter()
            .find(|placed| placed.computer.id == this_computer.id)
            .map_or(Cell::MIDDLE, |placed| placed.cell);
        let shift = (
            i16::from(Cell::MIDDLE.column) - i16::from(this_cell.column),
            i16::from(Cell::MIDDLE.row) - i16::from(this_cell.row),
        );
        let mut desk = Self::new(this_computer);
        let mut past_the_board = Vec::new();
        for placed in kept {
            if placed.computer.id == desk.this_computer || desk.holds(&placed.computer.id) {
                continue;
            }
            let wanted = (
                i16::from(placed.cell.column) + shift.0,
                i16::from(placed.cell.row) + shift.1,
            );
            match Cell::on_board(wanted) {
                Some(cell) => {
                    desk.place_as(placed.computer, cell, placed.arranger);
                }
                None => past_the_board.push((placed, wanted)),
            }
        }
        // Last, so that they take no cell a computer kept on the board stands in.
        for (placed, wanted) in past_the_board {
            if !desk.holds(&placed.computer.id) {
                desk.place_near(placed.computer, wanted, placed.arranger);
            }
        }
        desk
    }

    /// The computer on the desk with this id, and its cell.
    pub fn find(&self, id: &ComputerId) -> Option<&Placed> {
        self.placed.iter().find(|placed| &placed.computer.id == id)
    }

    /// The computer in the cell next to `of`'s on the `edge` side: where the pointer goes when it crosses that edge. None
    /// past the board, beside an empty cell, or when `of` is not on the desk.
    pub fn neighbour(&self, of: &ComputerId, edge: Edge) -> Option<&Placed> {
        self.at(self.find(of)?.cell.toward(edge)?)
    }

    /// Whether the computer is on the desk.
    pub fn holds(&self, id: &ComputerId) -> bool {
        self.find(id).is_some()
    }

    /// Puts a computer in a free cell. A computer stands on the desk once and a cell holds one computer, so when
    /// either is taken nothing changes. Whether it was placed.
    pub fn place(&mut self, computer: Computer, cell: Cell) -> bool {
        self.place_as(computer, cell, Arranger::ThisComputer)
    }

    fn place_as(&mut self, computer: Computer, cell: Cell, arranger: Arranger) -> bool {
        if self.holds(&computer.id) || self.placed.iter().any(|placed| placed.cell == cell) {
            return false;
        }
        self.placed.push(Placed {
            computer,
            cell,
            arranger,
        });
        true
    }

    /// Puts a computer the user trusted by its key, with no cell chosen for it, in the free cell nearest the right of
    /// this computer: where a second screen most often stands. This desk arranges the two. Where it went; none when it
    /// is on the desk already or no cell is free.
    pub fn place_beside(&mut self, computer: Computer) -> Option<Cell> {
        if self.holds(&computer.id) {
            return None;
        }
        let right = (
            i16::from(Cell::MIDDLE.column) + 1,
            i16::from(Cell::MIDDLE.row),
        );
        self.place_near(computer, right, Arranger::ThisComputer)
    }

    /// Who arranges where a computer on the desk stands.
    pub fn arranger_of(&self, id: &ComputerId) -> Option<Arranger> {
        self.find(id).map(|placed| placed.arranger)
    }

    /// Hands the arranging of a computer on the desk to it, or takes it back. Whether it changed.
    pub fn set_arranger(&mut self, id: &ComputerId, arranger: Arranger) -> bool {
        match self
            .placed
            .iter_mut()
            .find(|placed| &placed.computer.id == id)
        {
            Some(placed)
                if placed.computer.id != self.this_computer && placed.arranger != arranger =>
            {
                placed.arranger = arranger;
                true
            }
            Some(_) | None => false,
        }
    }

    /// Shows a computer that arranges the two in the cell it asks for, `cell`, which is the mirror of where it has this
    /// one. It is placed when it is not on the desk yet, and moved when it is. When another computer stands in that cell,
    /// it is not put there, and the answer says so, since the two desks then disagree: one already on the desk stays
    /// where it stood, and one new to it, whose user has just trusted it, goes to the free cell nearest the one asked.
    /// None for this computer, or for a new one when no cell is free.
    pub fn follow(&mut self, computer: Computer, cell: Cell) -> Option<Followed> {
        if computer.id == self.this_computer {
            return None;
        }
        let taken_by = self
            .at(cell)
            .filter(|placed| placed.computer.id != computer.id)
            .map(|placed| placed.computer.id.clone());
        if let Some(at) = self
            .placed
            .iter()
            .position(|placed| placed.computer.id == computer.id)
        {
            let placed = &mut self.placed[at];
            placed.arranger = Arranger::Other;
            if let Some(by) = taken_by {
                return Some(Followed::Taken {
                    stands: placed.cell,
                    by,
                });
            }
            placed.cell = cell;
            return Some(Followed::AsAsked(cell));
        }
        match taken_by {
            Some(by) => {
                let stands = self.nearest_free(cell)?;
                self.place_as(computer, stands, Arranger::Other)
                    .then_some(Followed::Taken { stands, by })
            }
            None => self
                .place_as(computer, cell, Arranger::Other)
                .then_some(Followed::AsAsked(cell)),
        }
    }

    /// Another computer on the desk with the name and the system `computer` has: maybe the same computer under a key it
    /// had before, maybe not, as a name proves nothing. Never this computer, nor `computer` itself.
    pub fn namesake(&self, computer: &Computer) -> Option<&Placed> {
        self.placed.iter().find(|placed| {
            placed.computer.id != self.this_computer
                && placed.computer.id != computer.id
                && placed.computer.name == computer.name
                && placed.computer.os == computer.os
        })
    }

    /// Places a computer in the free cell nearest to `wanted`, which may be past the board. Where it went.
    fn place_near(
        &mut self,
        computer: Computer,
        wanted: (i16, i16),
        arranger: Arranger,
    ) -> Option<Cell> {
        let cell = self.nearest_free_to(wanted)?;
        self.place_as(computer, cell, arranger).then_some(cell)
    }

    /// The free cell nearest to `wanted`, and of those, the one nearest this computer, then the first in reading order.
    fn nearest_free(&self, wanted: Cell) -> Option<Cell> {
        self.nearest_free_to((i16::from(wanted.column), i16::from(wanted.row)))
    }

    fn nearest_free_to(&self, wanted: (i16, i16)) -> Option<Cell> {
        let middle = (i16::from(Cell::MIDDLE.column), i16::from(Cell::MIDDLE.row));
        (0..DESK_ROWS)
            .flat_map(|row| (0..DESK_COLUMNS).map(move |column| Cell { column, row }))
            .filter(|cell| self.at(*cell).is_none())
            .min_by_key(|cell| {
                let at = (i16::from(cell.column), i16::from(cell.row));
                (steps(at, wanted), steps(at, middle))
            })
    }

    /// Moves a placed computer to a different cell. An occupant takes the moving computer's old cell. This computer
    /// stays in the middle, so it never moves, and no other takes its cell.
    pub fn move_to(&mut self, id: &ComputerId, cell: Cell) -> bool {
        if *id == self.this_computer || cell == Cell::MIDDLE {
            return false;
        }
        let Some(index) = self
            .placed
            .iter()
            .position(|placed| &placed.computer.id == id)
        else {
            return false;
        };
        let from = self.placed[index].cell;
        if cell == from {
            return false;
        }
        if let Some(other) = self.placed.iter_mut().find(|placed| placed.cell == cell) {
            other.cell = from;
        }
        self.placed[index].cell = cell;
        true
    }

    /// Moves one cell in the given direction if that cell is on the board and free.
    pub fn nudge(&mut self, id: &ComputerId, toward: Edge) -> bool {
        let Some(to) = self.find(id).and_then(|placed| placed.cell.toward(toward)) else {
            return false;
        };
        self.at(to).is_none() && self.move_to(id, to)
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

/// How many cells apart two places are, going along rows and columns.
fn steps(a: (i16, i16), b: (i16, i16)) -> u16 {
    a.0.abs_diff(b.0) + a.1.abs_diff(b.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::computer::{ComputerId, ComputerName, Os};

    use proptest::prelude::*;

    #[test]
    fn a_computer_trusted_by_its_key_stands_right_of_this_one_or_in_the_nearest_free_cell() {
        let computer = |id: &str| Computer {
            id: ComputerId::from_claim(id).expect("a test id is valid"),
            name: ComputerName::from_claim(id).expect("a test name is valid"),
            os: Os::Windows,
        };
        let mut desk = Desk::new(computer("me"));

        assert_eq!(desk.place_beside(computer("pc")), Cell::new(3, 1));
        assert_eq!(
            desk.arranger_of(&computer("pc").id),
            Some(Arranger::ThisComputer)
        );
        assert_eq!(
            desk.place_beside(computer("pc")),
            None,
            "on the desk already"
        );
        assert_eq!(
            desk.place_beside(computer("air")),
            Cell::new(3, 0),
            "one step from the right of the middle, then nearest the middle, then in reading order"
        );
    }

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
                arranger: Arranger::ThisComputer,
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
    fn moving_to_a_free_cell_leaves_the_old_one_empty() {
        let mut desk = Desk::restore(computer("me"), vec![kept("air", 3, 1)]);

        assert!(desk.move_to(&computer("air").id, cell(0, 2)));
        assert_eq!(desk.placed(), [kept("me", 2, 1), kept("air", 0, 2)]);
        assert_eq!(desk.at(cell(3, 1)), None);
    }

    #[test]
    fn this_computer_stays_in_the_middle_and_nobody_takes_its_cell() {
        let mut desk = Desk::restore(computer("me"), vec![kept_air()]);
        let before = desk.clone();

        assert!(!desk.move_to(&computer("me").id, cell(0, 2)));
        assert!(!desk.move_to(&computer("air").id, Cell::MIDDLE));
        for toward in Edge::ALL {
            assert!(!desk.nudge(&computer("me").id, toward));
        }
        assert_eq!(desk, before);
    }

    #[test]
    fn moving_onto_another_computer_swaps_their_cells() {
        let mut desk = Desk::restore(computer("me"), vec![kept("air", 4, 0), kept("pi", 0, 2)]);

        assert!(desk.move_to(&computer("pi").id, cell(4, 0)));
        assert_eq!(
            desk.placed(),
            [kept("me", 2, 1), kept("air", 0, 2), kept("pi", 4, 0)]
        );
    }

    #[test]
    fn moving_to_the_same_cell_or_moving_an_absent_computer_changes_nothing() {
        let mut desk = Desk::new(computer("me"));

        assert!(!desk.move_to(&computer("me").id, Cell::MIDDLE));
        assert!(!desk.move_to(&computer("absent").id, Cell::MIDDLE));
        assert_eq!(desk.placed(), [kept("me", 2, 1)]);
    }

    #[test]
    fn another_computer_can_be_nudged_one_cell_in_each_direction() {
        for (toward, column, row) in [
            (Edge::Left, 0, 0),
            (Edge::Right, 2, 0),
            (Edge::Bottom, 1, 1),
        ] {
            let mut desk = Desk::restore(computer("me"), vec![kept("air", 1, 0)]);

            assert!(desk.nudge(&computer("air").id, toward));
            assert_eq!(desk.placed(), [kept("me", 2, 1), kept("air", column, row)]);
        }
    }

    #[test]
    fn nudging_cannot_swap_computers_or_take_one_past_the_board() {
        let mut desk = Desk::restore(
            computer("me"),
            vec![kept("air", 0, 0), kept("pi", 4, 2), kept("near", 1, 0)],
        );
        let before = desk.clone();

        for (key, toward) in [
            ("air", Edge::Right),
            ("air", Edge::Left),
            ("air", Edge::Top),
            ("pi", Edge::Right),
            ("pi", Edge::Bottom),
            ("absent", Edge::Left),
        ] {
            assert!(!desk.nudge(&computer(key).id, toward));
            assert_eq!(desk, before);
        }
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
        assert_eq!(
            desk.at(cell(3, 1)).map(|placed| &placed.computer.id),
            Some(&computer("air").id)
        );
        assert_eq!(desk.at(cell(0, 0)), None);
        assert!(desk.holds(&computer("air").id));
        assert!(!desk.holds(&computer("pi").id));
    }

    #[test]
    fn a_computer_on_the_desk_is_found_by_its_id() {
        let mut desk = Desk::new(computer("me"));
        desk.place(computer("air"), cell(3, 1));

        let this_computer = desk
            .find(&computer("me").id)
            .expect("this computer is on its desk");
        let placed = desk.find(&computer("air").id).expect("air was placed");

        assert_eq!(this_computer.cell, Cell::MIDDLE);
        assert_eq!(placed.cell, cell(3, 1));
        assert_eq!(desk.find(&computer("pi").id), None);
    }

    #[test]
    fn the_neighbour_on_each_side_is_the_computer_in_the_next_cell() {
        let mut desk = Desk::new(computer("me"));
        desk.place(computer("left"), cell(1, 1));
        desk.place(computer("right"), cell(3, 1));
        desk.place(computer("top"), cell(2, 0));
        desk.place(computer("bottom"), cell(2, 2));
        let me = computer("me").id;

        let seen = Edge::ALL.map(|edge| {
            desk.neighbour(&me, edge)
                .map(|placed| placed.computer.id.as_str())
        });

        assert_eq!(
            seen,
            [Some("left"), Some("right"), Some("top"), Some("bottom")]
        );
    }

    #[test]
    fn past_the_board_or_beside_an_empty_cell_there_is_no_neighbour() {
        let mut desk = Desk::new(computer("me"));
        desk.place(computer("corner"), cell(0, 0));
        desk.place(computer("far"), cell(4, 2));
        let (corner, far, me) = (computer("corner").id, computer("far").id, computer("me").id);

        assert_eq!(desk.neighbour(&corner, Edge::Left), None, "past the board");
        assert_eq!(desk.neighbour(&corner, Edge::Top), None, "past the board");
        assert_eq!(desk.neighbour(&far, Edge::Right), None, "past the board");
        assert_eq!(desk.neighbour(&far, Edge::Bottom), None, "past the board");
        assert_eq!(desk.neighbour(&me, Edge::Left), None, "an empty cell");
        assert_eq!(desk.neighbour(&corner, Edge::Right), None, "an empty cell");
    }

    #[test]
    fn a_computer_not_on_the_desk_has_no_neighbour() {
        let mut desk = Desk::new(computer("me"));
        desk.place(computer("air"), cell(3, 1));

        for edge in Edge::ALL {
            assert_eq!(desk.neighbour(&computer("ghost").id, edge), None);
        }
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

    fn kept(key: &str, column: u8, row: u8) -> Placed {
        Placed {
            computer: computer(key),
            cell: cell(column, row),
            arranger: Arranger::ThisComputer,
        }
    }

    fn kept_arranged_there(key: &str, column: u8, row: u8) -> Placed {
        Placed {
            arranger: Arranger::Other,
            ..kept(key, column, row)
        }
    }

    #[test]
    fn a_kept_desk_comes_back_as_it_was() {
        let kept = vec![kept("me", 2, 1), kept("air", 3, 1), kept("pi", 0, 2)];

        let desk = Desk::restore(computer("me"), kept.clone());

        assert_eq!(desk.placed(), kept);
    }

    #[test]
    fn a_desk_kept_with_this_computer_elsewhere_moves_so_it_stands_in_the_middle() {
        let mut renamed = computer("me");
        renamed.name = ComputerName::from_claim("studio-mac").expect("a test name is valid");
        let on_file = vec![kept("air", 1, 0), kept("me", 0, 0), kept("pi", 0, 1)];

        let desk = Desk::restore(renamed.clone(), on_file);

        assert_eq!(
            desk.placed(),
            [
                Placed {
                    computer: renamed,
                    cell: Cell::MIDDLE,
                    arranger: Arranger::ThisComputer,
                },
                kept("air", 3, 1),
                kept("pi", 2, 2),
            ],
            "every cell moved two right and one down"
        );
    }

    #[test]
    fn a_computer_moved_past_the_board_goes_to_the_free_cell_nearest_where_it_would_be() {
        // This computer kept at the top left: moving it to the middle takes the bottom right two cells past the board.
        let on_file = vec![kept("me", 0, 0), kept("far", 4, 2), kept("near", 4, 1)];

        let desk = Desk::restore(computer("me"), on_file);

        let seen: Vec<_> = desk
            .placed()
            .iter()
            .map(|placed| (placed.computer.id.as_str().to_owned(), placed.cell))
            .collect();
        assert_eq!(
            seen,
            [
                ("me".to_owned(), Cell::MIDDLE),
                ("far".to_owned(), cell(4, 2)),
                ("near".to_owned(), cell(4, 1)),
            ],
            "far would be at (6, 3) and near at (6, 2); of the free cells three steps from (6, 2), (4, 1) is read first"
        );
    }

    #[test]
    fn who_arranges_is_kept() {
        let kept = vec![kept("me", 2, 1), kept_arranged_there("air", 3, 1)];

        let desk = Desk::restore(computer("me"), kept.clone());

        assert_eq!(desk.placed(), kept);
        assert_eq!(desk.arranger_of(&computer("air").id), Some(Arranger::Other));
        assert_eq!(
            desk.arranger_of(&computer("me").id),
            Some(Arranger::ThisComputer)
        );
        assert_eq!(desk.arranger_of(&computer("pi").id), None);
    }

    #[test]
    fn a_cell_mirrored_is_across_the_middle() {
        assert_eq!(
            cell(3, 1).mirrored(),
            cell(1, 1),
            "right there is left here"
        );
        assert_eq!(
            cell(2, 0).mirrored(),
            cell(2, 2),
            "above there is below here"
        );
        assert_eq!(cell(0, 0).mirrored(), cell(4, 2));
        assert_eq!(Cell::MIDDLE.mirrored(), Cell::MIDDLE);
    }

    #[test]
    fn a_computer_that_arranges_is_shown_where_it_asks() {
        let mut desk = Desk::new(computer("me"));

        assert_eq!(
            desk.follow(computer("air"), cell(1, 1)),
            Some(Followed::AsAsked(cell(1, 1)))
        );
        assert_eq!(
            desk.placed(),
            [kept("me", 2, 1), kept_arranged_there("air", 1, 1)]
        );

        assert_eq!(
            desk.follow(computer("air"), cell(2, 0)),
            Some(Followed::AsAsked(cell(2, 0))),
            "moved"
        );
        assert_eq!(
            desk.placed(),
            [kept("me", 2, 1), kept_arranged_there("air", 2, 0)]
        );
    }

    #[test]
    fn a_new_computer_that_asks_for_a_taken_cell_goes_to_the_nearest_free_one_and_says_whose_it_is()
    {
        let mut desk = Desk::restore(computer("me"), vec![kept("pi", 1, 1)]);

        let followed = desk.follow(computer("air"), cell(1, 1));

        // (0, 1), (1, 0) and (1, 2) are a step from (1, 1); (1, 0) and (1, 2) are nearer the middle, and (1, 0) is read
        // first.
        assert_eq!(
            followed,
            Some(Followed::Taken {
                stands: cell(1, 0),
                by: computer("pi").id,
            })
        );
        assert_eq!(desk.arranger_of(&computer("air").id), Some(Arranger::Other));
        assert_eq!(
            desk.find(&computer("pi").id).map(|placed| placed.cell),
            Some(cell(1, 1)),
            "the computer in the way stays"
        );
    }

    #[test]
    fn a_computer_on_the_desk_that_asks_for_a_taken_cell_stays_where_it_stood() {
        let mut desk = Desk::restore(
            computer("me"),
            vec![kept_arranged_there("air", 3, 1), kept("pi", 2, 0)],
        );
        let before = desk.clone();

        let followed = desk.follow(computer("air"), cell(2, 0));

        assert_eq!(
            followed,
            Some(Followed::Taken {
                stands: cell(3, 1),
                by: computer("pi").id,
            })
        );
        assert_eq!(desk, before, "nothing moved");
    }

    #[test]
    fn a_computer_that_asks_for_the_middle_is_told_this_computer_stands_there() {
        let mut desk = Desk::restore(computer("me"), vec![kept_arranged_there("air", 3, 1)]);

        assert_eq!(
            desk.follow(computer("air"), Cell::MIDDLE),
            Some(Followed::Taken {
                stands: cell(3, 1),
                by: computer("me").id,
            })
        );
    }

    #[test]
    fn a_computer_already_placed_here_hands_its_arranging_over_when_it_arranges() {
        let mut desk = Desk::restore(computer("me"), vec![kept("air", 3, 1)]);

        assert_eq!(
            desk.follow(computer("air"), cell(3, 1)),
            Some(Followed::AsAsked(cell(3, 1)))
        );
        assert_eq!(desk.arranger_of(&computer("air").id), Some(Arranger::Other));
        assert!(desk.set_arranger(&computer("air").id, Arranger::ThisComputer));
        assert!(
            !desk.set_arranger(&computer("air").id, Arranger::ThisComputer),
            "already"
        );
        assert!(
            !desk.set_arranger(&computer("me").id, Arranger::Other),
            "this computer arranges itself"
        );
    }

    #[test]
    fn a_full_desk_shows_no_more_computers_that_arrange() {
        let mut desk = Desk::new(computer("me"));
        for row in 0..DESK_ROWS {
            for column in 0..DESK_COLUMNS {
                desk.place(computer(&format!("c{column}{row}")), cell(column, row));
            }
        }

        assert_eq!(desk.follow(computer("late"), cell(0, 0)), None);
    }

    fn named(key: &str, name: &str, os: Os) -> Computer {
        Computer {
            id: ComputerId::from_claim(key).expect("a test id is valid"),
            name: ComputerName::from_claim(name).expect("a test name is valid"),
            os,
        }
    }

    fn on_desk(computer: Computer, column: u8, row: u8, arranger: Arranger) -> Placed {
        Placed {
            computer,
            cell: cell(column, row),
            arranger,
        }
    }

    #[test]
    fn a_namesake_has_the_same_name_and_system_and_another_id() {
        let new_key = named("new", "macpro-xiyo", Os::Mac);
        let desk = Desk::restore(
            named("me", "butterbook", Os::Mac),
            vec![
                on_desk(named("air", "air", Os::Mac), 0, 0, Arranger::ThisComputer),
                on_desk(
                    named("pc", "macpro-xiyo", Os::Windows),
                    4,
                    2,
                    Arranger::ThisComputer,
                ),
                on_desk(
                    named("old", "macpro-xiyo", Os::Mac),
                    1,
                    1,
                    Arranger::ThisComputer,
                ),
            ],
        );

        assert_eq!(
            desk.namesake(&new_key)
                .map(|placed| placed.computer.id.as_str()),
            Some("old"),
            "a name on another system is another computer"
        );
        assert_eq!(
            desk.namesake(&named("old", "macpro-xiyo", Os::Mac))
                .map(|placed| placed.computer.id.as_str()),
            None,
            "a computer is not its own namesake"
        );
        assert_eq!(
            desk.namesake(&named("twin", "butterbook", Os::Mac)),
            None,
            "this computer is nobody's namesake"
        );
        assert_eq!(desk.namesake(&named("new", "mini", Os::Mac)), None);
    }

    /// Two Macs paired with desks that disagreed (#66). macpro-xiyo has butterbook at its right, so butterbook is asked
    /// to show it at its left, (1, 1); there stands macpro-xiyo under the key it had before.
    #[test]
    fn an_old_key_in_the_mirrored_cell_keeps_the_new_key_out_until_it_is_taken_off() {
        let old = named("old", "macpro-xiyo", Os::Mac);
        let new = named("new", "macpro-xiyo", Os::Mac);
        let mut desk = Desk::restore(
            named("me", "butterbook", Os::Mac),
            vec![
                on_desk(old.clone(), 1, 1, Arranger::Other),
                on_desk(named("air", "air", Os::Mac), 0, 0, Arranger::ThisComputer),
            ],
        );

        assert_eq!(
            desk.follow(new.clone(), cell(3, 1).mirrored()),
            Some(Followed::Taken {
                stands: cell(1, 0),
                by: old.id.clone(),
            })
        );
        assert_eq!(
            desk.namesake(&new).map(|placed| &placed.computer.id),
            Some(&old.id)
        );

        assert!(desk.remove(&old.id));
        assert_eq!(
            desk.follow(new.clone(), cell(3, 1).mirrored()),
            Some(Followed::AsAsked(cell(1, 1)))
        );
        assert_eq!(
            desk.neighbour(&named("me", "butterbook", Os::Mac).id, Edge::Left)
                .map(|placed| &placed.computer.id),
            Some(&new.id)
        );
    }

    fn kept_air() -> Placed {
        kept("air", 3, 1)
    }

    #[test]
    fn a_kept_desk_without_this_computer_puts_it_in_the_middle() {
        let desk = Desk::restore(computer("me"), vec![kept_air()]);

        assert_eq!(
            desk.placed(),
            [
                Placed {
                    computer: computer("me"),
                    cell: Cell::MIDDLE,
                    arranger: Arranger::ThisComputer,
                },
                kept_air(),
            ]
        );
        assert_eq!(
            Desk::restore(computer("me"), vec![]),
            Desk::new(computer("me"))
        );
    }

    #[test]
    fn kept_computers_that_clash_are_left_out() {
        let kept = vec![
            kept("air", 3, 1),
            kept("pi", 3, 1),
            kept("air", 4, 1),
            kept("me", 1, 1),
            kept("me", 0, 0),
            kept("win", 1, 1),
            kept("mini", 4, 2),
        ];

        let desk = Desk::restore(computer("me"), kept);

        let seen: Vec<_> = desk
            .placed()
            .iter()
            .map(|placed| (placed.computer.id.as_str().to_owned(), placed.cell))
            .collect();
        assert_eq!(
            seen,
            [
                ("me".to_owned(), Cell::MIDDLE),
                ("air".to_owned(), cell(4, 1)),
                ("mini".to_owned(), cell(4, 2)),
            ],
            "everything one to the right; the same cell twice, the same computer twice, and another in this \
             computer's cell are out, and mini, past the board, goes to the nearest free cell"
        );
    }

    #[test]
    fn computers_side_by_side_are_joined_right_and_down() {
        let mut desk = Desk::new(computer("me"));
        desk.place(computer("right"), cell(3, 1));
        desk.place(computer("below"), cell(2, 2));

        let joins = desk.joins();

        let seen: Vec<_> = joins
            .iter()
            .map(|join| (join.from(), join.toward(), join.to()))
            .collect();
        assert_eq!(
            seen,
            [
                (cell(2, 1), Toward::Right, cell(3, 1)),
                (cell(2, 1), Toward::Down, cell(2, 2)),
            ]
        );
    }

    #[test]
    fn computers_apart_or_on_a_slant_are_not_joined() {
        let mut desk = Desk::new(computer("me"));
        desk.place(computer("far"), cell(4, 0));
        desk.place(computer("left-below"), cell(0, 2));
        desk.place(computer("slant"), cell(3, 2));

        assert_eq!(desk.joins(), []);
    }

    proptest! {
        #[test]
        fn a_restored_desk_holds_this_computer_once_and_no_cell_twice(
            tries in proptest::collection::vec((0u8..6, 0u8..5, 0u8..3), 0..20)
        ) {
            // Key 0 is this computer, so it is in some kept desks and not in others.
            let on_file: Vec<Placed> = tries
                .into_iter()
                .map(|(key, column, row)| kept(&format!("c{key}"), column, row))
                .collect();
            let desk = Desk::restore(computer("c0"), on_file);

            let cells: Vec<_> = desk.placed().iter().map(|placed| placed.cell).collect();
            let ids: Vec<_> = desk.placed().iter().map(|placed| &placed.computer.id).collect();
            for (at, cell) in cells.iter().enumerate() {
                prop_assert!(!cells[..at].contains(cell), "one cell, two computers");
                prop_assert!(!ids[..at].contains(&ids[at]), "one computer, twice");
            }
            prop_assert_eq!(ids[0], &computer("c0").id, "this computer comes first");
            prop_assert_eq!(cells[0], Cell::MIDDLE, "in the middle");
            prop_assert_eq!(ids.iter().filter(|id| ***id == computer("c0").id).count(), 1);
        }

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
        fn every_join_runs_between_two_neighbours_on_the_desk(
            tries in proptest::collection::vec((0u8..6, 0u8..5, 0u8..3), 0..20)
        ) {
            let mut desk = Desk::new(computer("me"));
            for (key, column, row) in tries {
                if let Some(cell) = Cell::new(column, row) {
                    desk.place(computer(&format!("c{key}")), cell);
                }
            }

            let joins = desk.joins();

            for join in &joins {
                let (from, to) = (join.from(), join.to());
                prop_assert!(desk.at(from).is_some() && desk.at(to).is_some());
                match join.toward() {
                    Toward::Right => prop_assert_eq!((to.column(), to.row()), (from.column() + 1, from.row())),
                    Toward::Down => prop_assert_eq!((to.column(), to.row()), (from.column(), from.row() + 1)),
                }
            }
            let neighbours = desk.placed().iter().map(|placed| placed.cell).map(|cell| {
                let right = Cell::new(cell.column() + 1, cell.row()).and_then(|next| desk.at(next));
                let below = Cell::new(cell.column(), cell.row() + 1).and_then(|next| desk.at(next));
                usize::from(right.is_some()) + usize::from(below.is_some())
            }).sum::<usize>();
            prop_assert_eq!(joins.len(), neighbours, "every pair once");
            for (at, join) in joins.iter().enumerate() {
                prop_assert!(!joins[..at].contains(join), "a join twice");
            }
        }

        #[test]
        fn following_never_puts_two_computers_in_one_cell_nor_moves_one_that_is_in_the_way(
            kept_cells in proptest::collection::vec((0u8..6, 0u8..5, 0u8..3), 0..12),
            asks in proptest::collection::vec((0u8..3, 0u8..5, 0u8..3), 1..10)
        ) {
            let on_file: Vec<Placed> = kept_cells
                .into_iter()
                .map(|(key, column, row)| kept(&format!("c{key}"), column, row))
                .collect();
            let mut desk = Desk::restore(computer("me"), on_file);

            for (key, column, row) in asks {
                let Some(asked) = Cell::new(column, row) else { continue };
                let before = desk.clone();
                let followed = desk.follow(computer(&format!("a{key}")), asked);

                let cells: Vec<_> = desk.placed().iter().map(|placed| placed.cell).collect();
                for (at, cell) in cells.iter().enumerate() {
                    prop_assert!(!cells[..at].contains(cell), "one cell, two computers");
                }
                prop_assert_eq!(desk.find(&computer("me").id).map(|placed| placed.cell), Some(Cell::MIDDLE));
                for placed in before.placed().iter().filter(|placed| placed.computer.id != computer(&format!("a{key}")).id) {
                    prop_assert_eq!(desk.find(&placed.computer.id).map(|now| now.cell), Some(placed.cell), "only the one that follows moves");
                }
                match followed {
                    Some(Followed::AsAsked(cell)) => prop_assert_eq!(cell, asked),
                    Some(Followed::Taken { stands, by }) => {
                        prop_assert_ne!(stands, asked);
                        prop_assert_eq!(before.at(asked).map(|placed| &placed.computer.id), Some(&by));
                    }
                    None => prop_assert!(before.at(asked).is_some()),
                }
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
