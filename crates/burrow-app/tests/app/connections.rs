//! Which connections stand, which one of two to the same computer stays, and what the screen is told. `update` only: no
//! threads, no clock. This computer is fingerprint 5; the other is 3 (smaller) or 8 (larger).

use std::net::SocketAddr;

use burrow_app::port::transport::{
    ConnectionId, Direction, Error, KeyExchange, Message, Peer, Trust,
};
use burrow_app::{
    Changed, ComputerStatus, Connection, Effect, ListeningStatus, Msg, State, update,
};
use burrow_domain::{Along, Arranger, Cell, Edge, Input, Os, Placed, PortNumber, PortRange};
use burrow_testkit::build::{
    at, come_home, computer, computer_with_fingerprint, fingerprint, pairing_code,
};

fn new_state() -> State {
    State::new(computer("studio", "studio-mac"), fingerprint(5))
}

/// This computer, started at home: what starting asked for is in `effects`.
fn started() -> (State, Vec<Effect>) {
    started_with(Vec::new())
}

/// Like `started`, with `computers` on the desk at home.
fn started_with(computers: Vec<Placed>) -> (State, Vec<Effect>) {
    let mut state = new_state();
    let mut effects = Vec::new();
    let _ = update(&mut state, at(0), Msg::Started, &mut effects);
    for msg in come_home(computers) {
        let _ = update(&mut state, at(0), msg, &mut effects);
    }
    (state, effects)
}

/// Long past the quiet start; returns what `update` decided.
fn apply(state: &mut State, msg: Msg) -> (Changed, Vec<Effect>) {
    let mut effects = Vec::new();
    let changed = update(state, at(60), msg, &mut effects);
    (changed, effects)
}

fn peer(n: u8) -> Peer {
    Peer {
        fingerprint: fingerprint(n),
        key_exchange: KeyExchange::PostQuantum,
        code: pairing_code(0),
    }
}

fn address(host: u8) -> SocketAddr {
    format!("192.168.0.{host}:24800")
        .parse()
        .expect("a test address is an IP and a port")
}

fn id(number: u64) -> ConnectionId {
    ConnectionId::new(number)
}

fn stands(connection: u64, other: u8, direction: Direction, host: u8) -> Msg {
    Msg::Connected {
        connection: id(connection),
        peer: peer(other),
        direction,
        address: address(host),
    }
}

/// A connection whose keys fell back to the classic exchange.
fn stands_classic(connection: u64, other: u8, host: u8) -> Msg {
    Msg::Connected {
        connection: id(connection),
        peer: Peer {
            fingerprint: fingerprint(other),
            key_exchange: KeyExchange::Classic,
            code: pairing_code(0),
        },
        direction: Direction::Dialed,
        address: address(host),
    }
}

fn shown(other: u8, host: u8) -> Connection {
    Connection {
        remote_desktop: burrow_app::RemoteDesktopThere::NotSaid,
        remote_desktop_certificate: burrow_app::CertificateThere::NotAsked,
        input: burrow_app::InputStatus::Checking,
        peer: peer(other),
        address: address(host),
    }
}

fn port(number: u16) -> PortNumber {
    PortNumber::new(number).expect("a test port is not 0")
}

#[test]
fn starting_listens_on_the_automatic_range() {
    let (_state, effects) = started();

    assert_eq!(
        effects,
        [
            Effect::RecallPlaces,
            Effect::StartCommands,
            Effect::ReadSshHosts,
            Effect::StartInput,
            Effect::WatchNetwork,
            Effect::Listen(PortRange::AUTO),
            Effect::StartClipboard
        ]
    );
}

#[test]
fn the_port_this_computer_listens_on_is_in_the_snapshot() {
    let (mut state, _) = started();
    assert_eq!(state.snapshot().listening, ListeningStatus::Off);

    let (changed, effects) = apply(&mut state, Msg::Listening(port(24801)));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [Effect::StartDiscovery {
            this_computer: computer("studio", "studio-mac"),
            port: port(24801),
        }]
    );
    assert_eq!(state.snapshot().listening, ListeningStatus::On(port(24801)));
}

