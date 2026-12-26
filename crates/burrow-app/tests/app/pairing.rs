//! Pairing (`PLAN.md` §1): the ask, the code, the answer, and who arranges the two afterwards. `update` only. This
//! computer is studio, fingerprint 5; air is 8 (larger) and mini is 3 (smaller). Old air is 9: air under a key it had
//! before, with air's name and system.

use std::net::SocketAddr;
use std::time::Duration;

use burrow_app::port::transport::{
    ConnectionId, Direction, KeyExchange, Message, Pairing, Peer, Trust, Typed, Verdict,
};
use burrow_app::{
    Changed, ComputerStatus, Disagreement, Effect, Msg, PairingAsk, State, Toast, update,
};
use burrow_domain::{
    Along, Arranger, Cell, Computer, ComputerName, Copied, Edge, InputStatus, Nearby, Notice,
    NoticeKind, PAIRING_PATIENCE, PairingCode, Placed, WindowFocus,
};
use burrow_testkit::build::{
    accepted_on, at, code_typed_there, come_home, computer_with_fingerprint, fingerprint, keeps,
    pairing_code, port,
};

const STUDIO: u8 = 5;
const AIR: u8 = 8;
const MINI: u8 = 3;
const OLD_AIR: u8 = 9;

/// What each end of every test connection shows.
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

fn old_air() -> Computer {
    computer_with_fingerprint(OLD_AIR, "air")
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
    effects.retain(|effect| {
        !matches!(
            effect,
            Effect::WatchEdges(_)
                | Effect::Send {
                    message: Message::Access(_),
                    ..
                }
        )
    });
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
    for msg in come_home(desk) {
        let _ = apply_at(&mut state, 0, msg);
    }
    let _ = apply_at(&mut state, 0, Msg::Listening(port(24800)));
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

/// `from` placed studio at `cell` of its desk, and shows a code for studio's user to type.
fn pair(number: u64, from: &Computer, cell: Cell) -> Msg {
    pair_as(number, from, cell, Trust::WaitsForCode)
}

/// `from`, which trusts studio, has it at `cell` of its desk and arranges the two.
fn pair_trusted(number: u64, from: &Computer, cell: Cell) -> Msg {
    pair_as(number, from, cell, Trust::Given)
}

fn pair_as(number: u64, from: &Computer, cell: Cell, trust: Trust) -> Msg {
    received(
        number,
        Message::Pair {
            name: from.name.clone(),
            os: from.os,
            cell,
            trust,
        },
    )
}

fn send(number: u64, message: Message) -> Effect {
    Effect::Send {
        connection: connection(number),
        message,
    }
}

/// What studio tells a computer it trusts and arranges: where it is on studio's desk.
fn told_where(number: u64, cell: Cell) -> Effect {
    told_as(number, cell, Trust::Given)
}

/// What studio tells a computer its user placed: where, and that its code is to be typed there.
fn asked_there(number: u64, cell: Cell) -> Effect {
    told_as(number, cell, Trust::WaitsForCode)
}

fn told_as(number: u64, cell: Cell, trust: Trust) -> Effect {
    send(
        number,
        Message::Pair {
            name: studio().name,
            os: studio().os,
            cell,
            trust,
        },
    )
}

fn enter(computer: &Computer, code: PairingCode) -> Msg {
    Msg::EnterPairingCode {
        computer: computer.id.clone(),
        code,
        replacing: None,
    }
}

/// The user typed the code and said the computer that asks is `old` under a new key.
fn enter_replacing(computer: &Computer, code: PairingCode, old: &Computer) -> Msg {
    Msg::EnterPairingCode {
        computer: computer.id.clone(),
        code,
        replacing: Some(old.id.clone()),
    }
}

/// Studio's user types a code, and the transport holds it against the one the other computer shows: what the verdict
/// decides.
fn typed(state: &mut State, entered: Msg) -> (Changed, Vec<Effect>) {
    let (changed, effects) = apply(state, entered);
    let [Effect::CheckCode { connection, code }] = effects[..] else {
        panic!("the code goes to the transport, and nothing else happens: {effects:?}");
    };
    assert_eq!(changed, Changed::No, "nothing is known yet");
    let verdict = if code == the_code() {
        Verdict::Right
    } else {
        Verdict::Wrong
    };
    apply(state, checked(connection, Typed::Here, verdict))
}

fn checked(connection: ConnectionId, typed: Typed, verdict: Verdict) -> Msg {
    Msg::CodeChecked {
        connection,
        typed,
        verdict,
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
    let _ = typed(&mut state, enter(&air(), the_code()));
    state
}

/// Studio's user placed air at (3, 1), typed the code studio shows on it, and air said it accepted.
fn paired_with_air_placed_here() -> State {
    let mut state = air_placed_here();
    let _ = apply(&mut state, code_typed_there(connection(1)));
    let _ = apply(&mut state, accepted_on(connection(1)));
    state
}

/// Studio's user placed air at (3, 1) while a connection to it stands. Its code is not typed there yet.
fn air_placed_here() -> State {
    placed_here(&air(), AIR)
}

/// As `air_placed_here`, with the computer whose fingerprint is `other`.
fn placed_here(computer: &Computer, other: u8) -> State {
    let mut state = started();
    let _ = apply(&mut state, heard(computer.clone()));
    let _ = apply(&mut state, stood(1, other));
    let _ = apply(
        &mut state,
        Msg::Place {
            computer: computer.id.clone(),
            cell: cell(3, 1),
        },
    );
    state
}

fn ask(computer: Computer, wrong: u8) -> PairingAsk {
    PairingAsk {
        computer,
        wrong,
        namesake: None,
    }
}

fn disagreement_of(state: &State, computer: &Computer) -> Option<Disagreement> {
    state
        .snapshot()
        .desk
        .into_iter()
        .find(|on_desk| on_desk.computer.id == computer.id)
        .and_then(|on_desk| on_desk.disagreement)
}

fn name(text: &str) -> ComputerName {
    ComputerName::from_claim(text).expect("a test name has letters")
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
    let expected = Effect::ExpectCode(connection(1));
    assert_eq!(effects, [expected, asked_there(1, cell(3, 1))]);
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
        [Effect::Notify(Notice::of(NoticeKind::PairingAsked, air()))]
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

    let (changed, effects) = typed(&mut state, enter(&air(), the_code()));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            keeps(vec![placed(air(), cell(1, 1), Arranger::Other)]),
            send(1, Message::Accepted),
            Effect::SetPairing {
                connection: connection(1),
                pairing: Pairing::OnDesk,
            },
        ]
    );
    let snapshot = state.snapshot();
    assert_eq!(snapshot.pairing, None);
    assert_eq!(snapshot.notice, None, "the user paired them just now");
    assert_eq!(status_of(&state, &air()), Some(ComputerStatus::Connected));
    assert_eq!(snapshot.desk[1].arranger, Arranger::Other);
}

