use crate::computer::{ComputerId, Nearby};
use crate::desk::Desk;

/// How many computers the shelf holds. Past that, a new one is not added: a busy or hostile network cannot grow it
/// without bound.
pub const SHELF_CAPACITY: usize = 64;

/// What the user made of a computer on the shelf.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Standing {
    /// Waiting to be placed or ignored.
    New,
    /// Greyed out and left in its place; it can be taken back.
    Ignored,
    /// On the desk: placed from the shelf, and placing can be undone.
    Placed,
}

/// A computer on the shelf, and what the user made of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OnShelf {
    pub nearby: Nearby,
    pub standing: Standing,
}

/// The computers heard nearby, in the order they were first heard. This computer is never on it.
#[derive(Clone, Debug)]
pub struct Shelf {
    this_computer: ComputerId,
    computers: Vec<Nearby>,
    /// Remembered while the app runs, so a computer that leaves and comes back is still ignored.
    ignored: Vec<ComputerId>,
}

/// What hearing a computer did to the shelf.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Heard {
    /// It was not on the shelf and now is.
    Added,
    /// It was on the shelf and something about it changed.
    Updated,
    /// It was on the shelf as it is.
    Unchanged,
    /// This computer, heard on its own network.
    ThisComputer,
    /// It was ignored before it left, and is back on the shelf, still ignored: no news.
    AddedIgnored,
    /// The shelf is full, so it was not added.
    Full,
}

impl Shelf {
    pub fn new(this_computer: ComputerId) -> Self {
        Self {
            this_computer,
            computers: Vec::new(),
            ignored: Vec::new(),
        }
    }

    /// In the order first heard, each with what the user made of it.
    pub fn computers(&self, desk: &Desk) -> Vec<OnShelf> {
        self.computers
            .iter()
            .map(|nearby| OnShelf {
                nearby: nearby.clone(),
                standing: self.standing_of(&nearby.computer.id, desk),
            })
            .collect()
    }

    /// The computers heard nearby, in the order first heard, borrowed: for a name in a log line.
    pub fn heard(&self) -> &[Nearby] {
        &self.computers
    }

    /// The computer on the shelf with this id, and what the user made of it.
    pub fn find(&self, id: &ComputerId, desk: &Desk) -> Option<OnShelf> {
        self.computers
            .iter()
            .find(|nearby| &nearby.computer.id == id)
            .map(|nearby| OnShelf {
                nearby: nearby.clone(),
                standing: self.standing_of(id, desk),
            })
    }

    /// Only the desk knows what it holds, so a computer is placed when the desk says so.
    fn standing_of(&self, id: &ComputerId, desk: &Desk) -> Standing {
        if desk.holds(id) {
            Standing::Placed
        } else if self.ignored.contains(id) {
            Standing::Ignored
        } else {
            Standing::New
        }
    }

    fn is_on_shelf(&self, id: &ComputerId) -> bool {
        self.computers.iter().any(|c| &c.computer.id == id)
    }

    /// Sets a new computer aside. Whether it changed: only a computer that is on the shelf and new can be ignored,
    /// so a placed one is not.
    pub fn ignore(&mut self, id: &ComputerId, desk: &Desk) -> bool {
        if !self.is_on_shelf(id) || self.ignored.contains(id) || desk.holds(id) {
            return false;
        }
        self.ignored.push(id.clone());
        true
    }

    /// Takes an ignored computer back, and the shelf forgets it was ignored. Whether it changed.
    pub fn restore(&mut self, id: &ComputerId) -> bool {
        if !self.is_on_shelf(id) {
            return false;
        }
        let before = self.ignored.len();
        self.ignored.retain(|ignored| ignored != id);
        self.ignored.len() != before
    }

    pub fn hear(&mut self, nearby: Nearby) -> Heard {
        if nearby.computer.id == self.this_computer {
            return Heard::ThisComputer;
        }
        if let Some(known) = self
            .computers
            .iter_mut()
            .find(|c| c.computer.id == nearby.computer.id)
        {
            if *known == nearby {
                return Heard::Unchanged;
            }
            *known = nearby;
            return Heard::Updated;
        }
        if self.computers.len() >= SHELF_CAPACITY {
            return Heard::Full;
        }
        let was_ignored = self.ignored.contains(&nearby.computer.id);
        self.computers.push(nearby);
        if was_ignored {
            Heard::AddedIgnored
        } else {
            Heard::Added
        }
    }

    /// Takes a computer off the shelf when it leaves the network. Whether it was there.
    pub fn lose(&mut self, id: &ComputerId) -> bool {
        let before = self.computers.len();
        self.computers.retain(|c| &c.computer.id != id);
        self.computers.len() != before
    }

