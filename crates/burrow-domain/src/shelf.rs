use crate::computer::{ComputerId, Nearby};

/// How many computers the shelf holds. Past that, a new one is not added: a busy or hostile network cannot grow it
/// without bound.
pub const SHELF_CAPACITY: usize = 64;

/// The computers heard nearby, in the order they were first heard. This computer is never on it.
#[derive(Clone, Debug)]
pub struct Shelf {
    this_computer: ComputerId,
    computers: Vec<Nearby>,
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
    /// The shelf is full, so it was not added.
    Full,
}

impl Shelf {
    pub fn new(this_computer: ComputerId) -> Self {
        Self {
            this_computer,
            computers: Vec::new(),
        }
    }

    pub fn computers(&self) -> &[Nearby] {
        &self.computers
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
        self.computers.push(nearby);
        Heard::Added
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
        }
    }

    #[test]
    fn a_computer_heard_again_stays_once_and_takes_its_new_name() {
        let mut shelf = Shelf::new(id("me"));
        assert_eq!(shelf.hear(nearby("air", "air-13")), Heard::Added);
        assert_eq!(shelf.hear(nearby("air", "air-13")), Heard::Unchanged);
        assert_eq!(shelf.hear(nearby("air", "air-15")), Heard::Updated);
        assert_eq!(shelf.computers().len(), 1);
        assert_eq!(shelf.computers()[0].computer.name.as_str(), "air-15");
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
        assert_eq!(shelf.computers()[0].computer.id, id("pi"));
    }
}
