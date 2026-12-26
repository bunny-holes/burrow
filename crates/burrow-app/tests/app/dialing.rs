//! Which computers the core dials, at which address, and when it does not. `update` only: no threads, no clock. This
//! computer is fingerprint 5; the one it dials is 8.

use std::net::SocketAddr;

use burrow_app::port::transport::{ConnectionId, Direction, KeyExchange, Peer};
use burrow_app::{Effect, Msg, State, update};
use burrow_domain::{Cell, Computer, Nearby};
use burrow_testkit::build::{
    at, come_home, computer, computer_with_fingerprint, fingerprint, id, pairing_code, port,
};

/// Started and listening at 1 s, so what is heard right after is in the quiet start and brings no notice.
fn started() -> State {
    let mut state = State::new(computer("studio", "studio-mac"), fingerprint(5));
    apply(&mut state, Msg::Started);
    for msg in come_home(Vec::new()) {
        apply(&mut state, msg);
    }
    apply(&mut state, Msg::Listening(port(24800)));
    state
}

fn apply(state: &mut State, msg: Msg) -> Vec<Effect> {
    apply_at(state, 1, msg)
}

fn apply_at(state: &mut State, secs: u64, msg: Msg) -> Vec<Effect> {
    let mut effects = Vec::new();
    let _ = update(state, at(secs), msg, &mut effects);
    effects
}

fn socket(text: &str) -> SocketAddr {
    text.parse().expect("a test address is an IP and a port")
}

/// A computer heard on `addresses`, each an IP and a port.
fn heard(key: &str, name: &str, addresses: &[&str]) -> Msg {
    heard_as(computer(key, name), addresses)
}

fn heard_as(computer: Computer, addresses: &[&str]) -> Msg {
    Msg::NearbyHeard(Nearby {
        computer,
        addresses: addresses.iter().map(|text| socket(text)).collect(),
    })
}

fn unreachable(address: SocketAddr) -> Msg {
    Msg::Unreachable {
        address,
        reason: "nobody listens there".to_owned(),
    }
}

fn dialed_and_stood(connection: u64, other: u8, address: SocketAddr) -> Msg {
    Msg::Connected {
        connection: ConnectionId::new(connection),
        peer: Peer {
            fingerprint: fingerprint(other),
            key_exchange: KeyExchange::PostQuantum,
            code: pairing_code(0),
        },
        direction: Direction::Dialed,
        address,
    }
}

fn closed(connection: u64) -> Msg {
    Msg::ConnectionClosed(ConnectionId::new(connection))
}

#[test]
fn a_computer_still_nearby_is_dialed_again_when_its_connection_closes() {
    let mut state = started();
    let a = socket("192.168.0.40:24801");
    let air = || heard_as(computer_with_fingerprint(8, "air"), &["192.168.0.40:24801"]);

    assert_eq!(apply(&mut state, air()), [Effect::Connect(a)]);
    let _ = apply(&mut state, dialed_and_stood(0, 8, a));

    assert_eq!(apply_at(&mut state, 10, closed(0)), [Effect::Connect(a)]);
}

#[test]
fn a_connection_that_closes_right_after_it_stood_is_not_dialed_again() {
    let mut state = started();
    let a = socket("192.168.0.40:24801");
    let _ = apply(
        &mut state,
        heard_as(computer_with_fingerprint(8, "air"), &["192.168.0.40:24801"]),
    );
    let _ = apply_at(&mut state, 1, dialed_and_stood(0, 8, a));
    assert_eq!(state.snapshot().connections.len(), 1);

    assert_eq!(apply_at(&mut state, 2, closed(0)), []);
    assert_eq!(state.snapshot().connections, []);
}

#[test]
fn a_computer_that_left_is_not_dialed_again_when_its_connection_closes() {
    let mut state = started();
    let a = socket("192.168.0.40:24801");
    let air = computer_with_fingerprint(8, "air");
    let _ = apply(&mut state, heard_as(air.clone(), &["192.168.0.40:24801"]));
    let _ = apply(&mut state, dialed_and_stood(0, 8, a));
    let _ = apply(&mut state, Msg::NearbyGone(air.id));

    assert_eq!(apply_at(&mut state, 10, closed(0)), []);
}