#[test]
fn a_range_with_no_free_port_is_in_the_snapshot_as_failed() {
    let (mut state, _) = started();
    let error = Error::NoFreePort(PortRange::AUTO);

    let (changed, effects) = apply(&mut state, Msg::ListeningFailed(error.clone()));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(effects, []);
    assert_eq!(state.snapshot().listening, ListeningStatus::Failed(error));
}

#[test]
fn a_connection_that_stands_is_in_the_snapshot() {
    let (mut state, _) = started();

    let (changed, effects) = apply(&mut state, stands(1, 8, Direction::Dialed, 40));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(effects, []);
    assert_eq!(state.snapshot().connections, [shown(8, 40)]);
}

#[test]
fn a_closed_connection_leaves_the_snapshot() {
    let (mut state, _) = started();
    let _ = apply(&mut state, stands(1, 8, Direction::Dialed, 40));

    let (changed, effects) = apply(&mut state, Msg::ConnectionClosed(id(1)));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(effects, []);
    assert_eq!(state.snapshot().connections, []);
}

#[test]
fn with_the_smaller_fingerprint_this_computer_keeps_the_connection_it_dialed() {
    // Dialed first: the one it accepted is surplus.
    let (mut state, _) = started();
    let _ = apply(&mut state, stands(1, 8, Direction::Dialed, 40));
    let (changed, effects) = apply(&mut state, stands(2, 8, Direction::Accepted, 41));
    assert_eq!(changed, Changed::No);
    assert_eq!(effects, [Effect::CloseConnection(id(2))]);
    assert_eq!(state.snapshot().connections, [shown(8, 40)]);

    // Accepted first: the one it dialed replaces it.
    let (mut state, _) = started();
    let _ = apply(&mut state, stands(1, 8, Direction::Accepted, 41));
    let (changed, effects) = apply(&mut state, stands(2, 8, Direction::Dialed, 40));
    assert_eq!(changed, Changed::Yes);
    assert_eq!(effects, [Effect::CloseConnection(id(1))]);
    assert_eq!(state.snapshot().connections, [shown(8, 40)]);
}

#[test]
fn with_the_larger_fingerprint_this_computer_keeps_the_connection_it_accepted() {
    // Accepted first: the one it dialed is surplus.
    let (mut state, _) = started();
    let _ = apply(&mut state, stands(1, 3, Direction::Accepted, 41));
    let (changed, effects) = apply(&mut state, stands(2, 3, Direction::Dialed, 40));
    assert_eq!(changed, Changed::No);
    assert_eq!(effects, [Effect::CloseConnection(id(2))]);
    assert_eq!(state.snapshot().connections, [shown(3, 41)]);

    // Dialed first: the one it accepted replaces it.
    let (mut state, _) = started();
    let _ = apply(&mut state, stands(1, 3, Direction::Dialed, 40));
    let (changed, effects) = apply(&mut state, stands(2, 3, Direction::Accepted, 41));
    assert_eq!(changed, Changed::Yes);
    assert_eq!(effects, [Effect::CloseConnection(id(1))]);
    assert_eq!(state.snapshot().connections, [shown(3, 41)]);
}

/// A computer dials only one it has no connection to. So it lost the one before: it was opened again, or its network was
/// away, and the close did not come through.
#[test]
fn of_two_connections_dialed_the_same_way_the_later_stays() {
    for (other, direction) in [
        (8, Direction::Dialed),
        (8, Direction::Accepted),
        (3, Direction::Dialed),
        (3, Direction::Accepted),
    ] {
        let (mut state, _) = started();
        let _ = apply(&mut state, stands(1, other, direction, 40));

        let (changed, effects) = apply(&mut state, stands(2, other, direction, 41));

        assert_eq!(changed, Changed::Yes, "{other} {direction:?}");
        assert_eq!(effects, [Effect::CloseConnection(id(1))]);
        assert_eq!(state.snapshot().connections, [shown(other, 41)]);
    }
}

