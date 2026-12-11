//! Pairing (`PLAN.md` §1): the ask, the code, the answer, and who arranges the two afterwards. `update` only. This
//! computer is studio, fingerprint 5; air is 8 (larger) and mini is 3 (smaller).

use std::net::SocketAddr;
use std::time::Duration;

use burrow_app::port::transport::{ConnectionId, Direction, KeyExchange, Message, Peer};
use burrow_app::{Changed, ComputerStatus, Effect, Msg, PairingAsk, State, Toast, update};
use burrow_domain::{
    Arranger, Cell, Computer, Edge, Nearby, Notice, NoticeKind, PAIRING_PATIENCE, PairingCode,
    Placed, WindowFocus,
};
use burrow_testkit::build::{
    accepted_on, at, computer_with_fingerprint, fingerprint, pairing_code, port,
};

const STUDIO: u8 = 5;
const AIR: u8 = 8;
const MINI: u8 = 3;

/// What both ends of every test connection read.
fn the_code() -> PairingCode {
    pairing_code(482_913)
}

fn a_wrong_code() -> PairingCode {
    pairing_code(111_111)
}

fn cell(column: u8, row: u8) -> Cell {
    Cell::new(column, row).expect("a test cell is on the board")
}

fn studio() -> Computer {
    computer_with_fingerprint(STUDIO, "studio")
}

fn air() -> Computer {
    computer_with_fingerprint(AIR, "air")
}

fn mini() -> Computer {
    computer_with_fingerprint(MINI, "mini")
}

fn placed(computer: Computer, cell: Cell, arranger: Arranger) -> Placed {
    Placed {
        computer,
        cell,
        arranger,
    }
}

fn studio_placed() -> Placed {
    placed(studio(), Cell::MIDDLE, Arranger::ThisComputer)
}

fn connection(number: u64) -> ConnectionId {
    ConnectionId::new(number)
}

fn apply_at(state: &mut State, secs: u64, msg: Msg) -> (Changed, Vec<Effect>) {
    let mut effects = Vec::new();
    let changed = update(state, at(secs), msg, &mut effects);
    effects.retain(|effect| !matches!(effect, Effect::WatchEdges(_)));
    (changed, effects)
}

/// Long past the quiet start.
fn apply(state: &mut State, msg: Msg) -> (Changed, Vec<Effect>) {
    apply_at(state, 30, msg)
}

/// Studio, started and listening, with `desk` kept by an earlier start.
fn with_desk(desk: Vec<Placed>) -> State {
    let mut state = State::new(studio(), fingerprint(STUDIO));
    let _ = apply_at(&mut state, 0, Msg::Started);
    let _ = apply_at(&mut state, 0, Msg::Listening(port(24800)));
    let _ = apply_at(&mut state, 0, Msg::DeskRecalled(Ok(desk)));
    state
}

fn started() -> State {
    with_desk(vec![studio_placed()])
}

fn heard(computer: Computer) -> Msg {
    Msg::NearbyHeard(Nearby {
        computer,
        addresses: vec![address()],
    })
}

fn address() -> SocketAddr {
    "192.168.0.40:24801"
        .parse()
        .expect("a test address is an IP and a port")
}

fn stood(number: u64, other: u8) -> Msg {
    Msg::Connected {
        connection: connection(number),
        peer: Peer {
            fingerprint: fingerprint(other),
            key_exchange: KeyExchange::PostQuantum,
            code: the_code(),
        },
        direction: Direction::Dialed,
        address: address(),
    }
}

fn received(number: u64, message: Message) -> Msg {
    Msg::Received {
        connection: connection(number),
        message,
    }
}

/// `from` placed studio at `cell` of its desk, and arranges the two.
fn pair(number: u64, from: &Computer, cell: Cell) -> Msg {
    received(
        number,
        Message::Pair {
            name: from.name.clone(),
            os: from.os,
            cell,
        },
    )
}

fn send(number: u64, message: Message) -> Effect {
    Effect::Send {
        connection: connection(number),
        message,
    }
}