#[test]
fn with_the_mirrored_cell_taken_it_stands_elsewhere_and_both_are_told_the_desks_disagree() {
    let mut state = with_desk(vec![
        studio_placed(),
        placed(mini(), cell(1, 1), Arranger::ThisComputer),
    ]);
    let _ = apply(&mut state, stood(1, AIR));
    let _ = apply(&mut state, pair(1, &air(), cell(3, 1)));

    let (changed, effects) = typed(&mut state, enter(&air(), the_code()));

    // (0, 1), (1, 0) and (1, 2) are one step away and two from the middle: the first in reading order wins.
    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            keeps(vec![
                placed(mini(), cell(1, 1), Arranger::ThisComputer),
                placed(air(), cell(1, 0), Arranger::Other),
            ]),
            send(
                1,
                Message::Taken {
                    cell: cell(3, 1),
                    by: mini().name,
                }
            ),
            Effect::SetPairing {
                connection: connection(1),
                pairing: Pairing::OnDesk,
            },
        ]
    );
    assert_eq!(status_of(&state, &air()), Some(ComputerStatus::Connected));
    assert_eq!(
        disagreement_of(&state, &air()),
        Some(Disagreement::Here { by: mini() })
    );
    assert_eq!(disagreement_of(&state, &mini()), None);
}

#[test]
fn once_the_computer_in_the_way_is_taken_off_the_one_kept_out_moves_in_and_the_desks_agree() {
    let mut state = with_desk(vec![
        studio_placed(),
        placed(mini(), cell(1, 1), Arranger::ThisComputer),
    ]);
    let _ = apply(&mut state, stood(1, AIR));
    let _ = apply(&mut state, pair(1, &air(), cell(3, 1)));
    let _ = typed(&mut state, enter(&air(), the_code()));

    let (changed, effects) = apply(&mut state, Msg::UndoPlace(mini().id));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            keeps(vec![placed(air(), cell(1, 0), Arranger::Other)]),
            keeps(vec![placed(air(), cell(1, 1), Arranger::Other)]),
            send(1, Message::Accepted),
        ]
    );
    assert_eq!(disagreement_of(&state, &air()), None);
}