    /// Forgets every computer heard nearby, as when this computer stops looking. Which ones the user ignored is kept,
    /// so they come back ignored when heard again.
    pub fn forget_heard(&mut self) {
        self.computers.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::computer::{Computer, ComputerName, Os};
    use crate::desk::Cell;
    use crate::port_number::PortNumber;

    fn id(text: &str) -> ComputerId {
        ComputerId::from_claim(text).expect("a test id is valid")
    }

    fn desk() -> Desk {
        Desk::new(Computer {
            id: id("me"),
            name: ComputerName::from_claim("studio").expect("a test name is valid"),
            os: Os::Mac,
        })
    }

    fn nearby(key: &str, name: &str) -> Nearby {
        Nearby {
            computer: Computer {
                id: id(key),
                name: ComputerName::from_claim(name).expect("a test name is valid"),
                os: Os::Mac,
            },
            addresses: Vec::new(),
            port: PortNumber::new(24800).expect("a test port is not 0"),
        }
    }

    #[test]
    fn a_computer_heard_again_stays_once_and_takes_its_new_name() {
        let mut shelf = Shelf::new(id("me"));
        assert_eq!(shelf.hear(nearby("air", "air-13")), Heard::Added);
        assert_eq!(shelf.hear(nearby("air", "air-13")), Heard::Unchanged);
        assert_eq!(shelf.hear(nearby("air", "air-15")), Heard::Updated);
        assert_eq!(shelf.computers(&desk()).len(), 1);
        assert_eq!(
            shelf.computers(&desk())[0].nearby.computer.name.as_str(),
            "air-15"
        );
    }

    #[test]
    fn this_computer_is_never_on_its_own_shelf() {
        let mut shelf = Shelf::new(id("me"));
        assert_eq!(shelf.hear(nearby("me", "studio")), Heard::ThisComputer);
        assert_eq!(shelf.computers(&desk()), []);
    }

    #[test]
    fn a_full_shelf_takes_no_new_computer_but_still_updates_one_it_has() {
        let mut shelf = Shelf::new(id("me"));
        for n in 0..SHELF_CAPACITY {
            assert_eq!(shelf.hear(nearby(&format!("c{n}"), "pc")), Heard::Added);
        }
        assert_eq!(shelf.hear(nearby("late", "pc")), Heard::Full);
        assert_eq!(shelf.hear(nearby("c0", "renamed")), Heard::Updated);
        assert_eq!(shelf.computers(&desk()).len(), SHELF_CAPACITY);
    }

    #[test]
    fn a_computer_that_leaves_comes_off_the_shelf() {
        let mut shelf = Shelf::new(id("me"));
        shelf.hear(nearby("air", "air-13"));
        shelf.hear(nearby("pi", "pi-zero"));
        assert!(shelf.lose(&id("air")));
        assert!(!shelf.lose(&id("air")));
        assert_eq!(shelf.computers(&desk()).len(), 1);
        assert_eq!(shelf.computers(&desk())[0].nearby.computer.id, id("pi"));
    }

    fn order(shelf: &Shelf) -> Vec<(ComputerId, Standing)> {
        order_on(shelf, &desk())
    }

    fn order_on(shelf: &Shelf, desk: &Desk) -> Vec<(ComputerId, Standing)> {
        shelf
            .computers(desk)
            .into_iter()
            .map(|on_shelf| (on_shelf.nearby.computer.id, on_shelf.standing))
            .collect()
    }

    #[test]
    fn ignoring_greys_a_computer_out_in_place_and_restoring_brings_it_back() {
        let mut shelf = Shelf::new(id("me"));
        shelf.hear(nearby("air", "air-13"));
        shelf.hear(nearby("pi", "pi-zero"));
        shelf.hear(nearby("nuc", "nuc-9"));

        assert!(shelf.ignore(&id("pi"), &desk()));
        assert_eq!(
            order(&shelf),
            [
                (id("air"), Standing::New),
                (id("pi"), Standing::Ignored),
                (id("nuc"), Standing::New),
            ],
            "it keeps its place"
        );

        assert!(shelf.restore(&id("pi")));
        assert_eq!(
            order(&shelf),
            [
                (id("air"), Standing::New),
                (id("pi"), Standing::New),
                (id("nuc"), Standing::New),
            ]
        );
    }

    #[test]
    fn only_a_new_computer_is_ignored_and_only_an_ignored_one_restored() {
        let mut shelf = Shelf::new(id("me"));
        shelf.hear(nearby("pi", "pi-zero"));

        assert!(
            !shelf.restore(&id("pi")),
            "a new one has nothing to take back"
        );
        assert!(shelf.ignore(&id("pi"), &desk()));
        assert!(
            !shelf.ignore(&id("pi"), &desk()),
            "ignored twice changes nothing"
        );
        assert!(!shelf.ignore(&id("ghost"), &desk()), "not on the shelf");
        assert!(!shelf.restore(&id("ghost")), "not on the shelf");
    }

    #[test]
    fn an_ignored_computer_that_leaves_and_comes_back_stays_ignored() {
        let mut shelf = Shelf::new(id("me"));
        shelf.hear(nearby("pi", "pi-zero"));
        shelf.ignore(&id("pi"), &desk());

        assert!(shelf.lose(&id("pi")));
        assert_eq!(shelf.computers(&desk()), []);
        assert_eq!(shelf.hear(nearby("pi", "pi-zero")), Heard::AddedIgnored);
        assert_eq!(order(&shelf), [(id("pi"), Standing::Ignored)]);

        shelf.restore(&id("pi"));
        shelf.lose(&id("pi"));
        assert_eq!(
            shelf.hear(nearby("pi", "pi-zero")),
            Heard::Added,
            "taking it back made the shelf forget"
        );
    }

    #[test]
    fn find_tells_a_computer_on_the_shelf_and_its_standing() {
        let mut shelf = Shelf::new(id("me"));
        let mut desk = desk();
        let standing = |shelf: &Shelf, desk: &Desk| {
            shelf
                .find(&id("pi"), desk)
                .map(|on_shelf| on_shelf.standing)
        };
        assert_eq!(standing(&shelf, &desk), None, "not on the shelf");

        shelf.hear(nearby("pi", "pi-zero"));
        assert_eq!(standing(&shelf, &desk), Some(Standing::New));
        assert_eq!(
            shelf
                .find(&id("pi"), &desk)
                .map(|on_shelf| on_shelf.nearby.computer.name.to_string()),
            Some("pi-zero".to_owned())
        );

        shelf.ignore(&id("pi"), &desk);
        assert_eq!(standing(&shelf, &desk), Some(Standing::Ignored));

        shelf.restore(&id("pi"));
        desk.place(
            nearby("pi", "pi-zero").computer,
            Cell::new(3, 1).expect("on the board"),
        );
        assert_eq!(standing(&shelf, &desk), Some(Standing::Placed));

        shelf.lose(&id("pi"));
        assert_eq!(standing(&shelf, &desk), None, "gone");
    }

    #[test]
    fn a_computer_on_the_desk_stands_placed_and_cannot_be_ignored() {
        let mut shelf = Shelf::new(id("me"));
        let mut desk = desk();
        shelf.hear(nearby("air", "air-13"));
        shelf.hear(nearby("pi", "pi-zero"));
        desk.place(
            nearby("air", "air-13").computer,
            Cell::new(3, 1).expect("on the board"),
        );

        assert!(
            !shelf.ignore(&id("air"), &desk),
            "placed, so it has no ignore"
        );
        assert_eq!(
            order_on(&shelf, &desk),
            [(id("air"), Standing::Placed), (id("pi"), Standing::New)]
        );

        desk.remove(&id("air"));
        assert_eq!(
            order_on(&shelf, &desk),
            [(id("air"), Standing::New), (id("pi"), Standing::New)],
            "taken back, it waits again"
        );
    }

    #[test]
    fn an_ignored_computer_heard_again_with_news_stays_ignored() {
        let mut shelf = Shelf::new(id("me"));
        shelf.hear(nearby("pi", "pi-zero"));
        shelf.ignore(&id("pi"), &desk());

        assert_eq!(shelf.hear(nearby("pi", "pi-five")), Heard::Updated);
        assert_eq!(order(&shelf), [(id("pi"), Standing::Ignored)]);
        assert_eq!(
            shelf.computers(&desk())[0].nearby.computer.name.as_str(),
            "pi-five"
        );
    }

    #[test]
    fn forgetting_what_was_heard_keeps_who_was_ignored() {
        let mut shelf = Shelf::new(id("me"));
        shelf.hear(nearby("air", "air-13"));
        shelf.hear(nearby("pi", "pi-zero"));
        shelf.ignore(&id("pi"), &desk());

        shelf.forget_heard();

        assert_eq!(shelf.computers(&desk()), []);
        assert_eq!(shelf.hear(nearby("pi", "pi-zero")), Heard::AddedIgnored);
        assert_eq!(order(&shelf), [(id("pi"), Standing::Ignored)]);
    }
}