/// What studio tells a computer it arranges: where it is on studio's desk.
fn told_where(number: u64, cell: Cell) -> Effect {
    send(
        number,
        Message::Pair {
            name: studio().name,
            os: studio().os,
            cell,
        },
    )
}

fn enter(computer: &Computer, code: PairingCode) -> Msg {
    Msg::EnterPairingCode {
        computer: computer.id.clone(),
        code,
    }
}

/// Air placed studio at (3, 1) of its desk, so it asks studio's user for the code.
fn asked_by_air() -> State {
    let mut state = started();
    let _ = apply(&mut state, stood(1, AIR));
    let _ = apply(&mut state, pair(1, &air(), cell(3, 1)));
    state
}

/// Studio's user typed the code: air is on studio's desk at (1, 1), arranged by air.
fn following_air() -> State {
    let mut state = asked_by_air();
    let _ = apply(&mut state, enter(&air(), the_code()));
    state
}

/// Studio's user placed air at (3, 1) while a connection to it stands.
fn air_placed_here() -> State {
    let mut state = started();
    let _ = apply(&mut state, heard(air()));
    let _ = apply(&mut state, stood(1, AIR));
    let _ = apply(
        &mut state,
        Msg::Place {
            computer: air().id,
            cell: cell(3, 1),
        },
    );
    state
}

fn ask(computer: Computer, wrong: u8) -> PairingAsk {
    PairingAsk { computer, wrong }
}

fn status_of(state: &State, computer: &Computer) -> Option<ComputerStatus> {
    state
        .snapshot()
        .desk
        .iter()
        .find(|on_desk| on_desk.computer.id == computer.id)
        .map(|on_desk| on_desk.status)
}

#[test]
fn placing_a_connected_computer_tells_it_where_it_is_and_shows_the_code() {
    let mut state = started();
    let _ = apply(&mut state, heard(air()));
    let _ = apply(&mut state, stood(1, AIR));

    let (changed, effects) = apply(
        &mut state,
        Msg::Place {
            computer: air().id,
            cell: cell(3, 1),
        },
    );

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            Effect::KeepDesk(vec![
                studio_placed(),
                placed(air(), cell(3, 1), Arranger::ThisComputer)
            ]),
            told_where(1, cell(3, 1)),
        ]
    );
    assert_eq!(
        status_of(&state, &air()),
        Some(ComputerStatus::Waiting(the_code()))
    );
}

#[test]
fn a_computer_that_placed_this_one_asks_for_its_code_and_the_os_tells_while_the_window_is_inactive()
{
    let mut state = started();
    let _ = apply(&mut state, stood(1, AIR));

    let (changed, effects) = apply(&mut state, pair(1, &air(), cell(3, 1)));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [Effect::Notify(Notice {
            kind: NoticeKind::PairingAsked,
            computer: air(),
        })]
    );
    assert_eq!(state.snapshot().pairing, Some(ask(air(), 0)));
    assert!(status_of(&state, &air()).is_none(), "not on the desk yet");
}

#[test]
fn an_ask_while_the_window_is_active_is_only_in_the_window() {
    let mut state = started();
    let _ = apply(&mut state, Msg::WindowFocus(WindowFocus::Active));
    let _ = apply(&mut state, stood(1, AIR));

    let (_, effects) = apply(&mut state, pair(1, &air(), cell(3, 1)));

    assert_eq!(effects, []);
    assert_eq!(state.snapshot().pairing, Some(ask(air(), 0)));
}

#[test]
fn the_right_code_shows_it_in_the_mirrored_cell_arranged_by_it_and_pairs() {
    let mut state = asked_by_air();

    let (changed, effects) = apply(&mut state, enter(&air(), the_code()));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            Effect::KeepDesk(vec![
                studio_placed(),
                placed(air(), cell(1, 1), Arranger::Other)
            ]),
            send(1, Message::Accepted),
        ]
    );
    let snapshot = state.snapshot();
    assert_eq!(snapshot.pairing, None);
    assert_eq!(snapshot.notice, None, "the user paired them just now");
    assert_eq!(status_of(&state, &air()), Some(ComputerStatus::Connected));
    assert_eq!(snapshot.desk[1].arranger, Arranger::Other);
}

