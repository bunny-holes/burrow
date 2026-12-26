use std::fmt;

use serde::{Deserialize, Serialize};

/// A UDP port this computer or another listens on. Never 0: 0 asks the OS to pick, and Burrow always says which.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct PortNumber(u16);

/// Read back only when not 0: what is read may come from another process.
impl TryFrom<u16> for PortNumber {
    type Error = &'static str;

    fn try_from(number: u16) -> Result<Self, Self::Error> {
        Self::new(number).ok_or("port 0")
    }
}

impl From<PortNumber> for u16 {
    fn from(port: PortNumber) -> Self {
        port.0
    }
}

impl PortNumber {
    pub const fn new(number: u16) -> Option<Self> {
        if number == 0 {
            None
        } else {
            Some(Self(number))
        }
    }

    pub const fn get(self) -> u16 {
        self.0
    }
}

/// Where to listen: the first free port from `first` to `last`, both included (`PLAN.md` §3).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct PortRange {
    first: PortNumber,
    last: PortNumber,
}

impl PortRange {
    /// The automatic range, 24800–24809.
    pub const AUTO: Self = Self {
        first: PortNumber(24800),
        last: PortNumber(24809),
    };

    pub const fn new(first: PortNumber, last: PortNumber) -> Option<Self> {
        if first.0 > last.0 {
            None
        } else {
            Some(Self { first, last })
        }
    }

    pub const fn first(self) -> PortNumber {
        self.first
    }

    pub const fn last(self) -> PortNumber {
        self.last
    }

    pub const fn contains(self, port: PortNumber) -> bool {
        self.first.0 <= port.0 && port.0 <= self.last.0
    }

    /// From the first port to the last, in order.
    pub fn numbers(self) -> impl Iterator<Item = PortNumber> {
        // Inclusive on `u16`, so a range ending at 65535 ends instead of wrapping.
        (self.first.0..=self.last.0).filter_map(PortNumber::new)
    }
}

impl fmt::Display for PortRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}\u{2013}{}", self.first.0, self.last.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port(number: u16) -> PortNumber {
        PortNumber::new(number).expect("a test port is not 0")
    }

    #[test]
    fn zero_is_not_a_port_number() {
        assert_eq!(PortNumber::new(0), None);
        assert_eq!(PortNumber::new(1).map(PortNumber::get), Some(1));
        assert_eq!(PortNumber::new(65535).map(PortNumber::get), Some(65535));
    }

    #[test]
    fn a_range_runs_from_its_first_port_to_its_last() {
        let range = PortRange::new(port(10), port(13)).expect("10 is not after 13");
        assert_eq!(range.first(), port(10));
        assert_eq!(range.last(), port(13));
        let numbers: Vec<u16> = range.numbers().map(PortNumber::get).collect();
        assert_eq!(numbers, [10, 11, 12, 13]);
        let contained = [9, 10, 13, 14].map(|number| range.contains(port(number)));
        assert_eq!(contained, [false, true, true, false]);
        let single = PortRange::new(port(7), port(7)).expect("one port is a range");
        assert_eq!(single.numbers().count(), 1);
    }

    #[test]
    fn a_range_cannot_run_backwards() {
        assert_eq!(PortRange::new(port(13), port(10)), None);
    }

    #[test]
    fn the_range_ending_at_the_last_port_number_ends() {
        let range = PortRange::new(port(65534), port(65535)).expect("a range");
        assert_eq!(range.numbers().count(), 2);
    }

    #[test]
    fn the_automatic_range_is_24800_to_24809() {
        assert_eq!(PortRange::AUTO.first(), port(24800));
        assert_eq!(PortRange::AUTO.last(), port(24809));
        assert_eq!(PortRange::AUTO.to_string(), "24800\u{2013}24809");
    }
}
