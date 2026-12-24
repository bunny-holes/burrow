//! The time a connection takes there and back, as the screen is told it. `update` only.

use std::net::SocketAddr;
use std::time::Duration;

use burrow_app::port::transport::{ConnectionId, Direction, KeyExchange, Message, Peer};
use burrow_app::{Changed, ComputerStatus, Effect, ListeningStatus, Msg, Sharing, State, update};
use burrow_domain::{Cell, ComputerId, Nearby};
use burrow_testkit::build::{
    accepted_on, at, code_typed_there, come_home, computer, computer_with_fingerprint, fingerprint,
    pairing_code, port,
};

/// Started and listening at 1 s.
fn started() -> State {
    let mut state = State::new(computer("studio", "studio-mac"), fingerprint(5));
    let _ = apply(&mut state, Msg::Started);
    let _ = apply(
        &mut state,
        Msg::InputChecked(burrow_app::InputStatus::Allowed),
    );
    for msg in come_home(Vec::new()) {
        let _ = apply(&mut state, msg);
    }
    let _ = apply(&mut state, Msg::Listening(port(24800)));
    state
}

fn apply(state: &mut State, msg: Msg) -> (Changed, Vec<Effect>) {
    let mut effects = Vec::new();
    let changed = update(state, at(10), msg, &mut effects);
    (changed, effects)
}

fn cell(column: u8, row: u8) -> Cell {
    Cell::new(column, row).expect("a test cell is on the board")
}

fn socket(text: &str) -> SocketAddr {
    text.parse().expect("a test address is an IP and a port")
}

/// A computer whose fingerprint is `n`, heard on the desk's network.
fn heard(n: u8, name: &str, host: u8) -> Msg {
    Msg::NearbyHeard(Nearby {
        computer: computer_with_fingerprint(n, name),
        addresses: vec![socket(&format!("192.168.0.{host}:24801"))],
    })
}

fn place(n: u8, name: &str, at: Cell) -> Msg {
    Msg::Place {
        computer: computer_with_fingerprint(n, name).id,
        cell: at,
    }
}

fn stood(connection: u64, other: u8, host: u8) -> Msg {
    Msg::Connected {
        connection: ConnectionId::new(connection),
        peer: Peer {
            fingerprint: fingerprint(other),
            key_exchange: KeyExchange::PostQuantum,
            code: pairing_code(0),
        },
        direction: Direction::Dialed,
        address: socket(&format!("192.168.0.{host}:24801")),
    }
}

/// The other end's user typed the code: the two are paired on `connection`.
fn accepted(connection: u64) -> Msg {
    accepted_on(ConnectionId::new(connection))
}

fn closed(connection: u64) -> Msg {
    Msg::ConnectionClosed(ConnectionId::new(connection))
}

fn measured(connection: u64, millis: u64) -> Msg {
    Msg::RoundTrip {
        connection: ConnectionId::new(connection),
        round_trip: Duration::from_millis(millis),
    }
}

fn millis(values: impl IntoIterator<Item = u64>) -> Vec<Duration> {
    values.into_iter().map(Duration::from_millis).collect()
}

/// `air` (fingerprint 8) on the desk at (3, 1) and connected on connection 0.
fn with_air_connected() -> State {
    let mut state = started();
    let _ = apply(&mut state, heard(8, "air", 40));
    let _ = apply(&mut state, place(8, "air", cell(3, 1)));
    let _ = apply(&mut state, stood(0, 8, 40));
    state
}

/// The round trips the snapshot shows for the computer with this id.
fn round_trips_of(state: &State, id: &ComputerId) -> Vec<Duration> {
    state
        .snapshot()
        .desk
        .into_iter()
        .find(|on_desk| &on_desk.computer.id == id)
        .expect("the computer is on the desk")
        .round_trips
}

fn air_id() -> ComputerId {
    computer_with_fingerprint(8, "air").id
}

#[test]
fn a_round_trip_is_kept_for_the_computer_on_the_desk() {
    let mut state = with_air_connected();

    let (changed, effects) = apply(&mut state, measured(0, 3));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(effects, []);
    assert_eq!(round_trips_of(&state, &air_id()), millis([3]));
}

#[test]
fn round_trips_are_kept_oldest_first_up_to_forty() {
    let mut state = with_air_connected();

    for round_trip in 1..=45 {
        let _ = apply(&mut state, measured(0, round_trip));
    }

    assert_eq!(round_trips_of(&state, &air_id()), millis(6..=45));
}

#[test]
fn a_round_trip_to_a_computer_not_on_the_desk_changes_nothing() {
    let mut state = started();
    let _ = apply(&mut state, heard(8, "air", 40));
    let _ = apply(&mut state, stood(0, 8, 40));
    let before = state.snapshot();

    let (changed, effects) = apply(&mut state, measured(0, 3));

    assert_eq!(changed, Changed::No);
    assert_eq!(effects, []);
    assert_eq!(state.snapshot(), before);
}

#[test]
fn a_round_trip_on_a_connection_it_does_not_know_changes_nothing() {
    let mut state = with_air_connected();
    let before = state.snapshot();

    let (changed, effects) = apply(&mut state, measured(7, 3));

    assert_eq!(changed, Changed::No);
    assert_eq!(effects, []);
    assert_eq!(state.snapshot(), before);
}

#[test]
fn a_closed_connection_takes_its_round_trips_with_it() {
    let mut state = with_air_connected();
    let _ = apply(&mut state, measured(0, 3));
    let _ = apply(&mut state, closed(0));
    assert_eq!(round_trips_of(&state, &air_id()), []);

    // A late word about the connection that closed is not kept.
    let (changed, _) = apply(&mut state, measured(0, 4));
    assert_eq!(changed, Changed::No);

    let _ = apply(&mut state, stood(1, 8, 40));
    assert_eq!(round_trips_of(&state, &air_id()), []);
}

