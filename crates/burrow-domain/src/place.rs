use std::fmt;

use serde::{Deserialize, Serialize};

use crate::desk::Desk;
use crate::mark::Mark;
use crate::network::NetworkId;

/// Which place, for as long as the app runs. A place forgotten leaves its number unused, so a click that comes late never
/// means another one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct PlaceId(u32);

impl PlaceId {
    pub const fn new(number: u32) -> Self {
        Self(number)
    }
}

/// What a person calls a place.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PlaceName(String);

/// Read back as `from_typed` takes it: what is read may come from another process.
impl TryFrom<String> for PlaceName {
    type Error = &'static str;

    fn try_from(typed: String) -> Result<Self, Self::Error> {
        Self::from_typed(&typed).ok_or("an empty name for a place")
    }
}

impl From<PlaceName> for String {
    fn from(name: PlaceName) -> Self {
        name.0
    }
}

impl PlaceName {
    /// As long as the toolbar and the list can show.
    pub const MAX_CHARS: usize = 24;

    /// A name as typed, without control characters and the spaces around it, cut to `MAX_CHARS`. `None` when nothing is
    /// left.
    pub fn from_typed(typed: &str) -> Option<Self> {
        let visible: String = typed.chars().filter(|c| !c.is_control()).collect();
        let name: String = visible.trim().chars().take(Self::MAX_CHARS).collect();
        let name = name.trim_end();
        (!name.is_empty()).then(|| Self(name.to_owned()))
    }

    /// The name of the one desk there was before there were places. Its owner never named it, and it may stand at home or
    /// at work.
    pub(crate) fn of_the_first_desk() -> Self {
        Self("Main".to_owned())
    }

    /// Whether a person reads the two as one name: whatever the case of their letters.
    pub fn reads_as(&self, other: &Self) -> bool {
        self.0.to_lowercase() == other.0.to_lowercase()
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PlaceName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Somewhere this computer is used, with a name and a mark a person gave it. It keeps a desk of its own, which opens on
/// each of its networks: several routers can lead to one desk, as a cable and Wi-Fi do. One computer can stand on the
/// desks of several places, as a laptop does.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Place {
    pub(crate) id: PlaceId,
    pub(crate) name: PlaceName,
    pub(crate) mark: Mark,
    pub(crate) networks: Vec<NetworkId>,
    pub(crate) desk: Desk,
}

impl Place {
    pub fn id(&self) -> PlaceId {
        self.id
    }

    pub fn name(&self) -> &PlaceName {
        &self.name
    }

    pub fn mark(&self) -> Mark {
        self.mark
    }

    /// The networks that open it.
    pub fn networks(&self) -> &[NetworkId] {
        &self.networks
    }

    pub fn desk(&self) -> &Desk {
        &self.desk
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn name(typed: &str) -> PlaceName {
        PlaceName::from_typed(typed).expect("letters are left")
    }

    #[test]
    fn a_name_is_what_was_typed_without_the_spaces_around_it() {
        assert_eq!(name(" Studio ").as_str(), "Studio");
        assert_eq!(name("2nd\u{7} floor\n").as_str(), "2nd floor");
        assert_eq!(name(&"가".repeat(40)).as_str(), "가".repeat(24));
        for typed in ["", "  ", "\t\n"] {
            assert_eq!(PlaceName::from_typed(typed), None, "{typed:?}");
        }
    }

    #[test]
    fn names_read_as_one_whatever_their_case() {
        assert!(name("Office").reads_as(&name("oFFICE")));
        assert!(name("Büro").reads_as(&name("BÜRO")));
        assert!(!name("Office").reads_as(&name("Offices")));
    }

    proptest! {
        #[test]
        fn a_name_is_short_visible_and_trimmed(typed in any::<String>()) {
            if let Some(name) = PlaceName::from_typed(&typed) {
                let name = name.as_str();
                prop_assert!(!name.is_empty());
                prop_assert!(name.chars().count() <= PlaceName::MAX_CHARS);
                prop_assert!(!name.chars().any(char::is_control));
                prop_assert_eq!(name, name.trim());
            }
        }
    }
}
