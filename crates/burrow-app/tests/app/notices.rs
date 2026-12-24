//! Telling that computers were found nearby, connected or dropped off. `update` only.

use std::net::SocketAddr;

use burrow_app::port::transport::{
    ConnectionId, Direction, KeyExchange, Message, Peer, Trust, Typed, Verdict,
};
use burrow_app::{Changed, ComputerStatus, Effect, Msg, State, update};
use burrow_domain::{Cell, Computer, Nearby, Notice, NoticeKind, WindowFocus};
use burrow_testkit::build::{
    accepted_on, at, code_typed_there, come_home, computer, computer_with_fingerprint, fingerprint,
    keeps, pairing_code, port,
};

/// Started and listening at 1 s, so what happens right after is in the quiet start and brings no notice.
fn started() -> State {
    let mut state = State::new(computer("studio", "studio-mac"), fingerprint(5));
    apply_at(&mut state, 1, Msg::Started);
    for msg in come_home(Vec::new()) {
        apply_at(&mut state, 1, msg);
    }
    apply_at(&mut state, 1, Msg::Listening(port(24800)));
    state
}

/// What `update` wants done, leaving out which edges are watched (`control.rs`) and what is said to pair
/// (`pairing.rs`): that is not what these tests are about.
fn apply_at(state: &mut State, secs: u64, msg: Msg) -> Vec<Effect> {
    let mut effects = Vec::new();
    let _ = update(state, at(secs), msg, &mut effects);
    effects.retain(|effect| !matches!(effect, Effect::WatchEdges(_)) && !is_pairing(effect));
    effects
}

fn is_pairing(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::Send {
            message: Message::Pair { .. }
                | Message::Accepted
                | Message::Access(_)
                | Message::Taken { .. }
                | Message::Decline
                | Message::Unpair,
            ..
        } | Effect::ExpectCode(_)
            | Effect::TakeClipboards(_)
            | Effect::RefuseClipboards(_)
    )
}

/// Studio's code was typed on air, and air says it accepted, so the two are paired on `connection`: what comes of it.
fn paired_at(state: &mut State, secs: u64, connection: u64) -> Vec<Effect> {
    let connection = ConnectionId::new(connection);
    let _ = apply_at(state, secs, code_typed_there(connection));
    apply_at(state, secs, accepted_on(connection))
}

/// What the OS is told by `secs` when nothing happens until then.
fn told_by(state: &mut State, secs: u64) -> Vec<Notice> {
    let effects = apply_at(state, secs, Msg::Woke);
    effects
        .into_iter()
        .filter_map(|effect| match effect {
            Effect::Notify(notice) => Some(notice),
            _ => None,
        })
        .collect()
}

fn cell(column: u8, row: u8) -> Cell {
    Cell::new(column, row).expect("a test cell is on the board")
}

/// The other computers: their ids are the fingerprints 8 and 9.
const AIR: u8 = 8;
const PC: u8 = 9;

fn other(number: u8) -> Computer {
    let name = if number == AIR { "air" } else { "pc" };
    computer_with_fingerprint(number, name)
}

fn address_of(number: u8) -> SocketAddr {
    format!("192.168.0.{number}:24801")
        .parse()
        .expect("a test address is an IP and a port")
}

fn heard(number: u8) -> Msg {
    Msg::NearbyHeard(Nearby {
        computer: other(number),
        addresses: vec![address_of(number)],
    })
}

fn placed(number: u8, cell: Cell) -> Msg {
    Msg::Place {
        computer: other(number).id,
        cell,
    }
}

fn stood(connection: u64, number: u8, direction: Direction) -> Msg {
    Msg::Connected {
        connection: ConnectionId::new(connection),
        peer: Peer {
            fingerprint: fingerprint(number),
            key_exchange: KeyExchange::PostQuantum,
            code: pairing_code(0),
        },
        direction,
        address: address_of(number),
    }
}

fn dialed(connection: u64, number: u8) -> Msg {
    stood(connection, number, Direction::Dialed)
}

fn closed(connection: u64) -> Msg {
    Msg::ConnectionClosed(ConnectionId::new(connection))
}

fn news(kind: NoticeKind, number: u8) -> Notice {
    Notice::of(kind, other(number))
}

/// `air` heard at 10 s and placed on the desk, after the quiet start. The window is inactive unless a test says so.
fn with_air_on_the_desk() -> State {
    let mut state = started();
    let _ = apply_at(&mut state, 10, heard(AIR));
    let _ = apply_at(&mut state, 10, placed(AIR, cell(3, 1)));
    state
}