#[test]
fn a_move_to_a_cell_taken_here_leaves_it_where_it_stood_and_says_so() {
    let mut state = with_desk(vec![
        studio_placed(),
        placed(mini(), cell(2, 2), Arranger::ThisComputer),
    ]);
    let _ = apply(&mut state, stood(1, AIR));
    let _ = apply(&mut state, pair(1, &air(), cell(3, 1)));
    let _ = typed(&mut state, enter(&air(), the_code()));

    // Air puts studio above itself, so studio is asked to show air below: mini's cell.
    let (changed, effects) = apply(&mut state, pair_trusted(1, &air(), cell(2, 0)));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [send(
            1,
            Message::Taken {
                cell: cell(2, 0),
                by: mini().name,
            }
        )]
    );
    assert_eq!(state.snapshot().desk[2].cell, cell(1, 1), "it did not move");
    assert_eq!(
        disagreement_of(&state, &air()),
        Some(Disagreement::Here { by: mini() })
    );

    let (_, effects) = apply(&mut state, pair_trusted(1, &air(), cell(3, 1)));
    assert_eq!(effects, [send(1, Message::Accepted)], "back where it was");
    assert_eq!(disagreement_of(&state, &air()), None);
}

#[test]
fn a_computer_this_one_arranges_that_has_another_where_this_one_belongs_is_paired_and_disagrees() {
    let mut state = air_placed_here();
    let _ = apply(&mut state, code_typed_there(connection(1)));

    let (changed, _) = apply(
        &mut state,
        received(
            1,
            Message::Taken {
                cell: cell(3, 1),
                by: name("macpro-xiyo"),
            },
        ),
    );

    assert_eq!(changed, Changed::Yes);
    assert_eq!(status_of(&state, &air()), Some(ComputerStatus::Connected));
    assert_eq!(
        disagreement_of(&state, &air()),
        Some(Disagreement::There {
            by: name("macpro-xiyo")
        })
    );

    let (changed, effects) = apply(&mut state, accepted_on(connection(1)));
    assert_eq!(changed, Changed::Yes, "the desks agree now");
    assert_eq!(effects, []);
    assert_eq!(disagreement_of(&state, &air()), None);
}

#[test]
fn a_taken_cell_said_of_where_it_was_before_is_not_held_against_it() {
    let mut state = paired_with_air_placed_here();
    let _ = apply(
        &mut state,
        Msg::Move {
            computer: air().id,
            cell: cell(2, 0),
        },
    );

    let _ = apply(
        &mut state,
        received(
            1,
            Message::Taken {
                cell: cell(3, 1),
                by: name("mini"),
            },
        ),
    );

    assert_eq!(disagreement_of(&state, &air()), None);
}

#[test]
fn a_disagreement_ends_with_the_pairing() {
    let mut state = air_placed_here();
    let _ = apply(
        &mut state,
        received(
            1,
            Message::Taken {
                cell: cell(3, 1),
                by: name("mini"),
            },
        ),
    );

    let _ = apply(&mut state, received(1, Message::Unpair));
    let _ = apply(
        &mut state,
        Msg::Place {
            computer: air().id,
            cell: cell(3, 1),
        },
    );

    assert_eq!(disagreement_of(&state, &air()), None);
}

/// Studio keeps air under the key it had before at (1, 1), arranged by it; air, under its new key, placed studio at
/// (3, 1), so it asks for (1, 1) here (#66).
fn asked_by_air_with_its_old_key_on_the_desk() -> State {
    let mut state = with_desk(vec![
        studio_placed(),
        placed(old_air(), cell(1, 1), Arranger::Other),
        placed(mini(), cell(0, 0), Arranger::ThisComputer),
    ]);
    let _ = apply(&mut state, stood(1, AIR));
    let _ = apply(&mut state, pair(1, &air(), cell(3, 1)));
    state
}

#[test]
fn an_ask_from_a_computer_named_like_one_on_the_desk_offers_to_replace_it() {
    let state = asked_by_air_with_its_old_key_on_the_desk();

    assert_eq!(
        state.snapshot().pairing,
        Some(PairingAsk {
            computer: air(),
            wrong: 0,
            namesake: Some(old_air()),
        })
    );
}

