//! Telling that a computer on the desk connected or dropped off. `update` only.

use std::net::SocketAddr;

use burrow_app::port::transport::{ConnectionId, Direction, KeyExchange, Message, Peer};
use burrow_app::{Effect, Msg, State, update};
use burrow_domain::{Arranger, Cell, ComputerId, Nearby, Notice, NoticeKind, Placed, WindowFocus};
use burrow_testkit::build::{
    accepted_on, at, computer, computer_with_fingerprint, fingerprint, pairing_code, port,
};

/// Started and listening at 1 s, so what happens right after is in the quiet start and brings no notice.
fn started() -> State {
    let mut state = State::new(computer("studio", "studio-mac"), fingerprint(5));
    apply_at(&mut state, 1, Msg::Started);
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
        } | Effect::TakeClipboards(_)
            | Effect::RefuseClipboards(_)
    )
}

/// Air says it has studio on its desk too, so the two are paired on `connection`.
fn accepted(connection: u64) -> Msg {
    accepted_on(ConnectionId::new(connection))
}

fn cell(column: u8, row: u8) -> Cell {
    Cell::new(column, row).expect("a test cell is on the board")
}

fn socket(text: &str) -> SocketAddr {
    text.parse().expect("a test address is an IP and a port")
}

fn air_address() -> SocketAddr {
    socket("192.168.0.40:24801")
}

fn air_id() -> ComputerId {
    computer_with_fingerprint(8, "air").id
}

/// A computer whose id is fingerprint 8, heard nearby at 192.168.0.40 on port 24801.
fn heard_with_fingerprint() -> Msg {
    Msg::NearbyHeard(Nearby {
        computer: computer_with_fingerprint(8, "air"),
        addresses: vec![socket("192.168.0.40:24801")],
    })
}

fn place_air() -> Msg {
    Msg::Place {
        computer: air_id(),
        cell: cell(3, 1),
    }
}

fn this_placed() -> Placed {
    Placed {
        computer: computer("studio", "studio-mac"),
        cell: Cell::MIDDLE,
        arranger: Arranger::ThisComputer,
    }
}

fn air_placed() -> Placed {
    Placed {
        computer: computer_with_fingerprint(8, "air"),
        cell: cell(3, 1),
        arranger: Arranger::ThisComputer,
    }
}

fn stood(connection: u64, other: u8, direction: Direction, address: SocketAddr) -> Msg {
    Msg::Connected {
        connection: ConnectionId::new(connection),
        peer: Peer {
            fingerprint: fingerprint(other),
            key_exchange: KeyExchange::PostQuantum,
            code: pairing_code(0),
        },
        direction,
        address,
    }
}

fn dialed_and_stood(connection: u64, other: u8, address: SocketAddr) -> Msg {
    stood(connection, other, Direction::Dialed, address)
}

fn closed(connection: u64) -> Msg {
    Msg::ConnectionClosed(ConnectionId::new(connection))
}

/// What is told about `air`, the computer with fingerprint 8.
fn news(kind: NoticeKind) -> Notice {
    Notice {
        kind,
        computer: computer_with_fingerprint(8, "air"),
    }
}

/// `air` heard at 10 s and placed on the desk, after the quiet start. The window is inactive unless a test says so.
fn with_air_on_the_desk() -> State {
    let mut state = started();
    let _ = apply_at(&mut state, 10, heard_with_fingerprint());
    let _ = apply_at(&mut state, 10, place_air());
    state
}

fn notice_number(state: &State) -> u64 {
    state.snapshot().notice.expect("a notice is shown").number
}

#[test]
fn a_computer_on_the_desk_is_told_by_the_os_once_it_is_paired_while_the_window_is_inactive() {
    let mut state = with_air_on_the_desk();

    let standing = apply_at(&mut state, 11, dialed_and_stood(0, 8, air_address()));
    let pairing = apply_at(&mut state, 11, accepted(0));

    assert_eq!(standing, []);
    assert_eq!(pairing, [Effect::Notify(news(NoticeKind::Connected))]);
}

#[test]
fn a_computer_on_the_desk_is_told_in_the_window_once_it_is_paired_while_the_window_is_active() {
    let mut state = started();
    let _ = apply_at(&mut state, 1, Msg::WindowFocus(WindowFocus::Active));
    let _ = apply_at(&mut state, 10, heard_with_fingerprint());
    let found = notice_number(&state);
    let _ = apply_at(&mut state, 10, place_air());
    let _ = apply_at(&mut state, 11, dialed_and_stood(0, 8, air_address()));

    let effects = apply_at(&mut state, 11, accepted(0));

    assert_eq!(effects, []);
    let shown = state.snapshot().notice.expect("a notice is shown");
    assert_eq!(shown.notice, news(NoticeKind::Connected));
    assert_eq!(shown.number, found + 1);
}