#[test]
fn a_computer_ignored_is_not_dialed_again_when_its_connection_closes() {
    let mut state = started();
    let a = socket("192.168.0.40:24801");
    let air = computer_with_fingerprint(8, "air");
    let _ = apply(&mut state, heard_as(air.clone(), &["192.168.0.40:24801"]));
    let _ = apply(&mut state, dialed_and_stood(0, 8, a));
    let _ = apply(&mut state, Msg::Ignore(air.id));

    assert_eq!(apply_at(&mut state, 10, closed(0)), []);
}

#[test]
fn a_connection_let_go_for_another_brings_no_dial() {
    let mut state = started();
    let a = socket("192.168.0.40:24801");
    let air = computer_with_fingerprint(8, "air");
    assert_eq!(
        apply(&mut state, heard_as(air, &["192.168.0.40:24801"])),
        [Effect::Connect(a)]
    );
    // 8 dialed first and stands first; the one this computer dialed (smaller fingerprint) replaces it.
    let _ = apply(
        &mut state,
        Msg::Connected {
            connection: ConnectionId::new(0),
            peer: Peer {
                fingerprint: fingerprint(8),
                key_exchange: KeyExchange::PostQuantum,
                code: pairing_code(0),
            },
            direction: Direction::Accepted,
            address: socket("192.168.0.40:50000"),
        },
    );
    assert_eq!(
        apply(&mut state, dialed_and_stood(1, 8, a)),
        [Effect::CloseConnection(ConnectionId::new(0))]
    );

    assert_eq!(apply_at(&mut state, 10, closed(0)), []);
}

#[test]
fn a_computer_found_nearby_is_dialed_at_its_first_address_and_port() {
    let mut state = started();

    let effects = apply(&mut state, heard("air", "air-13", &["192.168.0.40:24801"]));

    assert_eq!(effects, [Effect::Connect(socket("192.168.0.40:24801"))]);
}

#[test]
fn an_ipv6_link_local_address_is_dialed_last_and_only_with_its_interface() {
    let mut state = started();
    let (v4, link_local) = (socket("192.168.0.40:24801"), socket("[fe80::1%4]:24801"));
    let effects = apply(
        &mut state,
        heard(
            "air",
            "air-13",
            &["[fe80::1%4]:24801", "192.168.0.40:24801"],
        ),
    );
    assert_eq!(effects, [Effect::Connect(v4)]);
    assert_eq!(
        apply(&mut state, unreachable(v4)),
        [Effect::Connect(link_local)]
    );

    let effects = apply(&mut state, heard("pi", "pi-zero", &["[fe80::2]:24801"]));
    assert_eq!(effects, [], "without its interface it cannot be dialed");
}

#[test]
fn a_computer_that_does_not_answer_is_dialed_at_its_next_address() {
    let mut state = started();
    let (v4, v6) = (socket("192.168.0.40:24801"), socket("[2001:db8::40]:24801"));

    let effects = apply(
        &mut state,
        heard(
            "air",
            "air-13",
            &["[2001:db8::40]:24801", "192.168.0.40:24801"],
        ),
    );
    assert_eq!(effects, [Effect::Connect(v4)]);

    assert_eq!(apply(&mut state, unreachable(v4)), [Effect::Connect(v6)]);
    assert_eq!(apply(&mut state, unreachable(v6)), []);
}

#[test]
fn a_computer_being_dialed_is_not_dialed_again_when_heard_anew() {
    let mut state = started();
    let _ = apply(&mut state, heard("air", "air-13", &["192.168.0.40:24801"]));

    let effects = apply(&mut state, heard("air", "air-15", &["192.168.0.40:24801"]));

    assert_eq!(effects, []);
}

#[test]
fn a_computer_already_connected_is_not_dialed() {
    let mut state = started();
    let _ = apply(
        &mut state,
        Msg::Connected {
            connection: ConnectionId::new(0),
            peer: Peer {
                fingerprint: fingerprint(8),
                key_exchange: KeyExchange::PostQuantum,
                code: pairing_code(0),
            },
            direction: Direction::Accepted,
            address: socket("192.168.0.40:24801"),
        },
    );

    let air = computer_with_fingerprint(8, "air");
    let effects = apply(
        &mut state,
        Msg::NearbyHeard(Nearby {
            computer: air,
            addresses: vec![socket("192.168.0.40:24801")],
        }),
    );

    assert_eq!(effects, []);
}

