//! Presentation transforms of the places: what the core presented, as what the button, the list and the form draw.

use burrow_app::Snapshot;
use burrow_domain::Whereabouts;
use saseon::SharedString;

use super::list_view::{At, PlaceRow, PlacesState};

pub(crate) fn places_state(snapshot: &Snapshot) -> PlacesState {
    let here = match snapshot.whereabouts {
        Whereabouts::At { place, network } => Some((place, network)),
        Whereabouts::Between { .. } | Whereabouts::Outside { .. } => None,
    };
    let places: Vec<PlaceRow> = snapshot
        .places
        .iter()
        .map(|place| PlaceRow {
            id: place.id,
            name: place.name.clone(),
            mark: place.mark,
            networks: place.networks,
            computers: computers_text(place.computers.iter().map(|computer| &computer.name)),
            is_here: here.is_some_and(|(here, _)| here == place.id),
        })
        .collect();
    let at = match snapshot.whereabouts {
        Whereabouts::Between { .. } => At::Between,
        Whereabouts::Outside { network } => At::Outside { network },
        Whereabouts::At { place, network } => match places.iter().find(|row| row.id == place) {
            Some(row) => At::Here {
                name: row.name.to_string().into(),
                mark: row.mark,
                network,
            },
            // The core presents the two together.
            None => At::Outside {
                network: Some(network),
            },
        },
    };
    PlacesState {
        at,
        places,
        suggested: snapshot.suggested_mark,
    }
}

fn computers_text(names: impl Iterator<Item = impl ToString>) -> SharedString {
    let names: Vec<String> = names.map(|name| name.to_string()).collect();
    if names.is_empty() {
        "No other computer yet".into()
    } else {
        names.join(", ").into()
    }
}
