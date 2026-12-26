//! The notice that `AirDrop` slows a connection over Wi-Fi (#100): when the core reads `AirDrop` and the connections'
//! way out, and when it shows the notice.

use std::net::{Ipv4Addr, SocketAddr};

use burrow_app::port::airdrop::Visibility;
use burrow_app::port::transport::{ConnectionId, Direction, KeyExchange, Peer, WifiCheck};
use burrow_app::{Changed, Effect, Msg, State, update};
use burrow_testkit::build::{at, come_home, computer, fingerprint, pairing_code};

/// The core of a Mac with `AirDrop`, sharing since second 0.
fn mac() -> State {
    let mut state = State::new(computer("local", "This computer"), fingerprint(1));
    state.watch_airdrop();
    start_at_home(&mut state);
    state
}

fn start_at_home(state: &mut State) {
    step(state, 0, Msg::Started);
    for msg in come_home(Vec::new()) {
        step(state, 0, msg);
    }
}

fn step(state: &mut State, secs: u64, msg: Msg) -> Vec<Effect> {
    let mut effects = Vec::new();
    let _ = update(state, at(secs), msg, &mut effects);
    effects
}

fn changed(state: &mut State, secs: u64, msg: Msg) -> Changed {
    update(state, at(secs), msg, &mut Vec::new())
}

/// Connection `number` stands, to the computer with fingerprint `number`.
fn connected(number: u8) -> Msg {
    Msg::Connected {
        connection: ConnectionId::new(number.into()),
        peer: Peer {
            fingerprint: fingerprint(number),
            key_exchange: KeyExchange::PostQuantum,
            code: pairing_code(123_456),
        },
        direction: Direction::Dialed,
        address: SocketAddr::from((Ipv4Addr::new(192, 0, 2, number), 24800)),
    }
}

fn connection(number: u8) -> ConnectionId {
    ConnectionId::new(number.into())
}

fn wifi_check(number: u64, connections: &[u8]) -> Effect {
    Effect::CheckWifi {
        check: WifiCheck::new(number),
        connections: connections.iter().copied().map(connection).collect(),
    }
}

fn wifi_checked(number: u64, over_wifi: &[u8]) -> Msg {
    Msg::WifiChecked {
        check: WifiCheck::new(number),
        over_wifi: over_wifi.iter().copied().map(connection).collect(),
    }
}

fn shown(state: &State) -> bool {
    state.snapshot().airdrop_notice
}

#[test]
fn a_computer_without_airdrop_never_checks_it() {
    let mut state = State::new(computer("local", "This computer"), fingerprint(1));
    start_at_home(&mut state);
    let mut effects = step(&mut state, 1, connected(2));
    effects.extend(step(&mut state, 5, Msg::Woke));
    effects.extend(step(
        &mut state,
        5,
        Msg::AirDropChecked(Visibility::Discoverable),
    ));
    effects.extend(step(&mut state, 5, wifi_checked(1, &[2])));

    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::CheckAirDrop | Effect::CheckWifi { .. }))
    );
    assert!(!shown(&state));
}

#[test]
fn airdrop_is_read_every_two_seconds_while_sharing_has_a_connection() {
    let mut state = mac();
    assert!(!step(&mut state, 0, Msg::Woke).contains(&Effect::CheckAirDrop));

    assert!(step(&mut state, 1, connected(2)).contains(&Effect::CheckAirDrop));
    step(&mut state, 1, Msg::AirDropChecked(Visibility::Hidden));
    assert_eq!(state.wake_at(), Some(at(3)));
    assert!(!step(&mut state, 2, Msg::Woke).contains(&Effect::CheckAirDrop));
    assert!(step(&mut state, 3, Msg::Woke).contains(&Effect::CheckAirDrop));
    step(&mut state, 3, Msg::AirDropChecked(Visibility::Hidden));

    step(&mut state, 4, Msg::ConnectionClosed(connection(2)));
    assert!(!step(&mut state, 9, Msg::Woke).contains(&Effect::CheckAirDrop));

    assert!(step(&mut state, 10, connected(3)).contains(&Effect::CheckAirDrop));
    step(&mut state, 11, Msg::StopSharing);
    assert!(!step(&mut state, 20, Msg::Woke).contains(&Effect::CheckAirDrop));
}

#[test]
fn airdrop_is_not_read_again_before_the_last_reading_is_there() {
    let mut state = mac();
    assert!(step(&mut state, 1, connected(2)).contains(&Effect::CheckAirDrop));

    // The system keeps the answer. Neither the time nor a new connection starts another reading.
    assert!(state.wake_at().is_none_or(|wake| wake > at(9)));
    assert!(!step(&mut state, 9, Msg::Woke).contains(&Effect::CheckAirDrop));
    step(&mut state, 10, Msg::ConnectionClosed(connection(2)));
    assert!(!step(&mut state, 11, connected(3)).contains(&Effect::CheckAirDrop));

    // It is taken when it comes, and the next one is due already.
    assert_eq!(
        step(
            &mut state,
            12,
            Msg::AirDropChecked(Visibility::Discoverable)
        ),
        [wifi_check(1, &[3]), Effect::CheckAirDrop]
    );
}

/// The answer that comes meanwhile is not taken, and yet that reading is over.
#[test]
fn airdrop_is_read_again_after_sharing_stopped_during_a_reading() {
    let mut state = mac();
    assert!(step(&mut state, 1, connected(2)).contains(&Effect::CheckAirDrop));
    step(&mut state, 2, Msg::StopSharing);
    let late = Msg::AirDropChecked(Visibility::Discoverable);
    assert_eq!(step(&mut state, 2, late), []);

    step(&mut state, 3, Msg::StartSharing);
    assert!(step(&mut state, 4, connected(3)).contains(&Effect::CheckAirDrop));
}