#[test]
fn an_ignored_computer_is_not_dialed_until_it_is_restored() {
    let mut state = started();
    let air = || heard("air", "air-13", &["192.168.0.40:24801"]);
    let dial = Effect::Connect(socket("192.168.0.40:24801"));

    assert_eq!(apply(&mut state, air()), std::slice::from_ref(&dial));
    let _ = apply(&mut state, Msg::Ignore(id("air")));
    let _ = apply(&mut state, Msg::NearbyGone(id("air")));
    assert_eq!(apply(&mut state, air()), [], "ignored, so left alone");

    assert_eq!(apply(&mut state, Msg::Restore(id("air"))), [dial]);
}

#[test]
fn a_computer_whose_connection_ended_is_dialed_when_heard_anew() {
    let mut state = started();
    let first = socket("192.168.0.40:24801");
    let second = socket("192.168.0.41:24801");

    assert_eq!(
        apply(&mut state, heard("air", "air-13", &["192.168.0.40:24801"])),
        [Effect::Connect(first)]
    );
    let _ = apply(&mut state, dialed_and_stood(0, 8, first));
    let _ = apply(&mut state, Msg::ConnectionClosed(ConnectionId::new(0)));

    let effects = apply(&mut state, heard("air", "air-13", &["192.168.0.41:24801"]));

    assert_eq!(effects, [Effect::Connect(second)]);
}

#[test]
fn a_computer_that_left_is_not_dialed_at_its_next_address() {
    let mut state = started();
    let first = socket("192.168.0.40:24801");
    assert_eq!(
        apply(
            &mut state,
            heard(
                "air",
                "air-13",
                &["192.168.0.40:24801", "192.168.0.41:24801"]
            )
        ),
        [Effect::Connect(first)]
    );
    let _ = apply(&mut state, Msg::NearbyGone(id("air")));

    assert_eq!(apply(&mut state, unreachable(first)), []);
}

/// Places a computer heard nearby on the desk, beside this one.
fn place(state: &mut State, computer: &Computer) -> Vec<Effect> {
    apply(
        state,
        Msg::Place {
            computer: computer.id.clone(),
            cell: Cell::new(3, 1).expect("on the board"),
        },
    )
}

fn dials(effects: &[Effect]) -> Vec<SocketAddr> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Connect(address) => Some(*address),
            _ => None,
        })
        .collect()
}

#[test]
fn an_address_heard_while_a_computer_is_dialed_is_tried_in_its_turn() {
    let mut state = started();
    let (first, second) = (
        socket("[2001:db8::40]:24801"),
        socket("[2001:db8::41]:24801"),
    );
    let v4 = socket("192.168.0.40:24801");
    let v6 = ["[2001:db8::40]:24801", "[2001:db8::41]:24801"];
    assert_eq!(
        apply(&mut state, heard("air", "air-13", &v6)),
        [Effect::Connect(first)]
    );

    let effects = apply(
        &mut state,
        heard("air", "air-13", &[v6[0], v6[1], "192.168.0.40:24801"]),
    );

    assert_eq!(effects, [], "one address at a time");
    assert_eq!(apply(&mut state, unreachable(first)), [Effect::Connect(v4)]);
    assert_eq!(
        apply(&mut state, unreachable(v4)),
        [Effect::Connect(second)]
    );
    assert_eq!(apply(&mut state, unreachable(second)), []);
}

/// It dialed this one, which was faster. A second connection would take the place of the one that stands.
#[test]
fn a_computer_that_is_connected_by_then_is_not_dialed_at_its_next_address() {
    let mut state = started();
    let first = socket("192.168.0.40:24801");
    let both = ["192.168.0.40:24801", "[2001:db8::40]:24801"];
    let air = computer_with_fingerprint(8, "air");
    assert_eq!(
        apply(&mut state, heard_as(air, &both)),
        [Effect::Connect(first)]
    );
    let _ = apply(
        &mut state,
        Msg::Connected {
            connection: ConnectionId::new(0),
            peer: Peer {
                fingerprint: fingerprint(8),
                key_exchange: KeyExchange::PostQuantum,
                code: pairing_code(0),
            },
            direction: Direction::Accepted,
            address: socket("192.168.0.40:50000"),
        },
    );

    assert_eq!(apply(&mut state, unreachable(first)), []);
    assert_eq!(apply_at(&mut state, 60, Msg::Woke), []);
}

#[test]
fn an_address_that_did_not_answer_is_not_tried_twice_in_a_row() {
    let mut state = started();
    let (v4, v6) = (socket("192.168.0.40:24801"), socket("[2001:db8::40]:24801"));
    let both = ["192.168.0.40:24801", "[2001:db8::40]:24801"];
    let _ = apply(&mut state, heard("air", "air-13", &both));
    assert_eq!(apply(&mut state, unreachable(v4)), [Effect::Connect(v6)]);

    let _ = apply(&mut state, heard("air", "air-15", &both));

    assert_eq!(apply(&mut state, unreachable(v6)), []);
}