#[test]
fn a_computer_of_the_same_name_that_is_connected_is_another_computer() {
    let mut state = asked_by_air_with_its_old_key_on_the_desk();

    let _ = apply(&mut state, stood(2, OLD_AIR));

    assert_eq!(state.snapshot().pairing.and_then(|ask| ask.namesake), None);
}

#[test]
fn the_right_code_replacing_the_old_key_takes_it_off_and_puts_the_new_one_where_it_asks() {
    let mut state = asked_by_air_with_its_old_key_on_the_desk();

    let (changed, effects) = typed(&mut state, enter_replacing(&air(), the_code(), &old_air()));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            keeps(vec![
                placed(mini(), cell(0, 0), Arranger::ThisComputer),
                placed(air(), cell(1, 1), Arranger::Other),
            ]),
            send(1, Message::Accepted),
            Effect::SetPairing {
                connection: connection(1),
                pairing: Pairing::OnDesk,
            },
        ]
    );
    assert_eq!(status_of(&state, &old_air()), None, "no longer trusted");
    assert_eq!(disagreement_of(&state, &air()), None);
}

#[test]
fn the_right_code_without_replacing_keeps_both_and_the_desks_disagree() {
    let mut state = asked_by_air_with_its_old_key_on_the_desk();

    let (_, effects) = typed(&mut state, enter(&air(), the_code()));

    assert!(effects.contains(&send(
        1,
        Message::Taken {
            cell: cell(3, 1),
            by: old_air().name,
        }
    )));
    assert_eq!(
        status_of(&state, &old_air()),
        Some(ComputerStatus::Offline),
        "never replaced by name alone"
    );
    assert_eq!(
        disagreement_of(&state, &air()),
        Some(Disagreement::Here { by: old_air() })
    );
}

#[test]
fn only_a_namesake_is_replaced() {
    let mut state = asked_by_air_with_its_old_key_on_the_desk();

    let _ = typed(&mut state, enter_replacing(&air(), the_code(), &mini()));

    assert_eq!(status_of(&state, &mini()), Some(ComputerStatus::Offline));
    assert_eq!(status_of(&state, &old_air()), Some(ComputerStatus::Offline));
}

#[test]
fn a_wrong_code_replaces_nothing() {
    let mut state = asked_by_air_with_its_old_key_on_the_desk();

    let _ = typed(
        &mut state,
        enter_replacing(&air(), a_wrong_code(), &old_air()),
    );

    assert_eq!(status_of(&state, &old_air()), Some(ComputerStatus::Offline));
}

#[test]
fn a_wrong_code_is_counted_and_the_last_try_declines() {
    let mut state = asked_by_air();

    for wrong in 1..=2 {
        let (changed, effects) = typed(&mut state, enter(&air(), a_wrong_code()));
        assert_eq!(changed, Changed::Yes);
        assert_eq!(effects, []);
        assert_eq!(state.snapshot().pairing, Some(ask(air(), wrong)));
    }
    let (_, effects) = typed(&mut state, enter(&air(), a_wrong_code()));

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
    assert_eq!(effects, [keeps(Vec::new())]);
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
    let mut state = paired_with_air_placed_here();

    let (changed, effects) = apply(&mut state, received(1, Message::Decline));

    assert_eq!((changed, effects), (Changed::No, vec![]));
    assert_eq!(status_of(&state, &air()), Some(ComputerStatus::Connected));
}

#[test]
fn moving_a_computer_this_one_arranges_tells_it_the_new_cell() {
    let mut state = paired_with_air_placed_here();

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
            keeps(vec![placed(air(), cell(2, 0), Arranger::ThisComputer)]),
            told_where(1, cell(2, 0)),
        ]
    );
}