#[test]
fn the_way_out_is_looked_at_only_while_airdrop_is_discoverable() {
    let mut state = mac();
    step(&mut state, 1, connected(2));
    step(&mut state, 1, connected(3));

    assert_eq!(
        step(&mut state, 1, Msg::AirDropChecked(Visibility::Hidden)),
        []
    );
    assert_eq!(
        step(&mut state, 2, Msg::AirDropChecked(Visibility::Discoverable)),
        [wifi_check(1, &[2, 3])]
    );
    assert_eq!(
        step(&mut state, 2, Msg::AirDropChecked(Visibility::Discoverable)),
        [wifi_check(2, &[2, 3])]
    );
}

#[test]
fn the_notice_needs_airdrop_discoverable_and_a_connection_over_wifi() {
    let mut state = mac();
    step(&mut state, 1, connected(2));

    step(&mut state, 1, Msg::AirDropChecked(Visibility::Discoverable));
    assert_eq!(changed(&mut state, 1, wifi_checked(1, &[])), Changed::No);
    assert!(!shown(&state));

    step(&mut state, 3, Msg::AirDropChecked(Visibility::Discoverable));
    assert_eq!(changed(&mut state, 3, wifi_checked(2, &[2])), Changed::Yes);
    assert!(shown(&state));

    assert_eq!(
        changed(&mut state, 5, Msg::AirDropChecked(Visibility::Hidden)),
        Changed::Yes
    );
    assert!(!shown(&state));

    // Seen on Wi-Fi before AirDrop was hidden is not taken for now: the connection is looked at again first.
    assert_eq!(
        changed(&mut state, 7, Msg::AirDropChecked(Visibility::Discoverable)),
        Changed::No
    );
    assert!(!shown(&state));
    step(&mut state, 7, wifi_checked(3, &[2]));
    assert!(shown(&state));
}

/// The bug a review found: Wi-Fi connection A was checked, Ethernet connection B came, A dropped, and A's late answer
/// showed the notice with only Ethernet left.
#[test]
fn a_late_answer_about_the_last_wifi_connection_shows_nothing_once_only_ethernet_is_left() {
    let mut state = mac();
    step(&mut state, 1, connected(2));
    assert_eq!(
        step(&mut state, 1, Msg::AirDropChecked(Visibility::Discoverable)),
        [wifi_check(1, &[2])]
    );
    step(&mut state, 2, connected(3));
    step(&mut state, 2, Msg::ConnectionClosed(connection(2)));

    assert_eq!(changed(&mut state, 2, wifi_checked(1, &[2])), Changed::No);
    assert!(!shown(&state));

    step(&mut state, 3, Msg::Woke);
    assert_eq!(
        step(&mut state, 3, Msg::AirDropChecked(Visibility::Discoverable)),
        [wifi_check(2, &[3])]
    );
    step(&mut state, 3, wifi_checked(2, &[]));
    assert!(!shown(&state));
}

#[test]
fn the_notice_goes_as_soon_as_the_last_wifi_connection_drops_and_ethernet_remains() {
    let mut state = mac();
    step(&mut state, 1, connected(2));
    step(&mut state, 1, connected(3));
    step(&mut state, 1, Msg::AirDropChecked(Visibility::Discoverable));
    step(&mut state, 1, wifi_checked(1, &[2]));
    assert!(shown(&state));

    assert_eq!(
        changed(&mut state, 2, Msg::ConnectionClosed(connection(2))),
        Changed::Yes
    );
    assert!(!shown(&state));
}

#[test]
fn an_answer_no_newer_than_one_taken_is_dropped() {
    let mut state = mac();
    step(&mut state, 1, connected(2));
    step(&mut state, 1, Msg::AirDropChecked(Visibility::Discoverable));
    step(&mut state, 3, Msg::Woke);
    step(&mut state, 3, Msg::AirDropChecked(Visibility::Discoverable));

    // The second check found the connection moved to Ethernet; the first, slower, still says Wi-Fi.
    step(&mut state, 3, wifi_checked(2, &[]));
    assert_eq!(changed(&mut state, 3, wifi_checked(1, &[2])), Changed::No);
    assert!(!shown(&state));

    // A check asked before AirDrop was found hidden answers too late as well.
    step(&mut state, 5, Msg::AirDropChecked(Visibility::Discoverable));
    step(&mut state, 5, Msg::AirDropChecked(Visibility::Hidden));
    step(&mut state, 7, Msg::AirDropChecked(Visibility::Discoverable));
    step(&mut state, 7, wifi_checked(3, &[2]));
    assert!(!shown(&state));
    step(&mut state, 7, wifi_checked(4, &[2]));
    assert!(shown(&state));
}

#[test]
fn airdrop_settings_open_only_from_the_notice() {
    let mut state = mac();
    step(&mut state, 1, connected(2));
    assert_eq!(step(&mut state, 1, Msg::OpenAirDropSettings), []);

    step(&mut state, 1, Msg::AirDropChecked(Visibility::Discoverable));
    step(&mut state, 1, wifi_checked(1, &[2]));
    assert_eq!(
        step(&mut state, 1, Msg::OpenAirDropSettings),
        [Effect::OpenAirDropSettings]
    );
}

#[test]
fn what_airdrop_and_the_transport_say_after_sharing_stopped_is_not_taken() {
    let mut state = mac();
    step(&mut state, 1, connected(2));
    step(&mut state, 1, Msg::AirDropChecked(Visibility::Discoverable));
    step(&mut state, 2, Msg::StopSharing);

    assert_eq!(
        step(&mut state, 2, Msg::AirDropChecked(Visibility::Discoverable)),
        []
    );
    step(&mut state, 2, wifi_checked(1, &[2]));
    assert!(!shown(&state));
}