#[test]
fn a_computer_on_the_desk_that_answered_nowhere_is_dialed_again_after_a_pause() {
    let mut state = started();
    let a = socket("192.168.0.40:24801");
    let air = computer_with_fingerprint(8, "air");
    let _ = apply(&mut state, heard_as(air.clone(), &["192.168.0.40:24801"]));
    let _ = place(&mut state, &air);
    assert_eq!(dials(&apply_at(&mut state, 3, unreachable(a))), []);

    assert_eq!(state.wake_at(), Some(at(13)));
    assert_eq!(dials(&apply_at(&mut state, 12, Msg::Woke)), []);
    assert_eq!(dials(&apply_at(&mut state, 13, Msg::Woke)), [a]);
    assert_eq!(state.wake_at(), None, "it is being dialed");

    let _ = apply_at(&mut state, 15, unreachable(a));
    assert_eq!(dials(&apply_at(&mut state, 25, Msg::Woke)), [a]);
}

/// It may have closed for a reason that is over by then, and neither computer would hear of anything new.
#[test]
fn a_computer_on_the_desk_whose_connection_closed_at_once_is_dialed_again_after_a_pause() {
    let mut state = started();
    let a = socket("192.168.0.40:24801");
    let air = computer_with_fingerprint(8, "air");
    let _ = apply(&mut state, heard_as(air.clone(), &["192.168.0.40:24801"]));
    let _ = place(&mut state, &air);
    let _ = apply_at(&mut state, 3, dialed_and_stood(0, 8, a));

    assert_eq!(dials(&apply_at(&mut state, 4, closed(0))), []);
    assert_eq!(state.wake_at(), Some(at(14)));
    assert_eq!(dials(&apply_at(&mut state, 14, Msg::Woke)), [a]);
}

#[test]
fn a_computer_not_on_the_desk_is_dialed_again_only_once_it_is_placed() {
    let mut state = started();
    let a = socket("192.168.0.40:24801");
    let air = computer_with_fingerprint(8, "air");
    let _ = apply(&mut state, heard_as(air.clone(), &["192.168.0.40:24801"]));
    let _ = apply(&mut state, unreachable(a));

    assert_eq!(state.wake_at(), None);
    assert_eq!(dials(&apply_at(&mut state, 60, Msg::Woke)), []);

    let effects = apply_at(
        &mut state,
        61,
        Msg::Place {
            computer: air.id,
            cell: Cell::new(3, 1).expect("on the board"),
        },
    );
    assert_eq!(dials(&effects), [a]);
}

#[test]
fn a_computer_that_left_or_connected_meanwhile_is_not_dialed_again() {
    let a = socket("192.168.0.40:24801");
    let air = computer_with_fingerprint(8, "air");
    let connected = Msg::Connected {
        connection: ConnectionId::new(0),
        peer: Peer {
            fingerprint: fingerprint(8),
            key_exchange: KeyExchange::PostQuantum,
            code: pairing_code(0),
        },
        direction: Direction::Accepted,
        address: socket("192.168.0.40:50000"),
    };
    for meanwhile in [Msg::NearbyGone(air.id.clone()), connected] {
        let mut state = started();
        let _ = apply(&mut state, heard_as(air.clone(), &["192.168.0.40:24801"]));
        let _ = place(&mut state, &air);
        let _ = apply_at(&mut state, 3, unreachable(a));

        let _ = apply_at(&mut state, 4, meanwhile.clone());

        assert_eq!(
            dials(&apply_at(&mut state, 13, Msg::Woke)),
            [],
            "{meanwhile:?}"
        );
        assert_eq!(state.wake_at(), None, "{meanwhile:?}");
    }
}

#[test]
fn nothing_is_dialed_again_once_sharing_stopped() {
    let mut state = started();
    let a = socket("192.168.0.40:24801");
    let air = computer_with_fingerprint(8, "air");
    let _ = apply(&mut state, heard_as(air.clone(), &["192.168.0.40:24801"]));
    let _ = place(&mut state, &air);
    let _ = apply_at(&mut state, 3, unreachable(a));

    let _ = apply_at(&mut state, 4, Msg::StopSharing);

    assert_eq!(state.wake_at(), None);
    assert_eq!(dials(&apply_at(&mut state, 60, Msg::Woke)), []);
}