#[test]
fn with_the_mirrored_cell_taken_it_goes_to_the_nearest_free_one() {
    let mut state = with_desk(vec![
        studio_placed(),
        placed(mini(), cell(1, 1), Arranger::ThisComputer),
    ]);
    let _ = apply(&mut state, stood(1, AIR));
    let _ = apply(&mut state, pair(1, &air(), cell(3, 1)));

    let _ = apply(&mut state, enter(&air(), the_code()));

    // (0, 1), (1, 0) and (1, 2) are one step away and two from the middle: the first in reading order wins.
    let air_cell = state.snapshot().desk[2].cell;
    assert_eq!(air_cell, cell(1, 0));
}

#[test]
fn a_wrong_code_is_counted_and_the_last_try_declines() {
    let mut state = asked_by_air();

    for wrong in 1..=2 {
        let (changed, effects) = apply(&mut state, enter(&air(), a_wrong_code()));
        assert_eq!(changed, Changed::Yes);
        assert_eq!(effects, []);
        assert_eq!(state.snapshot().pairing, Some(ask(air(), wrong)));
    }
    let (_, effects) = apply(&mut state, enter(&air(), a_wrong_code()));

    assert_eq!(effects, [send(1, Message::Decline)]);
    assert_eq!(state.snapshot().pairing, None);
    assert!(status_of(&state, &air()).is_none());
}

#[test]
fn an_ask_left_unanswered_is_declined_after_two_minutes() {
    let mut state = asked_by_air();
    let asked_at = 30;
    let just_before = asked_at + PAIRING_PATIENCE.as_secs() - 1;
    let round_trip = || Msg::RoundTrip {
        connection: connection(1),
        round_trip: Duration::from_millis(3),
    };

    let (_, before) = apply_at(&mut state, just_before, round_trip());
    assert_eq!(before, []);
    assert_eq!(state.snapshot().pairing, Some(ask(air(), 0)));

    let (changed, effects) = apply_at(&mut state, just_before + 1, round_trip());
    assert_eq!(changed, Changed::Yes);
    assert_eq!(effects, [send(1, Message::Decline)]);
    assert_eq!(state.snapshot().pairing, None);
}

#[test]
fn the_user_declining_says_so() {
    let mut state = asked_by_air();

    let (changed, effects) = apply(&mut state, Msg::DeclinePairing(air().id));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(effects, [send(1, Message::Decline)]);
    assert_eq!(state.snapshot().pairing, None);
}

#[test]
fn a_computer_the_user_ignored_is_declined_without_asking() {
    let mut state = started();
    let _ = apply(&mut state, heard(air()));
    let _ = apply(&mut state, Msg::Ignore(air().id));
    let _ = apply(&mut state, stood(1, AIR));

    let (_, effects) = apply(&mut state, pair(1, &air(), cell(3, 1)));

    assert_eq!(effects, [send(1, Message::Decline)]);
    assert_eq!(state.snapshot().pairing, None);
}

#[test]
fn a_closed_connection_ends_the_ask() {
    let mut state = asked_by_air();

    let _ = apply(&mut state, Msg::ConnectionClosed(connection(1)));

    assert_eq!(state.snapshot().pairing, None);
}

#[test]
fn a_decline_takes_the_card_back_to_the_shelf_with_a_toast() {
    let mut state = air_placed_here();

    let (changed, effects) = apply(&mut state, received(1, Message::Decline));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(effects, [Effect::KeepDesk(vec![studio_placed()])]);
    let snapshot = state.snapshot();
    assert!(status_of(&state, &air()).is_none());
    assert_eq!(
        snapshot.toast.map(|shown| shown.toast),
        Some(Toast::Declined(air()))
    );
    assert_eq!(snapshot.shelf.len(), 1, "it is back on the shelf");
}