/// `air` connected on connection 0 at 11 s, and told so.
fn with_air_connected() -> State {
    let mut state = with_air_on_the_desk();
    let _ = apply_at(&mut state, 11, dialed(0, AIR));
    let _ = paired_at(&mut state, 11, 0);
    let _ = told_by(&mut state, 14);
    state
}

// --- What is told, and where ------------------------------------------------------------------------------------------

#[test]
fn a_computer_on_the_desk_is_told_by_the_os_once_it_is_paired_while_the_window_is_inactive() {
    let mut state = with_air_on_the_desk();

    let standing = apply_at(&mut state, 11, dialed(0, AIR));
    let pairing = paired_at(&mut state, 11, 0);

    assert_eq!((standing, pairing), (vec![], vec![]), "held for a moment");
    assert!(state.wake_at().is_some_and(|at| at <= self::at(14)));
    assert_eq!(told_by(&mut state, 13), []);
    assert_eq!(
        told_by(&mut state, 14),
        [news(NoticeKind::Connected, AIR)],
        "and it is not told as found: the user placed it meanwhile"
    );
    assert_eq!(told_by(&mut state, 60), [], "once");
}

#[test]
fn a_computer_on_the_desk_is_told_in_the_window_once_it_is_paired_while_the_window_is_active() {
    let mut state = with_air_on_the_desk();
    let _ = apply_at(&mut state, 10, Msg::WindowFocus(WindowFocus::Active));
    let _ = apply_at(&mut state, 11, dialed(0, AIR));
    let _ = paired_at(&mut state, 11, 0);
    assert_eq!(state.snapshot().notice, None);

    let mut effects = Vec::new();
    let changed = update(&mut state, at(14), Msg::Woke, &mut effects);

    assert_eq!(changed, Changed::Yes);
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::Notify(_)))
    );
    let shown = state.snapshot().notice.expect("a notice is shown");
    assert_eq!(shown.notice, news(NoticeKind::Connected, AIR));
}

#[test]
fn a_connected_computer_on_the_desk_that_stays_away_is_told_after_ten_seconds() {
    let mut state = with_air_connected();

    let dropping = apply_at(&mut state, 20, closed(0));

    assert_eq!(dropping, [Effect::Connect(address_of(AIR))], "at once");
    assert_eq!(told_by(&mut state, 29), []);
    assert_eq!(
        told_by(&mut state, 30),
        [news(NoticeKind::Disconnected, AIR)]
    );
}

#[test]
fn a_drop_right_after_connecting_is_told_but_not_dialed_at_once() {
    let mut state = with_air_connected();

    let dropping = apply_at(&mut state, 15, closed(0));

    assert_eq!(dropping, []);
    assert_eq!(
        told_by(&mut state, 25),
        [news(NoticeKind::Disconnected, AIR)]
    );
}

#[test]
fn a_computer_on_the_desk_that_drops_off_before_it_is_paired_is_not_told() {
    let mut state = with_air_on_the_desk();
    let _ = apply_at(&mut state, 11, dialed(0, AIR));

    let dropping = apply_at(&mut state, 20, closed(0));

    assert_eq!(dropping, [Effect::Connect(address_of(AIR))]);
    assert_eq!(told_by(&mut state, 60), []);
}

#[test]
fn a_computer_not_on_the_desk_is_not_told_to_connect_or_drop_off() {
    let mut state = started();
    let _ = apply_at(&mut state, 10, heard(AIR));
    assert_eq!(
        told_by(&mut state, 13),
        [news(NoticeKind::FoundNearby, AIR)]
    );

    let connecting = apply_at(&mut state, 14, dialed(0, AIR));
    let dropping = apply_at(&mut state, 20, closed(0));

    assert_eq!(connecting, []);
    assert_eq!(dropping, [Effect::Connect(address_of(AIR))]);
    assert_eq!(told_by(&mut state, 60), []);
}

#[test]
fn placing_and_taking_back_a_connected_computer_is_not_news() {
    let mut state = started();
    let _ = apply_at(&mut state, 10, heard(AIR));
    let _ = told_by(&mut state, 13);
    let _ = apply_at(&mut state, 14, dialed(0, AIR));

    let placing = apply_at(&mut state, 15, placed(AIR, cell(3, 1)));
    let taking_back = apply_at(&mut state, 16, Msg::UndoPlace(other(AIR).id));

    assert_eq!(placing, []);
    assert_eq!(taking_back, [keeps(Vec::new())]);
    assert_eq!(told_by(&mut state, 60), []);
}