#[test]
fn a_connected_computer_on_the_desk_that_drops_off_is_told_before_it_is_dialed_again() {
    let mut state = with_air_on_the_desk();
    let _ = apply_at(&mut state, 11, dialed_and_stood(0, 8, air_address()));
    let _ = apply_at(&mut state, 11, accepted(0));

    let effects = apply_at(&mut state, 20, closed(0));

    assert_eq!(
        effects,
        [
            Effect::Notify(news(NoticeKind::Disconnected)),
            Effect::Connect(air_address())
        ]
    );
}

#[test]
fn a_drop_right_after_connecting_is_told_but_not_dialed_again() {
    let mut state = with_air_on_the_desk();
    let _ = apply_at(&mut state, 11, dialed_and_stood(0, 8, air_address()));
    let _ = apply_at(&mut state, 11, accepted(0));

    let effects = apply_at(&mut state, 12, closed(0));

    assert_eq!(effects, [Effect::Notify(news(NoticeKind::Disconnected))]);
}

#[test]
fn a_computer_on_the_desk_that_drops_off_before_it_is_paired_is_not_told() {
    let mut state = with_air_on_the_desk();
    let _ = apply_at(&mut state, 11, dialed_and_stood(0, 8, air_address()));

    let dropping = apply_at(&mut state, 20, closed(0));

    assert_eq!(dropping, [Effect::Connect(air_address())]);
}

#[test]
fn a_computer_not_on_the_desk_is_not_told_to_connect_or_drop_off() {
    let mut state = started();
    let _ = apply_at(&mut state, 10, heard_with_fingerprint());

    let connecting = apply_at(&mut state, 11, dialed_and_stood(0, 8, air_address()));
    let dropping = apply_at(&mut state, 20, closed(0));

    assert_eq!(connecting, []);
    assert_eq!(dropping, [Effect::Connect(air_address())]);
}

#[test]
fn placing_and_taking_back_a_connected_computer_is_not_news() {
    let mut state = started();
    let _ = apply_at(&mut state, 1, Msg::WindowFocus(WindowFocus::Active));
    let _ = apply_at(&mut state, 10, heard_with_fingerprint());
    let found = notice_number(&state);
    let _ = apply_at(&mut state, 11, dialed_and_stood(0, 8, air_address()));

    let placing = apply_at(&mut state, 12, place_air());
    assert_eq!(
        placing,
        [Effect::KeepDesk(vec![this_placed(), air_placed()])]
    );
    assert_eq!(notice_number(&state), found);

    let taking_back = apply_at(&mut state, 13, Msg::UndoPlace(air_id()));
    assert_eq!(taking_back, [Effect::KeepDesk(vec![this_placed()])]);
    assert_eq!(notice_number(&state), found);
}

#[test]
fn nothing_about_the_desk_is_told_in_the_quiet_start() {
    let mut state = started();
    let _ = apply_at(&mut state, 1, heard_with_fingerprint());
    let _ = apply_at(&mut state, 2, place_air());

    let connecting = apply_at(&mut state, 3, dialed_and_stood(0, 8, air_address()));
    let dropping = apply_at(&mut state, 4, closed(0));
    let _ = apply_at(&mut state, 10, dialed_and_stood(1, 8, air_address()));
    let later = apply_at(&mut state, 10, accepted(1));

    assert_eq!(connecting, []);
    assert_eq!(dropping, []);
    assert_eq!(later, [Effect::Notify(news(NoticeKind::Connected))]);
}

#[test]
fn a_connection_let_go_for_another_is_not_news() {
    // This computer is 5 and the other 8, so of two connections the one this computer dialed is kept.
    let mut state = with_air_on_the_desk();

    let _ = apply_at(
        &mut state,
        11,
        stood(0, 8, Direction::Accepted, air_address()),
    );
    let first = apply_at(&mut state, 11, accepted(0));
    let replacing = apply_at(&mut state, 12, dialed_and_stood(1, 8, air_address()));
    let said_again = apply_at(&mut state, 12, accepted(1));
    let letting_go = apply_at(&mut state, 13, closed(0));

    assert_eq!(first, [Effect::Notify(news(NoticeKind::Connected))]);
    assert_eq!(replacing, [Effect::CloseConnection(ConnectionId::new(0))]);
    assert_eq!(said_again, []);
    assert_eq!(letting_go, []);
}
