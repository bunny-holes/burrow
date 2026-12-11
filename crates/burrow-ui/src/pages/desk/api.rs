//! Presentation transforms: what the core presented, as what the desk draws.

use burrow_app::{ComputerStatus, DeskJoin, OnDesk, Snapshot, Toast};
use burrow_domain::{Arranger, OnShelf, PAIRING_TRIES, Standing};
use gpui::SharedString;

use crate::shared::text::whole_milliseconds;

use super::ui::{
    BoardCardState, BoardState, CardLook, InspectorState, JoinLook, JoinState, NoticeCardState,
    PairingAskState, PairingHintState, ShelfCardLook, ShelfCardState, ShelfState, ToastNews,
    ToastState,
};

pub(super) fn shelf_state(snapshot: &Snapshot) -> ShelfState {
    ShelfState {
        cards: snapshot.shelf.iter().map(card_state).collect(),
    }
}

pub(super) fn board_state(snapshot: &Snapshot) -> BoardState {
    BoardState {
        cards: snapshot.desk.iter().map(board_card_state).collect(),
        joins: snapshot.joins.iter().copied().map(join_state).collect(),
    }
}

fn join_state(desk_join: DeskJoin) -> JoinState {
    JoinState {
        from: desk_join.join.from(),
        toward: desk_join.join.toward(),
        look: if desk_join.live {
            JoinLook::Live {
                latency_ms: desk_join.round_trip.map(whole_milliseconds),
            }
        } else {
            JoinLook::Down
        },
    }
}

fn board_card_state(on_desk: &OnDesk) -> BoardCardState {
    let computer = &on_desk.computer;
    let name = SharedString::from(computer.name.to_string());
    let arranged_here = on_desk.arranger == Arranger::ThisComputer;
    BoardCardState {
        id: computer.id.clone(),
        os: computer.os,
        cell: on_desk.cell,
        look: match on_desk.status {
            ComputerStatus::ThisComputer => CardLook::ThisComputer,
            ComputerStatus::Connected => CardLook::Connected,
            ComputerStatus::Waiting(code) => CardLook::Waiting(code),
            ComputerStatus::Offline => CardLook::Offline,
        },
        // Who is in control comes with the mouse and keyboard (slice 3); until then no card has the cursor.
        in_control: false,
        // Only this computer is chosen until the desk takes clicks.
        selected: on_desk.status == ComputerStatus::ThisComputer,
        // Of a pair, the computer that arranges is the one that placed the other: here, or the computer itself.
        arranged_on: (!arranged_here).then(|| name.clone()),
        // This computer stays in the middle of its own desk.
        movable: on_desk.status != ComputerStatus::ThisComputer && arranged_here,
        name,
    }
}

/// The first computer placed here that waits for its code, and the code its user types there.
pub(super) fn pairing_hint_state(snapshot: &Snapshot) -> Option<PairingHintState> {
    snapshot
        .desk
        .iter()
        .find_map(|on_desk| match on_desk.status {
            ComputerStatus::Waiting(code) => Some(PairingHintState {
                name: SharedString::from(on_desk.computer.name.to_string()),
                code,
            }),
            ComputerStatus::ThisComputer | ComputerStatus::Connected | ComputerStatus::Offline => {
                None
            }
        })
}

/// The computer that asks to pair, if one does, and what is said of the codes typed wrong for it.
pub(super) fn pairing_ask_state(snapshot: &Snapshot) -> Option<PairingAskState> {
    let ask = snapshot.pairing.as_ref()?;
    Some(PairingAskState {
        computer: ask.computer.id.clone(),
        name: SharedString::from(ask.computer.name.to_string()),
        wrong: (ask.wrong > 0).then(|| {
            let left = PAIRING_TRIES.saturating_sub(ask.wrong);
            let tries = if left == 1 { "try" } else { "tries" };
            SharedString::from(format!("Wrong code. {left} {tries} left."))
        }),
    })
}

pub(super) fn toast_state(snapshot: &Snapshot) -> Option<ToastState> {
    let shown = snapshot.toast.as_ref()?;
    let news = match &shown.toast {
        Toast::Declined(computer) => ToastNews::Declined {
            name: SharedString::from(computer.name.to_string()),
        },
    };
    Some(ToastState {
        number: shown.number,
        news,
    })
}