/// It may have been opened again in between, and have taken this computer off its desk.
#[test]
fn a_connection_in_place_of_a_paired_one_is_paired_once_the_other_computer_says_so_again() {
    let (mut state, _) = started_with(vec![Placed {
        computer: computer_with_fingerprint(8, "air"),
        cell: Cell::new(3, 1).expect("on the board"),
        arranger: Arranger::ThisComputer,
    }]);
    let accepts = |connection| Msg::Received {
        connection: id(connection),
        message: Message::Accepted,
    };
    let is_paired = |state: &State| state.snapshot().desk[1].status == ComputerStatus::Connected;
    let _ = apply(&mut state, stands(1, 8, Direction::Accepted, 40));
    let _ = apply(&mut state, accepts(1));
    assert!(is_paired(&state));

    let _ = apply(&mut state, stands(2, 8, Direction::Dialed, 40));
    assert!(!is_paired(&state));
    let _ = apply(&mut state, accepts(2));
    assert!(is_paired(&state));
}

#[test]
fn a_connection_back_to_this_computer_is_closed() {
    let (mut state, _) = started();

    let (changed, effects) = apply(&mut state, stands(1, 5, Direction::Dialed, 40));

    assert_eq!(changed, Changed::No);
    assert_eq!(effects, [Effect::CloseConnection(id(1))]);
    assert_eq!(state.snapshot().connections, []);
}

#[test]
fn the_close_of_a_connection_let_go_changes_nothing() {
    let (mut state, _) = started();
    let _ = apply(&mut state, stands(1, 8, Direction::Dialed, 40));
    let _ = apply(&mut state, stands(2, 8, Direction::Accepted, 41));

    let (changed, effects) = apply(&mut state, Msg::ConnectionClosed(id(2)));

    assert_eq!(changed, Changed::No);
    assert_eq!(effects, []);
    assert_eq!(state.snapshot().connections, [shown(8, 40)]);
}

#[test]
fn a_dial_nobody_answers_changes_nothing() {
    let (mut state, _) = started();
    let before = state.snapshot();

    let (changed, effects) = apply(
        &mut state,
        Msg::Unreachable {
            address: address(40),
            reason: "nobody listens there".to_owned(),
        },
    );

    assert_eq!(changed, Changed::No);
    assert_eq!(effects, []);
    assert_eq!(state.snapshot(), before);
}

#[test]
fn quitting_stops_listening() {
    let (mut state, _) = started();

    let (_, effects) = apply(&mut state, Msg::Quit);

    assert_eq!(
        effects,
        [
            Effect::StopNetwork,
            Effect::StopDiscovery,
            Effect::StopListening,
            Effect::StopInput,
            Effect::StopClipboard,
            Effect::StopCommands
        ]
    );
}

#[test]
fn no_key_exchange_is_in_the_snapshot_while_no_connection_stands() {
    let (mut state, _) = started();
    assert_eq!(state.snapshot().key_exchange, None);

    let _ = apply(&mut state, stands(1, 8, Direction::Dialed, 40));
    let _ = apply(&mut state, Msg::ConnectionClosed(id(1)));

    assert_eq!(state.snapshot().key_exchange, None);
}

#[test]
fn connections_that_agreed_post_quantum_keys_are_post_quantum_in_the_snapshot() {
    let (mut state, _) = started();

    let _ = apply(&mut state, stands(1, 8, Direction::Dialed, 40));
    let _ = apply(&mut state, stands(2, 3, Direction::Accepted, 41));

    assert_eq!(
        state.snapshot().key_exchange,
        Some(KeyExchange::PostQuantum)
    );
}

#[test]
fn one_connection_that_fell_to_classic_makes_the_snapshot_classic() {
    let (mut state, _) = started();
    let _ = apply(&mut state, stands(1, 8, Direction::Dialed, 40));
    let _ = apply(&mut state, stands_classic(2, 3, 41));
    let _ = apply(&mut state, stands(3, 9, Direction::Dialed, 42));

    assert_eq!(state.snapshot().key_exchange, Some(KeyExchange::Classic));

    // The fall is seen while that connection stands and gone with it.
    let _ = apply(&mut state, Msg::ConnectionClosed(id(2)));
    assert_eq!(
        state.snapshot().key_exchange,
        Some(KeyExchange::PostQuantum)
    );
}