#[test]
fn a_computer_that_arranges_the_two_moves_and_this_desk_mirrors_it() {
    let mut state = following_air();

    let (changed, effects) = apply(&mut state, pair_trusted(1, &air(), cell(2, 0)));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            keeps(vec![placed(air(), cell(2, 2), Arranger::Other)]),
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
    for mut state in [following_air(), paired_with_air_placed_here()] {
        let (changed, effects) = apply(&mut state, Msg::UndoPlace(air().id));

        assert_eq!(changed, Changed::Yes);
        assert_eq!(
            effects,
            [
                send(1, Message::Unpair),
                keeps(Vec::new()),
                Effect::SetPairing {
                    connection: connection(1),
                    pairing: Pairing::Unpaired,
                },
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
            Effect::Notify(Notice::of(NoticeKind::PairingEnded, air())),
            keeps(Vec::new()),
            Effect::SetPairing {
                connection: connection(1),
                pairing: Pairing::Unpaired,
            },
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
    let expected = Effect::ExpectCode(connection(1));
    assert_eq!(greeting, [expected, told_where(1, cell(3, 1))]);

    let (changed, effects) = apply(&mut state, pair_trusted(1, &air(), cell(0, 0)));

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

    let (changed, effects) = apply(&mut state, pair_trusted(1, &mini(), cell(2, 0)));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            keeps(vec![placed(mini(), cell(2, 2), Arranger::Other)]),
            send(1, Message::Accepted),
            Effect::SetPairing {
                connection: connection(1),
                pairing: Pairing::OnDesk,
            },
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
            keeps(vec![placed(air(), cell(1, 1), Arranger::ThisComputer)]),
            Effect::ExpectCode(connection(1)),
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

/// What a modified build on the same network could say, under the name of a computer the user means (#126).
#[test]
fn nothing_a_computer_says_pairs_it_before_the_code_was_typed_there() {
    let said_by = |computer: &Computer, trust| Message::Pair {
        name: computer.name.clone(),
        os: computer.os,
        cell: cell(1, 1),
        trust,
    };
    let taken = Message::Taken {
        cell: cell(3, 1),
        by: name("mini"),
    };
    // Whichever fingerprint is the smaller. Mini would show its code in place of studio's, but only by a question here.
    for (other, computer, said) in [
        (AIR, air(), Message::Accepted),
        (AIR, air(), taken.clone()),
        (AIR, air(), said_by(&air(), Trust::Given)),
        (AIR, air(), said_by(&air(), Trust::WaitsForCode)),
        (AIR, air(), Message::Access(InputStatus::Allowed)),
        (MINI, mini(), Message::Accepted),
        (MINI, mini(), taken),
        (MINI, mini(), said_by(&mini(), Trust::Given)),
        (MINI, mini(), Message::Access(InputStatus::Allowed)),
    ] {
        let mut state = placed_here(&computer, other);
        let desk = state.snapshot().desk;

        let (changed, effects) = apply(&mut state, received(1, said.clone()));

        assert_eq!((changed, effects), (Changed::No, vec![]), "{said:?}");
        assert_eq!(state.snapshot().desk, desk, "{said:?}");
        assert_eq!(
            status_of(&state, &computer),
            Some(ComputerStatus::Waiting(the_code())),
            "{said:?}"
        );
        // So it gets no clipboard and takes no control.
        let (_, copied) = apply(&mut state, Msg::Copied(Copied::from_text("a password")));
        assert_eq!(copied, [], "{said:?}");
        let enters = Message::Enter {
            edge: Edge::Left,
            along: Along::MIDDLE,
        };
        let (_, entering) = apply(&mut state, received(1, enters));
        assert_eq!(entering, [], "{said:?}");
    }
}

#[test]
fn the_code_typed_there_makes_it_trusted_and_its_answer_pairs_the_two() {
    let mut state = air_placed_here();

    let (_, typed_there) = apply(&mut state, code_typed_there(connection(1)));

    let kept = keeps(vec![placed(air(), cell(3, 1), Arranger::ThisComputer)]);
    assert_eq!(typed_there, [kept]);
    let (changed, _) = apply(&mut state, accepted_on(connection(1)));
    assert_eq!(changed, Changed::Yes);
    assert_eq!(status_of(&state, &air()), Some(ComputerStatus::Connected));
}

#[test]
fn a_wrong_code_typed_there_changes_nothing_until_the_last_try_takes_it_off() {
    let mut state = air_placed_here();
    let wrong = |on| checked(connection(on), Typed::There, Verdict::Wrong);
    let expected = |on| Effect::ExpectCode(connection(on));
    for _ in 0..2 {
        let counted = apply(&mut state, wrong(1));
        assert_eq!(counted, (Changed::No, vec![expected(1)]), "and the next");
    }

    // Dialing again brings no new tries.
    let _ = apply(&mut state, Msg::ConnectionClosed(connection(1)));
    let (_, greeting) = apply(&mut state, stood(2, AIR));
    assert_eq!(greeting, [expected(2), asked_there(2, cell(3, 1))]);
    let (changed, effects) = apply(&mut state, wrong(2));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(effects, [send(2, Message::Unpair), keeps(Vec::new())]);
    assert!(status_of(&state, &air()).is_none());
    assert_eq!(
        state.snapshot().toast.map(|shown| shown.toast),
        Some(Toast::Declined(air()))
    );

    // The right one comes too late.
    let late = apply(&mut state, code_typed_there(connection(2)));
    assert_eq!(late, (Changed::No, vec![]));
    let (_, effects) = apply(&mut state, accepted_on(connection(2)));
    assert_eq!(effects, [send(2, Message::Unpair)]);
}

/// One that got a verdict on its guesses at any other time would know the code before the user places it.
#[test]
fn a_code_is_expected_only_while_the_window_shows_it() {
    let expects = |effects: &[Effect]| {
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::ExpectCode(_)))
    };
    let wrong = || checked(connection(1), Typed::There, Verdict::Wrong);
    let mut state = started();
    let _ = apply(&mut state, heard(air()));

    // On the shelf.
    let (_, greeting) = apply(&mut state, stood(1, AIR));
    assert!(!expects(&greeting), "{greeting:?}");
    assert_eq!(apply(&mut state, wrong()), (Changed::No, vec![]));

    // Placed: the window shows the code.
    let place = || Msg::Place {
        computer: air().id,
        cell: cell(3, 1),
    };
    assert!(expects(&apply(&mut state, place()).1));

    // Back on the shelf.
    let (_, effects) = apply(&mut state, Msg::UndoPlace(air().id));
    assert!(!expects(&effects), "{effects:?}");
    assert_eq!(apply(&mut state, wrong()), (Changed::No, vec![]));

    // Paired.
    let _ = apply(&mut state, place());
    let (_, trusted) = apply(&mut state, code_typed_there(connection(1)));
    let (_, paired) = apply(&mut state, accepted_on(connection(1)));
    let (_, moved) = apply(
        &mut state,
        Msg::Move {
            computer: air().id,
            cell: cell(1, 1),
        },
    );
    for effects in [trusted, paired, moved] {
        assert!(!expects(&effects), "{effects:?}");
    }
    assert_eq!(apply(&mut state, wrong()), (Changed::No, vec![]));
}

/// The user gave its key, so this computer trusts it and counts nothing. The other still needs the code.
#[test]
fn a_wrong_code_typed_on_a_trusted_computer_leaves_the_next_one_expected() {
    let mut state = with_desk(vec![
        studio_placed(),
        placed(air(), cell(3, 1), Arranger::ThisComputer),
    ]);
    let _ = apply(&mut state, stood(1, AIR));

    for _ in 0..4 {
        let wrong = checked(connection(1), Typed::There, Verdict::Wrong);
        let expected = Effect::ExpectCode(connection(1));
        assert_eq!(apply(&mut state, wrong), (Changed::No, vec![expected]));
    }
    assert_eq!(
        status_of(&state, &air()),
        Some(ComputerStatus::Waiting(the_code()))
    );
}

#[test]
fn a_computer_that_waits_for_its_code_is_left_out_of_the_desk_that_is_kept() {
    let mut state = with_desk(vec![
        studio_placed(),
        placed(mini(), cell(1, 1), Arranger::ThisComputer),
    ]);
    let _ = apply(&mut state, heard(air()));
    let _ = apply(
        &mut state,
        Msg::Place {
            computer: air().id,
            cell: cell(3, 1),
        },
    );

    let (_, effects) = apply(
        &mut state,
        Msg::Move {
            computer: mini().id,
            cell: cell(1, 0),
        },
    );

    let moved = placed(mini(), cell(1, 0), Arranger::ThisComputer);
    assert_eq!(effects, [keeps(vec![moved])]);
}

/// Studio is 5 and air 8: air's user is asked there, as studio says the same to air.
#[test]
fn of_two_that_placed_each_other_the_smaller_fingerprint_goes_on_showing_its_code() {
    let mut state = air_placed_here();

    let (changed, effects) = apply(&mut state, pair(1, &air(), cell(1, 1)));

    assert_eq!((changed, effects), (Changed::No, vec![]));
    assert_eq!(state.snapshot().pairing, None);
    assert_eq!(
        status_of(&state, &air()),
        Some(ComputerStatus::Waiting(the_code()))
    );
}

/// Studio is 5 and mini 3.
#[test]
fn of_two_that_placed_each_other_the_user_of_the_larger_fingerprint_types_the_code() {
    let mut state = started();
    let _ = apply(&mut state, heard(mini()));
    let _ = apply(&mut state, stood(1, MINI));
    let _ = apply(
        &mut state,
        Msg::Place {
            computer: mini().id,
            cell: cell(3, 1),
        },
    );

    let _ = apply(&mut state, pair(1, &mini(), cell(2, 0)));

    assert_eq!(state.snapshot().pairing, Some(ask(mini(), 0)));
    assert!(
        status_of(&state, &mini()).is_none(),
        "its own placing gives way to the question"
    );
    let (_, effects) = typed(&mut state, enter(&mini(), the_code()));
    assert!(effects.contains(&send(1, Message::Accepted)), "{effects:?}");
    assert_eq!(state.snapshot().desk[1].cell, cell(2, 2), "mirrored");
}

/// Air lost its desk and placed studio anew, so it waits for studio's user, whom studio would not have asked.
#[test]
fn a_trusted_computer_that_waits_for_its_code_again_asks_for_it_and_stays_on_the_desk() {
    let mut state = with_desk(vec![
        studio_placed(),
        placed(air(), cell(1, 1), Arranger::Other),
    ]);
    let _ = apply(&mut state, stood(1, AIR));

    let _ = apply(&mut state, pair(1, &air(), cell(2, 0)));

    assert_eq!(state.snapshot().pairing, Some(ask(air(), 0)));
    assert_eq!(status_of(&state, &air()), Some(ComputerStatus::Offline));
    let (_, effects) = typed(&mut state, enter(&air(), the_code()));
    assert!(effects.contains(&send(1, Message::Accepted)), "{effects:?}");
    assert_eq!(state.snapshot().desk[1].cell, cell(2, 2), "where it asks");
    assert_eq!(status_of(&state, &air()), Some(ComputerStatus::Connected));
}

/// Air's user moved studio before air heard that its code was typed here.
#[test]
fn a_question_that_comes_once_its_code_was_typed_is_followed_and_not_asked_again() {
    let mut state = following_air();

    let (_, effects) = apply(&mut state, pair(1, &air(), cell(2, 0)));

    assert_eq!(state.snapshot().pairing, None);
    assert_eq!(state.snapshot().desk[1].cell, cell(2, 2), "mirrored");
    assert!(effects.contains(&send(1, Message::Accepted)), "{effects:?}");
}

/// Air ended the pairing while the two were apart, and its user placed studio anew. Told no, it has studio on its desk no
/// more, while studio still has it.
#[test]
fn a_computer_on_the_desk_from_before_hears_where_it_stands_once_its_question_is_declined() {
    let mut state = with_desk(vec![
        studio_placed(),
        placed(air(), cell(1, 1), Arranger::ThisComputer),
    ]);
    let _ = apply(&mut state, stood(1, AIR));
    let _ = apply(&mut state, pair(1, &air(), cell(2, 0)));

    let (_, effects) = apply(&mut state, Msg::DeclinePairing(air().id));

    let expected = Effect::ExpectCode(connection(1));
    assert_eq!(
        effects,
        [
            send(1, Message::Decline),
            expected,
            told_where(1, cell(1, 1))
        ]
    );
}

/// Its user gave studio's key there instead.
#[test]
fn a_question_is_gone_once_the_two_are_paired_without_its_answer() {
    let mut state = with_desk(vec![
        studio_placed(),
        placed(air(), cell(1, 1), Arranger::ThisComputer),
    ]);
    let _ = apply(&mut state, stood(1, AIR));
    let _ = apply(&mut state, pair(1, &air(), cell(2, 0)));
    assert_eq!(state.snapshot().pairing, Some(ask(air(), 0)));

    let _ = apply(&mut state, accepted_on(connection(1)));

    assert_eq!(status_of(&state, &air()), Some(ComputerStatus::Connected));
    assert_eq!(state.snapshot().pairing, None);
}

#[test]
fn a_computer_that_asks_for_its_code_is_not_placed_from_the_shelf() {
    let mut state = started();
    let _ = apply(&mut state, heard(air()));
    let _ = apply(&mut state, stood(1, AIR));
    let _ = apply(&mut state, pair(1, &air(), cell(3, 1)));

    let placing = apply(
        &mut state,
        Msg::Place {
            computer: air().id,
            cell: cell(0, 0),
        },
    );

    assert_eq!(placing, (Changed::No, vec![]));
    assert_eq!(state.snapshot().pairing, Some(ask(air(), 0)));
}

#[test]
fn a_second_code_before_the_verdict_is_left_out() {
    let mut state = asked_by_air();
    let _ = apply(&mut state, enter(&air(), a_wrong_code()));

    let second = apply(&mut state, enter(&air(), the_code()));

    assert_eq!(second, (Changed::No, vec![]));
}

#[test]
fn a_verdict_after_the_ask_ended_changes_nothing() {
    let mut state = asked_by_air();
    let _ = apply(&mut state, enter(&air(), the_code()));
    let _ = apply(&mut state, Msg::DeclinePairing(air().id));

    let late = checked(connection(1), Typed::Here, Verdict::Right);

    assert_eq!(apply(&mut state, late), (Changed::No, vec![]));
    assert!(status_of(&state, &air()).is_none());
}

/// Of two connections to air the one studio dialed is kept, and a check on the other never ends. Air asks again on it.
#[test]
fn a_code_can_be_typed_again_when_its_connection_was_replaced_before_the_verdict() {
    let mut state = started();
    let accepted = Msg::Connected {
        connection: connection(1),
        peer: Peer {
            fingerprint: fingerprint(AIR),
            key_exchange: KeyExchange::PostQuantum,
            code: the_code(),
        },
        direction: Direction::Accepted,
        address: address(),
    };
    let _ = apply(&mut state, accepted);
    let _ = apply(&mut state, pair(1, &air(), cell(3, 1)));
    let _ = apply(&mut state, enter(&air(), the_code()));
    let _ = apply(&mut state, stood(2, AIR));
    let _ = apply(&mut state, pair(2, &air(), cell(3, 1)));

    let (_, effects) = typed(&mut state, enter(&air(), the_code()));

    assert!(effects.contains(&send(2, Message::Accepted)), "{effects:?}");
}

#[test]
fn pairing_ask_notifications_wait_ten_seconds_between_asks() {
    let mut state = started();
    let _ = apply_at(&mut state, 60, stood(1, AIR));
    let _ = apply_at(&mut state, 60, stood(2, MINI));

    let (_, first) = apply_at(&mut state, 60, pair(1, &air(), cell(3, 1)));
    assert_eq!(
        first,
        [Effect::Notify(Notice::of(NoticeKind::PairingAsked, air()))]
    );

    // Asking and taking it back in a loop cannot flood OS notifications, even from another computer.
    let _ = apply_at(&mut state, 61, received(1, Message::Unpair));
    let (_, second) = apply_at(&mut state, 61, pair(1, &air(), cell(3, 1)));
    assert_eq!(second, []);
    assert_eq!(state.snapshot().pairing, Some(ask(air(), 0)));

    let (_, other) = apply_at(&mut state, 65, pair(2, &mini(), cell(0, 1)));
    assert_eq!(other, []);

    let _ = apply_at(&mut state, 69, received(1, Message::Unpair));
    let (_, too_soon) = apply_at(&mut state, 69, pair(1, &air(), cell(3, 1)));
    assert_eq!(too_soon, []);

    let _ = apply_at(&mut state, 70, received(1, Message::Unpair));
    let (_, after_pause) = apply_at(&mut state, 70, pair(1, &air(), cell(3, 1)));
    assert_eq!(
        after_pause,
        [Effect::Notify(Notice::of(NoticeKind::PairingAsked, air()))]
    );
}

#[test]
fn an_ask_while_active_does_not_spend_the_os_notification_pause() {
    let mut state = started();
    let _ = apply_at(&mut state, 60, Msg::WindowFocus(WindowFocus::Active));
    let _ = apply_at(&mut state, 60, stood(1, AIR));

    let (_, active) = apply_at(&mut state, 60, pair(1, &air(), cell(3, 1)));
    assert_eq!(active, []);

    let _ = apply_at(&mut state, 61, Msg::WindowFocus(WindowFocus::Inactive));
    let _ = apply_at(&mut state, 61, received(1, Message::Unpair));
    let (_, inactive) = apply_at(&mut state, 61, pair(1, &air(), cell(3, 1)));
    assert_eq!(
        inactive,
        [Effect::Notify(Notice::of(NoticeKind::PairingAsked, air()))]
    );
}
