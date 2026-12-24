//! How a computer is called in the log: by name, and by the first digits of its fingerprint. A fingerprint written out
//! whole is 64 characters, and which computer a line is about is what the reader looks for.

use std::fmt;

use burrow_domain::{ComputerId, Edge, Fingerprint};

use crate::state::State;

/// What a computer is called that is neither on a desk nor on the shelf.
pub(crate) const NOT_HEARD: &str = "a computer not heard nearby";

/// The first four bytes of a fingerprint, as eight lowercase hex digits.
pub(crate) struct Short(pub(crate) Fingerprint);

impl fmt::Display for Short {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .as_bytes()
            .iter()
            .take(4)
            .try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

/// The first eight characters of an id heard on the network, which is shown but never believed.
pub(crate) fn short_id(id: &ComputerId) -> &str {
    let id = id.as_str();
    id.get(..8).unwrap_or(id)
}

/// The name of the computer with this fingerprint: on the desk in sight, else on the shelf, else paired at another
/// place, else none is known.
pub(crate) fn name_of(state: &State, fingerprint: Fingerprint) -> &str {
    name_where(state, |id| id.is_fingerprint(fingerprint))
}

/// The name of the computer with this id, as `name_of` finds it.
pub(crate) fn name_of_id<'a>(state: &'a State, id: &ComputerId) -> &'a str {
    name_where(state, |other| other == id)
}

fn name_where(state: &State, is_it: impl Fn(&ComputerId) -> bool) -> &str {
    let on_desk = state.places.desk().placed().iter();
    let on_shelf = state.shelf.heard().iter();
    on_desk
        .map(|placed| &placed.computer)
        .chain(on_shelf.map(|nearby| &nearby.computer))
        .find(|computer| is_it(&computer.id))
        .or_else(|| {
            let mut elsewhere = state.places.elsewhere().into_iter();
            elsewhere
                .find(|(computer, _)| is_it(&computer.id))
                .map(|(computer, _)| computer)
        })
        .map_or(NOT_HEARD, |computer| computer.name.as_str())
}

pub(crate) const fn side(edge: Edge) -> &'static str {
    match edge {
        Edge::Left => "left",
        Edge::Right => "right",
        Edge::Top => "top",
        Edge::Bottom => "bottom",
    }
}

/// The edges that are watched, each with the computer beyond it: `right: air, top: pi`. Written only when the line is.
pub(crate) struct Beyond<'a> {
    pub(crate) state: &'a State,
    pub(crate) edges: &'a [Edge],
}

impl fmt::Display for Beyond<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (n, edge) in self.edges.iter().enumerate() {
            let name = self
                .state
                .places
                .desk()
                .neighbour(&self.state.this_computer.id, *edge)
                .map_or(NOT_HEARD, |placed| placed.computer.name.as_str());
            let separator = if n == 0 { "" } else { ", " };
            write!(f, "{separator}{}: {name}", side(*edge))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use burrow_domain::{
        Arranger, Cell, Computer, ComputerName, KeptPlace, KeptPlaces, Mark, Nearby, NetworkId, Os,
        PlaceName, Placed, Places,
    };

    use super::*;

    fn computer(fingerprint: Fingerprint, name: &str) -> Computer {
        Computer {
            id: ComputerId::from_fingerprint(fingerprint),
            name: ComputerName::from_claim(name).expect("a test name is valid"),
            os: Os::Mac,
        }
    }

    #[test]
    fn a_computer_is_named_from_the_desk_the_shelf_or_another_place_and_otherwise_not_heard() {
        let [this, on_desk, on_shelf, elsewhere, stranger] =
            [1, 2, 3, 4, 5].map(|n| Fingerprint::from_sha256([n; 32]));
        let network = NetworkId::from_hash([1; NetworkId::LENGTH]);
        let place = |name: &str, mark, networks, there| KeptPlace {
            name: PlaceName::from_typed(name).expect("a test name has letters"),
            mark,
            networks,
            computers: vec![Placed {
                computer: there,
                cell: Cell::new(3, 1).expect("a cell on the board"),
                arranger: Arranger::ThisComputer,
            }],
        };
        let mut state = State::new(computer(this, "studio"), this);
        let kept = KeptPlaces {
            places: vec![
                place("Home", Mark::Ears, vec![network], computer(on_desk, "air")),
                place("Office", Mark::Steps, vec![], computer(elsewhere, "pc")),
            ],
            ..KeptPlaces::default()
        };
        state.places = Places::restore(state.this_computer.clone(), kept);
        state.places.arrive(Some(network));
        let nearby = |computer| Nearby {
            computer,
            addresses: Vec::new(),
        };
        state.shelf.hear(nearby(computer(on_shelf, "pi")));

        assert_eq!(name_of(&state, on_desk), "air");
        assert_eq!(name_of(&state, on_shelf), "pi");
        assert_eq!(name_of(&state, elsewhere), "pc");
        assert_eq!(name_of(&state, stranger), NOT_HEARD);
        assert_eq!(
            name_of_id(&state, &ComputerId::from_fingerprint(on_shelf)),
            "pi"
        );
    }

    #[test]
    fn a_short_fingerprint_is_its_first_eight_hex_digits() {
        let bytes: [u8; 32] = std::array::from_fn(|n| 0xa0 + u8::try_from(n).expect("0..32 fits"));

        assert_eq!(
            Short(Fingerprint::from_sha256(bytes)).to_string(),
            "a0a1a2a3"
        );
    }

    #[test]
    fn a_short_id_is_its_first_eight_characters_or_all_of_a_shorter_one() {
        let id = |text| ComputerId::from_claim(text).expect("a test id is valid");

        assert_eq!(short_id(&id("0123456789abcdef")), "01234567");
        assert_eq!(short_id(&id("air")), "air");
    }
}