#[test]
fn nothing_about_the_desk_is_told_in_the_quiet_start() {
    let mut state = started();
    let _ = apply_at(&mut state, 1, heard(AIR));
    let _ = apply_at(&mut state, 2, placed(AIR, cell(3, 1)));

    let connecting = apply_at(&mut state, 3, dialed(0, AIR));
    let dropping = apply_at(&mut state, 4, closed(0));
    assert_eq!((connecting, dropping), (vec![], vec![]));
    assert_eq!(told_by(&mut state, 19), []);

    let _ = apply_at(&mut state, 20, dialed(1, AIR));
    let _ = paired_at(&mut state, 20, 1);
    assert_eq!(told_by(&mut state, 23), [news(NoticeKind::Connected, AIR)]);
}

#[test]
fn a_connection_let_go_for_another_is_not_news() {
    // This computer is 5 and the other 8, so of two connections the one this computer dialed is kept.
    let mut state = with_air_on_the_desk();
    let _ = apply_at(&mut state, 11, stood(0, AIR, Direction::Accepted));
    let _ = paired_at(&mut state, 11, 0);
    assert_eq!(told_by(&mut state, 14), [news(NoticeKind::Connected, AIR)]);

    let replacing = apply_at(&mut state, 15, dialed(1, AIR));
    let said_again = paired_at(&mut state, 15, 1);
    let letting_go = apply_at(&mut state, 16, closed(0));

    assert_eq!(replacing, [Effect::CloseConnection(ConnectionId::new(0))]);
    assert_eq!((said_again, letting_go), (vec![], vec![]));
    assert_eq!(told_by(&mut state, 60), []);
}

// --- Computers that come and go tell little (#157) --------------------------------------------------------------------

/// As when Burrow there starts again after an update, or Windows moves its core to another session.
#[test]
fn a_computer_that_is_back_before_it_was_told_as_gone_is_no_news() {
    let mut state = with_air_connected();

    let _ = apply_at(&mut state, 30, closed(0));
    let _ = apply_at(&mut state, 36, dialed(1, AIR));
    let _ = paired_at(&mut state, 36, 1);

    assert_eq!(told_by(&mut state, 120), []);
}

/// The user typed the code it shows, which is no news of its own.
#[test]
fn a_computer_paired_again_with_its_code_before_it_was_told_as_gone_is_no_news() {
    let mut state = with_air_connected();
    let _ = apply_at(&mut state, 20, closed(0));
    let _ = apply_at(&mut state, 21, dialed(1, AIR));
    let on = ConnectionId::new(1);
    let Computer { id, name, os } = other(AIR);
    let asks = Msg::Received {
        connection: on,
        message: Message::Pair {
            name,
            os,
            cell: cell(1, 1),
            trust: Trust::WaitsForCode,
        },
    };
    let _ = apply_at(&mut state, 21, asks);
    let _ = apply_at(
        &mut state,
        22,
        Msg::EnterPairingCode {
            computer: id,
            code: pairing_code(0),
            replacing: None,
        },
    );
    let _ = apply_at(
        &mut state,
        22,
        Msg::CodeChecked {
            connection: on,
            typed: Typed::Here,
            verdict: Verdict::Right,
        },
    );
    assert_eq!(state.snapshot().desk[1].status, ComputerStatus::Connected);

    assert_eq!(told_by(&mut state, 60), []);
}

#[test]
fn a_computer_placed_anew_before_it_was_told_as_connected_is_no_news() {
    let mut state = with_air_on_the_desk();
    let _ = apply_at(&mut state, 11, dialed(0, AIR));
    let _ = paired_at(&mut state, 11, 0);

    let _ = apply_at(&mut state, 12, Msg::UndoPlace(other(AIR).id));
    let _ = apply_at(&mut state, 13, placed(AIR, cell(3, 1)));

    assert_eq!(told_by(&mut state, 60), [], "it waits for its code");
}

#[test]
fn a_connection_that_comes_and_goes_at_once_is_no_news() {
    let mut state = with_air_on_the_desk();
    let _ = apply_at(&mut state, 11, dialed(0, AIR));
    let _ = paired_at(&mut state, 11, 0);
    let _ = apply_at(&mut state, 13, closed(0));

    assert_eq!(told_by(&mut state, 120), []);
}