/// The inspector describes the chosen computer, which is this computer until a second one comes to the desk.
pub(super) fn inspector_state(snapshot: &Snapshot) -> InspectorState {
    let computer = &snapshot.this_computer;
    InspectorState {
        name: SharedString::from(computer.name.to_string()),
        os: computer.os,
        // The core does not know this computer's address yet.
        address: None,
        encryption: None,
        // This computer is arranged by none but itself.
        arranged_on: None,
        // Nothing comes off the desk before slice 3; the draft does not take this computer off either.
        removable: false,
    }
}

pub(super) fn notice_state(snapshot: &Snapshot) -> Option<NoticeCardState> {
    let shown = snapshot.notice.as_ref()?;
    Some(NoticeCardState {
        number: shown.number,
        name: SharedString::from(shown.notice.computer.name.to_string()),
        kind: shown.notice.kind,
    })
}

fn card_state(on_shelf: &OnShelf) -> ShelfCardState {
    let computer = &on_shelf.nearby.computer;
    ShelfCardState {
        id: computer.id.clone(),
        name: SharedString::from(computer.name.to_string()),
        os: computer.os,
        look: match on_shelf.standing {
            Standing::New => ShelfCardLook::New,
            Standing::Ignored => ShelfCardLook::Ignored,
            Standing::Placed => ShelfCardLook::Placed,
        },
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use burrow_app::{
        DiscoveryStatus, ListeningStatus, PairingAsk, Sharing, WindowNotice, WindowToast,
    };
    use burrow_domain::{Cell, Desk, Notice, NoticeKind, Os, PairingCode, Toward};
    use burrow_testkit::build::{
        computer, fingerprint, id, ignored, pairing_code, placed, waiting,
    };

    use super::*;

    fn snapshot_with(shelf: Vec<OnShelf>) -> Snapshot {
        Snapshot {
            this_computer: computer("this", "this-mac"),
            this_fingerprint: fingerprint(1),
            sharing: Sharing::On,
            desk: vec![OnDesk {
                computer: computer("this", "this-mac"),
                cell: Cell::MIDDLE,
                status: ComputerStatus::ThisComputer,
                round_trips: Vec::new(),
                arranger: Arranger::ThisComputer,
            }],
            joins: Vec::new(),
            shelf,
            notice: None,
            toast: None,
            pairing: None,
            last_clipboard: None,
            discovery: DiscoveryStatus::Looking,
            listening: ListeningStatus::Off,
            connections: Vec::new(),
            key_exchange: None,
            input: burrow_app::InputStatus::Allowed,
        }
    }

    #[test]
    fn a_shelf_shows_each_computer_heard_in_order() {
        let mut pi = waiting("pi", "pi-zero");
        pi.nearby.computer.os = Os::Linux;
        let air = waiting("air", "air-13");
        let snapshot = snapshot_with(vec![air.clone(), pi.clone()]);

        let shelf = shelf_state(&snapshot);

        assert_eq!(
            shelf.cards,
            vec![
                ShelfCardState {
                    id: air.nearby.computer.id,
                    name: "air-13".into(),
                    os: Os::Mac,
                    look: ShelfCardLook::New,
                },
                ShelfCardState {
                    id: pi.nearby.computer.id,
                    name: "pi-zero".into(),
                    os: Os::Linux,
                    look: ShelfCardLook::New,
                },
            ]
        );
    }

    #[test]
    fn an_ignored_computer_looks_ignored() {
        let snapshot = snapshot_with(vec![waiting("air", "air-13"), ignored("pi", "pi-zero")]);

        let looks: Vec<_> = shelf_state(&snapshot)
            .cards
            .iter()
            .map(|card| card.look)
            .collect();

        assert_eq!(looks, [ShelfCardLook::New, ShelfCardLook::Ignored]);
    }

    #[test]
    fn the_board_shows_this_computer_selected_in_its_cell() {
        let snapshot = snapshot_with(Vec::new());
        let this_computer = snapshot.this_computer.clone();

        let board = board_state(&snapshot);

        assert_eq!(
            board.cards,
            vec![BoardCardState {
                id: this_computer.id,
                name: "this-mac".into(),
                os: Os::Mac,
                cell: Cell::MIDDLE,
                look: CardLook::ThisComputer,
                in_control: false,
                selected: true,
                arranged_on: None,
                movable: false,
            }]
        );
    }

    fn the_code() -> PairingCode {
        pairing_code(482_913)
    }

    fn with_air(status: ComputerStatus, arranger: Arranger) -> Snapshot {
        let mut snapshot = snapshot_with(Vec::new());
        snapshot.desk.push(OnDesk {
            computer: computer("air", "air-13"),
            cell: Cell::new(3, 1).expect("on the board"),
            status,
            round_trips: Vec::new(),
            arranger,
        });
        snapshot
    }

    #[test]
    fn a_computer_placed_here_moves_here_and_one_arranged_there_does_not() {
        let here =
            &board_state(&with_air(ComputerStatus::Connected, Arranger::ThisComputer)).cards[1];
        let there = &board_state(&with_air(ComputerStatus::Connected, Arranger::Other)).cards[1];

        assert!(here.movable);
        assert_eq!(here.arranged_on, None);
        assert!(!there.movable);
        assert_eq!(there.arranged_on.as_deref(), Some("air-13"));
    }

    #[test]
    fn this_computer_does_not_move() {
        let board = board_state(&snapshot_with(Vec::new()));

        assert!(!board.cards[0].movable);
        assert_eq!(board.cards[0].arranged_on, None);
    }

    #[test]
    fn a_computer_that_waits_shows_its_code_on_its_card_and_under_the_board() {
        let snapshot = with_air(ComputerStatus::Waiting(the_code()), Arranger::ThisComputer);

        assert_eq!(
            board_state(&snapshot).cards[1].look,
            CardLook::Waiting(the_code())
        );
        assert_eq!(
            pairing_hint_state(&snapshot),
            Some(PairingHintState {
                name: "air-13".into(),
                code: the_code(),
            })
        );
        assert_eq!(pairing_hint_state(&snapshot_with(Vec::new())), None);
    }

    #[test]
    fn an_ask_to_pair_says_how_many_tries_are_left_after_a_wrong_code() {
        let mut snapshot = snapshot_with(Vec::new());
        let ask = |wrong| PairingAsk {
            computer: computer("air", "air-13"),
            wrong,
        };
        let said = |snapshot: &Snapshot| {
            pairing_ask_state(snapshot)
                .expect("the ask is shown")
                .wrong
                .map(|line| line.to_string())
        };

        assert_eq!(pairing_ask_state(&snapshot), None);
        snapshot.pairing = Some(ask(0));
        assert_eq!(
            pairing_ask_state(&snapshot),
            Some(PairingAskState {
                computer: id("air"),
                name: "air-13".into(),
                wrong: None,
            })
        );
        snapshot.pairing = Some(ask(1));
        assert_eq!(
            said(&snapshot).as_deref(),
            Some("Wrong code. 2 tries left.")
        );
        snapshot.pairing = Some(ask(2));
        assert_eq!(said(&snapshot).as_deref(), Some("Wrong code. 1 try left."));
    }

    #[test]
    fn a_declined_toast_names_the_computer() {
        let mut snapshot = snapshot_with(Vec::new());
        snapshot.toast = Some(WindowToast {
            number: 4,
            toast: Toast::Declined(computer("air", "air-13")),
        });

        assert_eq!(
            toast_state(&snapshot),
            Some(ToastState {
                number: 4,
                news: ToastNews::Declined {
                    name: "air-13".into()
                },
            })
        );
        assert_eq!(toast_state(&snapshot_with(Vec::new())), None);
    }

    #[test]
    fn the_board_has_no_joins_while_this_computer_is_alone() {
        let board = board_state(&snapshot_with(Vec::new()));

        assert_eq!(board.joins, Vec::new());
    }

    #[test]
    fn a_join_is_drawn_live_or_down_with_no_round_trip_yet() {
        let mut snapshot = snapshot_with(Vec::new());
        let join_of = |toward| {
            let mut desk = Desk::new(computer("this", "this-mac"));
            let cell = match toward {
                Toward::Right => Cell::new(3, 1),
                Toward::Down => Cell::new(2, 2),
            };
            desk.place(computer("air", "air-13"), cell.expect("on the board"));
            desk.joins()[0]
        };
        snapshot.joins = vec![
            DeskJoin {
                join: join_of(Toward::Right),
                live: true,
                round_trip: None,
            },
            DeskJoin {
                join: join_of(Toward::Down),
                live: false,
                round_trip: None,
            },
        ];

        let board = board_state(&snapshot);

        assert_eq!(
            board.joins,
            vec![
                JoinState {
                    from: Cell::MIDDLE,
                    toward: Toward::Right,
                    look: JoinLook::Live { latency_ms: None },
                },
                JoinState {
                    from: Cell::MIDDLE,
                    toward: Toward::Down,
                    look: JoinLook::Down,
                },
            ]
        );
    }

    #[test]
    fn a_live_join_shows_its_round_trip_in_whole_milliseconds() {
        let mut desk = Desk::new(computer("this", "this-mac"));
        desk.place(
            computer("air", "air-13"),
            Cell::new(3, 1).expect("on the board"),
        );
        let join = desk.joins()[0];
        let mut snapshot = snapshot_with(Vec::new());

        snapshot.joins = vec![DeskJoin {
            join,
            live: true,
            round_trip: Some(Duration::from_micros(2400)),
        }];
        let live = board_state(&snapshot).joins[0].look;
        snapshot.joins = vec![DeskJoin {
            join,
            live: false,
            round_trip: None,
        }];
        let down = board_state(&snapshot).joins[0].look;

        assert_eq!(
            live,
            JoinLook::Live {
                latency_ms: Some(2)
            }
        );
        assert_eq!(down, JoinLook::Down);
    }

    #[test]
    fn a_computer_on_the_desk_that_is_not_this_one_is_offline_and_not_chosen() {
        let mut snapshot = snapshot_with(Vec::new());
        snapshot.desk.push(OnDesk {
            computer: computer("air", "air-13"),
            cell: Cell::new(3, 1).expect("on the board"),
            status: ComputerStatus::Offline,
            round_trips: Vec::new(),
            arranger: Arranger::ThisComputer,
        });

        let board = board_state(&snapshot);

        let air = &board.cards[1];
        assert_eq!(air.look, CardLook::Offline);
        assert!(!air.selected);
        assert_eq!(air.cell, Cell::new(3, 1).expect("on the board"));
    }

    #[test]
    fn a_connected_computer_on_the_desk_looks_connected() {
        let mut snapshot = snapshot_with(Vec::new());
        snapshot.desk.push(OnDesk {
            computer: computer("air", "air-13"),
            cell: Cell::new(3, 1).expect("on the board"),
            status: ComputerStatus::Connected,
            round_trips: Vec::new(),
            arranger: Arranger::ThisComputer,
        });

        let board = board_state(&snapshot);

        assert_eq!(board.cards[1].look, CardLook::Connected);
        assert!(!board.cards[1].selected);
    }

    #[test]
    fn a_placed_computer_looks_placed_on_the_shelf() {
        let snapshot = snapshot_with(vec![placed("air", "air-13")]);

        let looks: Vec<_> = shelf_state(&snapshot)
            .cards
            .iter()
            .map(|card| card.look)
            .collect();

        assert_eq!(looks, [ShelfCardLook::Placed]);
    }

    #[test]
    fn the_inspector_shows_this_computer_with_no_address_and_no_secured_link() {
        let inspector = inspector_state(&snapshot_with(Vec::new()));

        assert_eq!(
            inspector,
            InspectorState {
                name: "this-mac".into(),
                os: Os::Mac,
                address: None,
                encryption: None,
                arranged_on: None,
                removable: false,
            }
        );
    }

    #[test]
    fn a_notice_in_the_snapshot_becomes_its_card() {
        let mut snapshot = snapshot_with(Vec::new());
        snapshot.notice = Some(WindowNotice {
            number: 3,
            notice: Notice {
                kind: NoticeKind::FoundNearby,
                computer: computer("air", "air-13"),
            },
        });

        assert_eq!(
            notice_state(&snapshot),
            Some(NoticeCardState {
                number: 3,
                name: "air-13".into(),
                kind: NoticeKind::FoundNearby,
            })
        );
    }

    #[test]
    fn no_notice_no_card() {
        assert_eq!(notice_state(&snapshot_with(Vec::new())), None);
    }

    #[test]
    fn an_empty_shelf_shows_no_card() {
        assert_eq!(
            shelf_state(&snapshot_with(Vec::new())),
            ShelfState::default()
        );
    }
}
