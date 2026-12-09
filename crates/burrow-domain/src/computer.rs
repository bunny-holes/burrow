use std::fmt;
use std::net::IpAddr;

/// Who a computer is. Opaque on purpose: in slice 1 it is a value made when Burrow starts, from slice 2 it is the
/// certificate fingerprint, and nothing outside should depend on which.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ComputerId(String);

impl ComputerId {
    /// The longest id: a SHA-256 fingerprint written in hex.
    const MAX_LEN: usize = 64;

    /// An id as another computer claims it, or `None` when it cannot be one: empty, too long, or anything but ASCII
    /// letters, digits and `-`.
    pub fn from_claim(claim: &str) -> Option<Self> {
        let fits = (1..=Self::MAX_LEN).contains(&claim.len())
            && claim
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-');
        fits.then(|| Self(claim.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A computer's name as people see it, cleaned: it comes off the network and becomes an OS notification's title.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ComputerName(String);

impl ComputerName {
    /// As long as an mDNS name may be.
    pub const MAX_CHARS: usize = 63;

    /// A name as claimed, without control characters, trimmed and cut to `MAX_CHARS`. `None` when nothing is left.
    pub fn from_claim(claim: &str) -> Option<Self> {
        let visible: String = claim.chars().filter(|c| !c.is_control()).collect();
        let name: String = visible.trim().chars().take(Self::MAX_CHARS).collect();
        let name = name.trim_end();
        (!name.is_empty()).then(|| Self(name.to_owned()))
    }

    /// The name of a computer that gave none worth showing.
    pub fn unnamed() -> Self {
        Self("computer".to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ComputerName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Os {
    Mac,
    Windows,
    Linux,
    /// One this version does not know, from a newer or a stranger Burrow.
    Other,
}

/// A computer: this one, or one on the network.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Computer {
    pub id: ComputerId,
    pub name: ComputerName,
    pub os: Os,
}

/// A computer heard nearby, and where it was heard. One computer may answer on several addresses.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Nearby {
    pub computer: Computer,
    pub addresses: Vec<IpAddr>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn an_id_is_ascii_letters_digits_and_dashes() {
        assert!(ComputerId::from_claim("3f9a-01bc").is_some());
        assert!(ComputerId::from_claim(&"a".repeat(64)).is_some());
        assert!(ComputerId::from_claim("").is_none());
        assert!(ComputerId::from_claim(&"a".repeat(65)).is_none());
        assert!(ComputerId::from_claim("has space").is_none());
        assert!(ComputerId::from_claim("ünï").is_none());
    }

    #[test]
    fn a_name_loses_control_characters_and_outer_spaces() {
        let name = ComputerName::from_claim("  desk\u{7}-pc\n ").expect("letters are left");
        assert_eq!(name.as_str(), "desk-pc");
    }

    #[test]
    fn a_long_name_is_cut_and_an_empty_one_is_refused() {
        let long = "가".repeat(100);
        let name = ComputerName::from_claim(&long).expect("letters are left");
        assert_eq!(name.as_str().chars().count(), ComputerName::MAX_CHARS);
        assert!(ComputerName::from_claim(" \t\u{1b} ").is_none());
    }

    proptest! {
        #[test]
        fn a_cleaned_name_is_short_visible_and_trimmed(claim in any::<String>()) {
            if let Some(name) = ComputerName::from_claim(&claim) {
                let name = name.as_str();
                prop_assert!(name.chars().count() <= ComputerName::MAX_CHARS);
                prop_assert!(!name.chars().any(char::is_control));
                prop_assert_eq!(name, name.trim());
                prop_assert!(!name.is_empty());
            }
        }
    }
}
