//! Presentation transforms: what the core presented, as what the desk draws.

use burrow_app::Snapshot;
use burrow_domain::Nearby;
use gpui::SharedString;

use super::ui::{ShelfCardState, ShelfState};

pub(super) fn shelf_state(snapshot: &Snapshot) -> ShelfState {
    ShelfState {
        cards: snapshot.shelf.iter().map(card_state).collect(),
    }
}

fn card_state(nearby: &Nearby) -> ShelfCardState {
    let computer = &nearby.computer;
    ShelfCardState {
        id: computer.id.clone(),
        name: SharedString::from(computer.name.to_string()),
        os: computer.os,
    }
}

#[cfg(test)]
mod tests {
    use burrow_app::DiscoveryStatus;
    use burrow_domain::Os;
    use burrow_testkit::build::{computer, nearby};

    use super::*;

    fn snapshot_with(shelf: Vec<Nearby>) -> Snapshot {
        Snapshot {
            this_computer: computer("this", "this-mac"),
            shelf,
            notice: None,
            discovery: DiscoveryStatus::Looking,
        }
    }

    #[test]
    fn a_shelf_shows_each_computer_heard_in_order() {
        let mut pi = nearby("pi", "pi-zero");
        pi.computer.os = Os::Linux;
        let air = nearby("air", "air-13");
        let snapshot = snapshot_with(vec![air.clone(), pi.clone()]);

        let shelf = shelf_state(&snapshot);

        assert_eq!(
            shelf.cards,
            vec![
                ShelfCardState {
                    id: air.computer.id,
                    name: "air-13".into(),
                    os: Os::Mac,
                },
                ShelfCardState {
                    id: pi.computer.id,
                    name: "pi-zero".into(),
                    os: Os::Linux,
                },
            ]
        );
    }

    #[test]
    fn an_empty_shelf_shows_no_card() {
        assert_eq!(
            shelf_state(&snapshot_with(Vec::new())),
            ShelfState::default()
        );
    }
}