#[test]
fn a_connection_that_replaces_another_starts_with_no_round_trips() {
    // This computer is 5 and the other 8, so of two connections the one this computer dialed is kept.
    let mut state = started();
    let _ = apply(&mut state, heard(8, "air", 40));
    let _ = apply(&mut state, place(8, "air", cell(3, 1)));
    let accepted = Msg::Connected {
        connection: ConnectionId::new(0),
        peer: Peer {
            fingerprint: fingerprint(8),
            key_exchange: KeyExchange::PostQuantum,
            code: pairing_code(0),
        },
        direction: Direction::Accepted,
        address: socket("192.168.0.40:24801"),
    };
    let _ = apply(&mut state, accepted);
    let _ = apply(&mut state, measured(0, 3));

    let _ = apply(&mut state, stood(1, 8, 40));

    assert_eq!(round_trips_of(&state, &air_id()), []);
}

/// This computer in the middle, `air` to its right at (3, 1) and `pi` right of that at (4, 1).
fn with_air_and_pi_in_a_row() -> State {
    let mut state = started();
    for (n, name, host, at) in [(8, "air", 40, cell(3, 1)), (9, "pi", 41, cell(4, 1))] {
        let _ = apply(&mut state, heard(n, name, host));
        let _ = apply(&mut state, place(n, name, at));
    }
    state
}

/// What each join shows, in the desk's order: from, to and the round trip to tell.
fn join_round_trips(state: &State) -> Vec<(Cell, Cell, Option<Duration>)> {
    state
        .snapshot()
        .joins
        .iter()
        .map(|desk_join| {
            (
                desk_join.join.from(),
                desk_join.join.to(),
                desk_join.round_trip,
            )
        })
        .collect()
}

#[test]
fn a_live_join_shows_the_round_trip_to_the_end_that_is_not_this_computer() {
    let mut state = with_air_and_pi_in_a_row();
    for (connection, other, host) in [(0, 8, 40), (1, 9, 41)] {
        let _ = apply(&mut state, stood(connection, other, host));
        let _ = apply(&mut state, code_typed_there(ConnectionId::new(connection)));
        let _ = apply(&mut state, accepted(connection));
        let _ = apply(&mut state, ready(connection));
    }
    let _ = apply(&mut state, measured(0, 3));
    let _ = apply(&mut state, measured(1, 7));

    assert_eq!(
        join_round_trips(&state),
        [
            (Cell::MIDDLE, cell(3, 1), Some(Duration::from_millis(3))),
            // Neither end is this computer, so the join takes the one it runs from.
            (cell(3, 1), cell(4, 1), Some(Duration::from_millis(3))),
        ]
    );
}

#[test]
fn a_join_that_is_down_has_no_round_trip() {
    let mut state = with_air_and_pi_in_a_row();
    let _ = apply(&mut state, stood(0, 8, 40));
    let _ = apply(&mut state, code_typed_there(ConnectionId::new(0)));
    let _ = apply(&mut state, accepted(0));
    let _ = apply(&mut state, ready(0));
    let _ = apply(&mut state, measured(0, 3));

    // Air is measured, but pi is out of reach, so the join between them is down.
    assert_eq!(
        join_round_trips(&state),
        [
            (Cell::MIDDLE, cell(3, 1), Some(Duration::from_millis(3))),
            (cell(3, 1), cell(4, 1), None),
        ]
    );

    let _ = apply(&mut state, closed(0));
    assert_eq!(
        join_round_trips(&state),
        [
            (Cell::MIDDLE, cell(3, 1), None),
            (cell(3, 1), cell(4, 1), None)
        ]
    );
}

#[test]
fn a_live_join_with_nothing_measured_yet_has_no_round_trip() {
    let mut state = with_air_and_pi_in_a_row();
    let _ = apply(&mut state, stood(0, 8, 40));

    assert_eq!(
        join_round_trips(&state)[0],
        (Cell::MIDDLE, cell(3, 1), None)
    );
}

fn ready(connection: u64) -> Msg {
    Msg::Received {
        connection: ConnectionId::new(connection),
        message: Message::Access(burrow_app::InputStatus::Allowed),
    }
}

/// A window whose core went shows the desk as it was arranged, and nothing the core alone could still know.
#[test]
fn without_its_core_a_snapshot_keeps_the_desk_and_connects_nobody() {
    let mut state = with_air_connected();
    let _ = apply(&mut state, code_typed_there(ConnectionId::new(0)));
    let _ = apply(&mut state, accepted(0));
    let _ = apply(&mut state, measured(0, 3));
    let before = state.snapshot();
    assert_eq!(before.desk[1].status, ComputerStatus::Connected);

    let left = before.clone().without_core();

    assert_eq!(left.this_computer, before.this_computer);
    assert_eq!(left.desk.len(), 2);
    assert_eq!(left.desk[0].status, ComputerStatus::ThisComputer);
    assert_eq!(left.desk[1].cell, before.desk[1].cell);
    assert_eq!(left.desk[1].status, ComputerStatus::Offline);
    assert_eq!(left.desk[1].round_trips, []);
    assert!(left.joins.iter().all(|joined| !joined.live));
    assert_eq!(left.connections, []);
    assert_eq!(left.sharing, Sharing::Stopped);
    assert_eq!(left.listening, ListeningStatus::Off);
}