#[test]
fn a_message_from_another_computer_changes_nothing_yet() {
    let (mut state, _) = started();
    let _ = apply(&mut state, stands(1, 8, Direction::Dialed, 40));
    let before = state.snapshot();
    let told = [
        Message::Enter {
            edge: Edge::Left,
            along: Along::MIDDLE,
        },
        Message::Input(Input::Motion { dx: 1.0, dy: 2.0 }),
        Message::ReachedEdge {
            edge: Edge::Right,
            along: Along::MIDDLE,
        },
        Message::Leave,
    ];
    for message in told {
        let (changed, effects) = apply(
            &mut state,
            Msg::Received {
                connection: id(1),
                message: message.clone(),
            },
        );

        assert_eq!(changed, Changed::No, "{message:?}");
        assert_eq!(effects, [], "{message:?}");
        assert_eq!(state.snapshot(), before, "{message:?}");
    }
}

#[test]
fn the_snapshot_carries_this_computers_fingerprint() {
    let state = new_state();

    assert_eq!(state.snapshot().this_fingerprint, fingerprint(5));
}

/// Connections 0 to 63 stand from 60 s on, to computers 100 to 163, none of them known: as many as there may be. Only
/// `computers` are on the desk.
fn with_every_place_taken(computers: Vec<Placed>) -> State {
    let (mut state, _) = started_with(computers);
    for number in 0..64 {
        let (_, effects) = apply(
            &mut state,
            stands(number.into(), 100 + number, Direction::Accepted, 41),
        );
        assert_eq!(effects, [], "there is a place for computer {number}");
    }
    state
}

fn apply_at(state: &mut State, secs: u64, msg: Msg) -> (Changed, Vec<Effect>) {
    let mut effects = Vec::new();
    let changed = update(state, at(secs), msg, &mut effects);
    (changed, effects)
}

#[test]
fn one_computer_more_than_there_are_places_for_off_the_desk_is_closed() {
    let mut state = with_every_place_taken(Vec::new());

    let decided = apply(&mut state, stands(64, 200, Direction::Accepted, 42));

    assert_eq!(
        decided,
        (Changed::No, vec![Effect::CloseConnection(id(64))])
    );
    assert_eq!(state.snapshot().connections.len(), 64);
}

#[test]
fn the_one_that_stood_longest_makes_room_once_a_pairing_would_be_over_unless_it_asks_for_one() {
    let mut state = with_every_place_taken(Vec::new());
    let asks = Msg::Received {
        connection: id(0),
        message: Message::Pair {
            name: computer("air", "air-13").name,
            os: Os::Mac,
            cell: Cell::new(3, 1).expect("on the board"),
            trust: Trust::WaitsForCode,
        },
    };
    let _ = apply_at(&mut state, 100, asks);

    let (changed, effects) = apply_at(&mut state, 180, stands(64, 200, Direction::Accepted, 42));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(effects, [Effect::CloseConnection(id(1))]);
    let stand: Vec<_> = state
        .snapshot()
        .connections
        .iter()
        .map(|connection| connection.peer.fingerprint)
        .collect();
    assert!(stand.contains(&fingerprint(100)), "it asks to pair");
    assert!(!stand.contains(&fingerprint(101)));
    assert!(stand.contains(&fingerprint(200)));
}

#[test]
fn a_computer_on_the_desk_needs_no_place_among_the_others() {
    let air = computer_with_fingerprint(8, "air");
    let mut state = with_every_place_taken(vec![Placed {
        computer: air,
        cell: Cell::new(3, 1).expect("on the board"),
        arranger: Arranger::ThisComputer,
    }]);

    let (changed, effects) = apply(&mut state, stands(64, 8, Direction::Accepted, 42));

    assert_eq!(changed, Changed::Yes);
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::CloseConnection(_))),
        "{effects:?}"
    );
    assert_eq!(state.snapshot().connections.len(), 65);
}