#[test]
fn a_decline_from_a_paired_computer_changes_nothing() {
    let mut state = air_placed_here();
    let _ = apply(&mut state, accepted_on(connection(1)));

    let (changed, effects) = apply(&mut state, received(1, Message::Decline));

    assert_eq!((changed, effects), (Changed::No, vec![]));
    assert_eq!(status_of(&state, &air()), Some(ComputerStatus::Connected));
}

#[test]
fn moving_a_computer_this_one_arranges_tells_it_the_new_cell() {
    let mut state = air_placed_here();
    let _ = apply(&mut state, accepted_on(connection(1)));

    let (_, effects) = apply(
        &mut state,
        Msg::Move {
            computer: air().id,
            cell: cell(2, 0),
        },
    );

    assert_eq!(
        effects,
        [
            Effect::KeepDesk(vec![
                studio_placed(),
                placed(air(), cell(2, 0), Arranger::ThisComputer)
            ]),
            told_where(1, cell(2, 0)),
        ]
    );
}

#[test]
fn a_computer_that_arranges_the_two_moves_and_this_desk_mirrors_it() {
    let mut state = following_air();

    let (changed, effects) = apply(&mut state, pair(1, &air(), cell(2, 0)));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            Effect::KeepDesk(vec![
                studio_placed(),
                placed(air(), cell(2, 2), Arranger::Other)
            ]),
            send(1, Message::Accepted),
        ]
    );
    assert_eq!(state.snapshot().notice, None, "still paired: no news");
}

#[test]
fn a_computer_that_arranges_the_two_cannot_be_moved_here() {
    let mut state = following_air();

    for msg in [
        Msg::Move {
            computer: air().id,
            cell: cell(0, 0),
        },
        Msg::Nudge {
            computer: air().id,
            toward: Edge::Top,
        },
    ] {
        assert_eq!(
            apply(&mut state, msg.clone()),
            (Changed::No, vec![]),
            "{msg:?}"
        );
    }
    assert_eq!(state.snapshot().desk[1].cell, cell(1, 1));
}

#[test]
fn a_computer_that_arranges_the_two_is_not_moved_by_dropping_another_on_it() {
    let mut state = following_air();
    let _ = apply(&mut state, heard(mini()));
    let _ = apply(
        &mut state,
        Msg::Place {
            computer: mini().id,
            cell: cell(0, 0),
        },
    );

    let refused = apply(
        &mut state,
        Msg::Move {
            computer: mini().id,
            cell: cell(1, 1),
        },
    );

    assert_eq!(refused, (Changed::No, vec![]));
    assert_eq!(state.snapshot().desk[1].cell, cell(1, 1));
}

#[test]
fn ending_the_pairing_here_takes_it_off_and_tells_it() {
    for mut state in [following_air(), {
        let mut state = air_placed_here();
        let _ = apply(&mut state, accepted_on(connection(1)));
        state
    }] {
        let (changed, effects) = apply(&mut state, Msg::UndoPlace(air().id));

        assert_eq!(changed, Changed::Yes);
        assert_eq!(
            effects,
            [
                send(1, Message::Unpair),
                Effect::KeepDesk(vec![studio_placed()])
            ]
        );
        assert!(status_of(&state, &air()).is_none());
    }
}

#[test]
fn a_pairing_ended_there_takes_it_off_here_with_a_notice() {
    let mut state = following_air();

    let (changed, effects) = apply(&mut state, received(1, Message::Unpair));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            Effect::Notify(Notice {
                kind: NoticeKind::PairingEnded,
                computer: air(),
            }),
            Effect::KeepDesk(vec![studio_placed()])
        ]
    );
    assert!(status_of(&state, &air()).is_none());
}

#[test]
fn after_the_pairing_ended_a_new_one_starts_with_the_code_again() {
    let mut state = following_air();
    let _ = apply(&mut state, received(1, Message::Unpair));

    let (_, effects) = apply(&mut state, pair(1, &air(), cell(3, 1)));

    assert_eq!(state.snapshot().pairing, Some(ask(air(), 0)));
    assert!(
        !effects.contains(&send(1, Message::Accepted)),
        "{effects:?}"
    );
}