#[test]
fn a_computer_that_is_back_after_it_was_told_as_gone_is_told_as_connected() {
    let mut state = with_air_connected();
    let _ = apply_at(&mut state, 30, closed(0));
    assert_eq!(
        told_by(&mut state, 40),
        [news(NoticeKind::Disconnected, AIR)]
    );

    let _ = apply_at(&mut state, 50, dialed(1, AIR));
    let _ = paired_at(&mut state, 50, 1);

    assert_eq!(told_by(&mut state, 53), [news(NoticeKind::Connected, AIR)]);
}

#[test]
fn several_that_do_the_same_at_once_are_one_notice() {
    let mut state = with_air_on_the_desk();
    let _ = apply_at(&mut state, 10, heard(PC));
    let _ = apply_at(&mut state, 10, placed(PC, cell(1, 1)));
    for (secs, connection, number) in [(20, 0, AIR), (22, 1, PC)] {
        let _ = apply_at(&mut state, secs, dialed(connection, number));
        let _ = paired_at(&mut state, secs, connection);
    }
    let both = |kind| Notice {
        others: 1,
        ..news(kind, AIR)
    };

    assert_eq!(told_by(&mut state, 23), [both(NoticeKind::Connected)]);
    assert_eq!(told_by(&mut state, 60), [], "the second is not told again");

    let _ = apply_at(&mut state, 61, closed(0));
    let _ = apply_at(&mut state, 65, closed(1));
    assert_eq!(told_by(&mut state, 71), [both(NoticeKind::Disconnected)]);
}

#[test]
fn several_found_at_once_are_one_notice_without_those_that_left_again() {
    let mut state = started();
    for number in [AIR, PC, 10, 11] {
        let _ = apply_at(&mut state, 20, heard(number));
    }
    let _ = apply_at(&mut state, 21, Msg::NearbyGone(other(AIR).id));
    let _ = apply_at(&mut state, 21, Msg::Ignore(other(10).id));

    let found = Notice {
        others: 1,
        ..news(NoticeKind::FoundNearby, PC)
    };
    assert_eq!(told_by(&mut state, 23), [found]);
}

#[test]
fn a_computer_found_before_is_no_news_when_it_is_back() {
    let mut state = started();
    let _ = apply_at(&mut state, 2, heard(AIR));
    let _ = apply_at(&mut state, 20, heard(PC));
    assert_eq!(told_by(&mut state, 23), [news(NoticeKind::FoundNearby, PC)]);

    for number in [AIR, PC] {
        let _ = apply_at(&mut state, 30, Msg::NearbyGone(other(number).id));
        let back = apply_at(&mut state, 40, heard(number));
        assert_eq!(back, [Effect::Connect(address_of(number))], "dialed again");
    }

    assert_eq!(told_by(&mut state, 60), []);
}

/// As a computer does that starts Burrow for the first time and has to start it again for a permission.
#[test]
fn a_computer_that_left_before_it_was_told_as_found_is_news_when_it_is_back() {
    let mut state = started();
    let _ = apply_at(&mut state, 20, heard(AIR));
    let _ = apply_at(&mut state, 21, Msg::NearbyGone(other(AIR).id));
    assert_eq!(told_by(&mut state, 23), []);

    let _ = apply_at(&mut state, 40, heard(AIR));

    assert_eq!(
        told_by(&mut state, 43),
        [news(NoticeKind::FoundNearby, AIR)]
    );
}

#[test]
fn a_computer_found_before_is_no_news_after_this_one_was_away() {
    let mut state = started();
    let _ = apply_at(&mut state, 20, heard(AIR));
    assert_eq!(
        told_by(&mut state, 23),
        [news(NoticeKind::FoundNearby, AIR)]
    );

    let _ = apply_at(&mut state, 30, Msg::StopSharing);
    let _ = apply_at(&mut state, 31, Msg::StartSharing);
    let _ = apply_at(&mut state, 31, Msg::Listening(port(24800)));
    let _ = apply_at(&mut state, 60, heard(AIR));

    assert_eq!(told_by(&mut state, 63), []);
}

#[test]
fn nobody_is_told_as_gone_when_this_computer_leaves_the_network() {
    let mut state = with_air_connected();
    let _ = apply_at(&mut state, 30, closed(0));
    let _ = apply_at(&mut state, 33, Msg::NetworkLeft);

    assert_eq!(told_by(&mut state, 60), []);
}
