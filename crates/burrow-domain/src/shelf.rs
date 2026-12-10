use crate::computer::{ComputerId, Nearby};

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
    pub fn computers(&self) -> Vec<OnShelf> {
        self.computers
            .iter()
            .map(|nearby| OnShelf {
                nearby: nearby.clone(),
                standing: self.standing_of(&nearby.computer.id),
            })
            .collect()
    }

    fn standing_of(&self, id: &ComputerId) -> Standing {
        if self.ignored.contains(id) {
            Standing::Ignored
        } else {
            Standing::New
        }
    }

    fn is_on_shelf(&self, id: &ComputerId) -> bool {
        self.computers.iter().any(|c| &c.computer.id == id)
    }

    /// A computer on the shelf that waits to be placed: it is there and the user has not ignored it.
    pub fn waiting(&self, id: &ComputerId) -> Option<&Nearby> {
        self.computers
            .iter()
            .find(|nearby| &nearby.computer.id == id)
            .filter(|_| !self.ignored.contains(id))
    }

    /// Sets a new computer aside. Whether it changed: only a computer that is on the shelf and new can be ignored.
    pub fn ignore(&mut self, id: &ComputerId) -> bool {
        if !self.is_on_shelf(id) || self.ignored.contains(id) {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::computer::{Computer, ComputerName, Os};
    use crate::port_number::PortNumber;

    fn id(text: &str) -> ComputerId {
        ComputerId::from_claim(text).expect("a test id is valid")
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
        assert_eq!(shelf.computers().len(), 1);
        assert_eq!(shelf.computers()[0].nearby.computer.name.as_str(), "air-15");
    }

    #[test]
    fn this_computer_is_never_on_its_own_shelf() {
        let mut shelf = Shelf::new(id("me"));
        assert_eq!(shelf.hear(nearby("me", "studio")), Heard::ThisComputer);
        assert_eq!(shelf.computers(), []);
    }

    #[test]
    fn a_full_shelf_takes_no_new_computer_but_still_updates_one_it_has() {
        let mut shelf = Shelf::new(id("me"));
        for n in 0..SHELF_CAPACITY {
            assert_eq!(shelf.hear(nearby(&format!("c{n}"), "pc")), Heard::Added);
        }
        assert_eq!(shelf.hear(nearby("late", "pc")), Heard::Full);
        assert_eq!(shelf.hear(nearby("c0", "renamed")), Heard::Updated);
        assert_eq!(shelf.computers().len(), SHELF_CAPACITY);
    }

    #[test]
    fn a_computer_that_leaves_comes_off_the_shelf() {
        let mut shelf = Shelf::new(id("me"));
        shelf.hear(nearby("air", "air-13"));
        shelf.hear(nearby("pi", "pi-zero"));
        assert!(shelf.lose(&id("air")));
        assert!(!shelf.lose(&id("air")));
        assert_eq!(shelf.computers().len(), 1);
        assert_eq!(shelf.computers()[0].nearby.computer.id, id("pi"));
    }

    fn order(shelf: &Shelf) -> Vec<(ComputerId, Standing)> {
        shelf
            .computers()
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

        assert!(shelf.ignore(&id("pi")));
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
        assert!(shelf.ignore(&id("pi")));
        assert!(!shelf.ignore(&id("pi")), "ignored twice changes nothing");
        assert!(!shelf.ignore(&id("ghost")), "not on the shelf");
        assert!(!shelf.restore(&id("ghost")), "not on the shelf");
    }

    #[test]
    fn an_ignored_computer_that_leaves_and_comes_back_stays_ignored() {
        let mut shelf = Shelf::new(id("me"));
        shelf.hear(nearby("pi", "pi-zero"));
        shelf.ignore(&id("pi"));

        assert!(shelf.lose(&id("pi")));
        assert_eq!(shelf.computers(), []);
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
    fn only_a_computer_on_the_shelf_and_not_ignored_is_waiting() {
        let mut shelf = Shelf::new(id("me"));
        assert_eq!(shelf.waiting(&id("pi")), None, "not on the shelf");

        shelf.hear(nearby("pi", "pi-zero"));
        assert_eq!(
            shelf
                .waiting(&id("pi"))
                .map(|nearby| nearby.computer.name.as_str()),
            Some("pi-zero")
        );

        shelf.ignore(&id("pi"));
        assert_eq!(shelf.waiting(&id("pi")), None, "ignored");

        shelf.restore(&id("pi"));
        assert!(shelf.waiting(&id("pi")).is_some());
        shelf.lose(&id("pi"));
        assert_eq!(shelf.waiting(&id("pi")), None, "gone");
    }

    #[test]
    fn an_ignored_computer_heard_again_with_news_stays_ignored() {
        let mut shelf = Shelf::new(id("me"));
        shelf.hear(nearby("pi", "pi-zero"));
        shelf.ignore(&id("pi"));

        assert_eq!(shelf.hear(nearby("pi", "pi-five")), Heard::Updated);
        assert_eq!(order(&shelf), [(id("pi"), Standing::Ignored)]);
        assert_eq!(
            shelf.computers()[0].nearby.computer.name.as_str(),
            "pi-five"
        );
    }
}