#[test]
fn an_unpair_while_asking_ends_the_ask() {
    let mut state = asked_by_air();

    let (changed, _) = apply(&mut state, received(1, Message::Unpair));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(state.snapshot().pairing, None);
}

#[test]
fn a_computer_that_has_this_one_but_is_not_on_this_desk_is_told_to_take_it_off() {
    let mut state = started();
    let _ = apply(&mut state, stood(1, AIR));

    let (_, effects) = apply(&mut state, accepted_on(connection(1)));

    assert_eq!(effects, [send(1, Message::Unpair)]);
}

#[test]
fn a_connection_to_a_computer_this_one_follows_says_it_has_it() {
    let mut state = with_desk(vec![
        studio_placed(),
        placed(air(), cell(1, 1), Arranger::Other),
    ]);

    let (_, effects) = apply(&mut state, stood(1, AIR));

    assert_eq!(effects, [send(1, Message::Accepted)]);
    assert_eq!(
        status_of(&state, &air()),
        Some(ComputerStatus::Offline),
        "until it says where it has this one"
    );
}

#[test]
fn when_both_arrange_the_smaller_fingerprint_keeps_arranging() {
    let mut state = with_desk(vec![
        studio_placed(),
        placed(air(), cell(3, 1), Arranger::ThisComputer),
    ]);
    let (_, greeting) = apply(&mut state, stood(1, AIR));
    assert_eq!(greeting, [told_where(1, cell(3, 1))]);

    let (changed, effects) = apply(&mut state, pair(1, &air(), cell(0, 0)));

    assert_eq!((changed, effects), (Changed::No, vec![]));
    assert_eq!(state.snapshot().desk[1].cell, cell(3, 1));
    assert_eq!(state.snapshot().desk[1].arranger, Arranger::ThisComputer);
}

#[test]
fn when_both_arrange_the_larger_fingerprint_follows_the_smaller() {
    let mut state = with_desk(vec![
        studio_placed(),
        placed(mini(), cell(3, 1), Arranger::ThisComputer),
    ]);
    let _ = apply(&mut state, stood(1, MINI));

    let (changed, effects) = apply(&mut state, pair(1, &mini(), cell(2, 0)));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            Effect::KeepDesk(vec![
                studio_placed(),
                placed(mini(), cell(2, 2), Arranger::Other)
            ]),
            send(1, Message::Accepted),
            Effect::Notify(Notice {
                kind: NoticeKind::Connected,
                computer: mini(),
            }),
        ]
    );
    assert_eq!(status_of(&state, &mini()), Some(ComputerStatus::Connected));
}

#[test]
fn when_both_follow_the_smaller_fingerprint_arranges() {
    let mut state = with_desk(vec![
        studio_placed(),
        placed(air(), cell(1, 1), Arranger::Other),
    ]);
    let _ = apply(&mut state, stood(1, AIR));

    let (changed, effects) = apply(&mut state, accepted_on(connection(1)));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            Effect::KeepDesk(vec![
                studio_placed(),
                placed(air(), cell(1, 1), Arranger::ThisComputer)
            ]),
            told_where(1, cell(1, 1)),
        ]
    );
}

#[test]
fn a_code_for_a_computer_that_does_not_ask_changes_nothing() {
    let mut state = started();
    let _ = apply(&mut state, stood(1, AIR));

    assert_eq!(
        apply(&mut state, enter(&air(), the_code())),
        (Changed::No, vec![])
    );
}

#[test]
fn a_kept_desk_is_centred_on_this_computer() {
    let state = with_desk(vec![
        placed(studio(), cell(1, 1), Arranger::ThisComputer),
        placed(air(), cell(2, 1), Arranger::ThisComputer),
    ]);

    let desk = state.snapshot().desk;
    assert_eq!(desk[0].cell, Cell::MIDDLE);
    assert_eq!(desk[1].cell, cell(3, 1), "shifted by the same step");
}
