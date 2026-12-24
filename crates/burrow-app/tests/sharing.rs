//! Stopping and starting sharing: what the core lets go of, what it asks the ports, and what it leaves alone while
//! stopped. `update` only.

use std::net::SocketAddr;
use std::time::Duration;

use burrow_app::port::discovery;
use burrow_app::port::transport::{self, ConnectionId, Direction, KeyExchange, Peer};
use burrow_app::{
    Changed, ComputerStatus, DiscoveryStatus, Effect, ListeningStatus, Msg, Sharing, State, update,
};
use burrow_domain::{
    Cell, Copied, Nearby, Notice, NoticeKind, PortRange, STARTUP_QUIET, WindowFocus,
};
use burrow_testkit::build::{
    accepted_on, at, code_typed_there, come_home, computer, computer_with_fingerprint, fingerprint,
    id, ignored, keeps, nearby, pairing_code, port,
};

fn new_state() -> State {
    State::new(computer("studio", "studio-mac"), fingerprint(5))
}

fn apply_at(state: &mut State, secs: u64, msg: Msg) -> (Changed, Vec<Effect>) {
    let mut effects = Vec::new();
    let changed = update(state, at(secs), msg, &mut effects);
    (changed, effects)
}

/// Started and listening at 0 s.
fn started() -> State {
    let mut state = new_state();
    let _ = apply_at(&mut state, 0, Msg::Started);
    for msg in come_home(Vec::new()) {
        let _ = apply_at(&mut state, 0, msg);
    }
    let _ = apply_at(&mut state, 0, Msg::Listening(port(24800)));
    state
}

/// Started, listening and stopped by the user at 1 s.
fn stopped() -> State {
    let mut state = started();
    let _ = apply_at(&mut state, 1, Msg::StopSharing);
    state
}

fn socket(text: &str) -> SocketAddr {
    text.parse().expect("a test address is an IP and a port")
}

fn air_address() -> SocketAddr {
    socket("192.168.0.40:24801")
}

/// A computer whose id is fingerprint 8, heard nearby at 192.168.0.40 on port 24801.
fn heard_air() -> Msg {
    Msg::NearbyHeard(Nearby {
        computer: computer_with_fingerprint(8, "air"),
        addresses: vec![socket("192.168.0.40:24801")],
    })
}

fn place_air() -> Msg {
    Msg::Place {
        computer: computer_with_fingerprint(8, "air").id,
        cell: Cell::new(3, 1).expect("a test cell is on the board"),
    }
}

fn connected_to_air(connection: u64) -> Msg {
    Msg::Connected {
        connection: ConnectionId::new(connection),
        peer: Peer {
            fingerprint: fingerprint(8),
            key_exchange: KeyExchange::PostQuantum,
            code: pairing_code(0),
        },
        direction: Direction::Dialed,
        address: air_address(),
    }
}

fn is_notify(effect: &Effect) -> bool {
    matches!(effect, Effect::Notify(_))
}

#[test]
fn sharing_is_on_once_started() {
    assert_eq!(new_state().snapshot().sharing, Sharing::Stopped);

    let state = started();

    assert_eq!(state.snapshot().sharing, Sharing::On);
}

#[test]
fn stopping_stops_listening_and_looking_nearby() {
    let mut state = started();

    let (changed, effects) = apply_at(&mut state, 1, Msg::StopSharing);

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            Effect::StopDiscovery,
            Effect::StopListening,
            Effect::StopClipboard,
            Effect::StopInput
        ]
    );
    let snapshot = state.snapshot();
    assert_eq!(snapshot.sharing, Sharing::Stopped);
    assert_eq!(snapshot.listening, ListeningStatus::Off);
    assert_eq!(snapshot.discovery, DiscoveryStatus::Off);
}

#[test]
fn stopping_lets_go_of_every_connection_without_a_notice() {
    let mut state = started();
    let _ = apply_at(&mut state, 1, Msg::WindowFocus(WindowFocus::Active));
    let _ = apply_at(&mut state, 10, heard_air());
    let _ = apply_at(&mut state, 10, place_air());
    let _ = apply_at(&mut state, 20, connected_to_air(0));
    let _ = apply_at(&mut state, 20, code_typed_there(ConnectionId::new(0)));
    let _ = apply_at(&mut state, 20, accepted_on(ConnectionId::new(0)));
    let ready = burrow_app::InputStatus::Allowed;
    let _ = apply_at(&mut state, 20, Msg::InputChecked(ready));
    let _ = apply_at(
        &mut state,
        20,
        Msg::Received {
            connection: ConnectionId::new(0),
            message: transport::Message::Access(ready),
        },
    );
    let _ = apply_at(
        &mut state,
        21,
        Msg::RoundTrip {
            connection: ConnectionId::new(0),
            round_trip: Duration::from_millis(12),
        },
    );
    let _ = apply_at(&mut state, 23, Msg::Woke);
    let before = state.snapshot();
    assert_eq!(before.desk[1].status, ComputerStatus::Connected);
    assert_eq!(before.desk[1].round_trips, [Duration::from_millis(12)]);
    assert_eq!(before.joins.len(), 1);
    assert!(before.joins.iter().all(|join| join.live));
    assert!(before.notice.is_some());

    let (changed, effects) = apply_at(&mut state, 60, Msg::StopSharing);

    assert_eq!(changed, Changed::Yes);
    assert!(!effects.iter().any(is_notify), "{effects:?}");
    let after = state.snapshot();
    assert_eq!(after.connections, []);
    assert_eq!(after.key_exchange, None);
    assert_eq!(after.desk[1].status, ComputerStatus::Offline);
    assert_eq!(after.desk[1].round_trips, []);
    assert_eq!(after.joins.len(), before.joins.len());
    assert!(after.joins.iter().all(|join| !join.live));
    assert_eq!(after.notice, before.notice);
}

#[test]
fn stopping_empties_the_shelf_but_not_the_desk() {
    let mut state = started();
    let _ = apply_at(&mut state, 1, Msg::NearbyHeard(nearby("air", "air-13")));
    let _ = apply_at(&mut state, 1, Msg::NearbyHeard(nearby("pi", "pi-zero")));
    let _ = apply_at(
        &mut state,
        1,
        Msg::Place {
            computer: id("air"),
            cell: Cell::new(3, 1).expect("a test cell is on the board"),
        },
    );
    let desk_before = state.snapshot().desk;

    let _ = apply_at(&mut state, 2, Msg::StopSharing);

    let snapshot = state.snapshot();
    assert_eq!(snapshot.shelf, []);
    assert_eq!(snapshot.desk, desk_before);
    assert_eq!(snapshot.desk.len(), 2, "this computer and the placed one");
}

#[test]
fn a_computer_ignored_before_stopping_is_still_ignored_when_heard_again() {
    let mut state = started();
    let _ = apply_at(&mut state, 1, Msg::NearbyHeard(nearby("pi", "pi-zero")));
    let _ = apply_at(&mut state, 1, Msg::Ignore(id("pi")));
    let _ = apply_at(&mut state, 2, Msg::StopSharing);
    let _ = apply_at(&mut state, 3, Msg::StartSharing);
    let _ = apply_at(&mut state, 3, Msg::Listening(port(24800)));

    let (changed, effects) = apply_at(&mut state, 4, Msg::NearbyHeard(nearby("pi", "pi-zero")));

    assert_eq!(changed, Changed::Yes);
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::Connect(_))),
        "{effects:?}"
    );
    assert_eq!(state.snapshot().shelf, [ignored("pi", "pi-zero")]);
}

#[test]
fn starting_again_listens_and_then_tells_nearby() {
    let mut state = stopped();

    let (changed, effects) = apply_at(&mut state, 2, Msg::StartSharing);

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            Effect::Listen(PortRange::AUTO),
            Effect::StartClipboard,
            Effect::StartInput
        ]
    );
    assert_eq!(state.snapshot().sharing, Sharing::On);

    let (_, effects) = apply_at(&mut state, 2, Msg::Listening(port(24803)));

    assert_eq!(
        effects,
        [Effect::StartDiscovery {
            this_computer: computer("studio", "studio-mac"),
            port: port(24803),
        }]
    );
}

#[test]
fn a_computer_dialed_before_stopping_is_dialed_again_after_starting() {
    let mut state = started();
    let (_, effects) = apply_at(&mut state, 1, Msg::NearbyHeard(nearby("air", "air-13")));
    let dialed = socket("192.168.0.40:24809");
    assert_eq!(effects, [Effect::Connect(dialed)], "nobody answers yet");
    let _ = apply_at(&mut state, 2, Msg::StopSharing);
    let _ = apply_at(&mut state, 3, Msg::StartSharing);
    let _ = apply_at(&mut state, 3, Msg::Listening(port(24800)));

    let (_, effects) = apply_at(&mut state, 4, Msg::NearbyHeard(nearby("air", "air-13")));

    assert_eq!(effects, [Effect::Connect(dialed)]);
}

#[test]
fn what_the_ports_told_before_stopping_is_left_alone() {
    let told = [
        Msg::NearbyHeard(nearby("air", "air-13")),
        Msg::NearbyGone(id("air")),
        Msg::DiscoveryFailed(discovery::Error::Failed("the socket closed".to_owned())),
        Msg::Listening(port(24802)),
        Msg::ListeningFailed(transport::Error::NoFreePort(PortRange::AUTO)),
        connected_to_air(0),
        Msg::Unreachable {
            address: air_address(),
            reason: "nobody listens there".to_owned(),
        },
        Msg::ConnectionClosed(ConnectionId::new(0)),
        Msg::RoundTrip {
            connection: ConnectionId::new(0),
            round_trip: Duration::from_millis(3),
        },
        Msg::Received {
            connection: ConnectionId::new(0),
            message: transport::Message::Leave,
        },
    ];
    for msg in told {
        let mut state = stopped();
        let before = state.snapshot();

        let (changed, effects) = apply_at(&mut state, 60, msg.clone());

        assert_eq!(changed, Changed::No, "{msg:?}");
        assert_eq!(effects, [], "{msg:?}");
        assert_eq!(state.snapshot(), before, "{msg:?}");
    }
}

#[test]
fn the_desk_can_still_be_changed_while_stopped() {
    let mut state = started();
    let _ = apply_at(&mut state, 1, Msg::NearbyHeard(nearby("air", "air-13")));
    let _ = apply_at(
        &mut state,
        1,
        Msg::Place {
            computer: id("air"),
            cell: Cell::new(3, 1).expect("a test cell is on the board"),
        },
    );
    let _ = apply_at(&mut state, 2, Msg::StopSharing);

    let (changed, effects) = apply_at(&mut state, 3, Msg::UndoPlace(id("air")));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(effects, [keeps(Vec::new())]);
    assert_eq!(state.snapshot().desk.len(), 1);
}

#[test]
fn computers_heard_right_after_starting_again_are_not_news() {
    let mut state = started();
    let _ = apply_at(&mut state, 50, Msg::StopSharing);
    let _ = apply_at(&mut state, 100, Msg::StartSharing);
    let _ = apply_at(&mut state, 100, Msg::Listening(port(24800)));

    let (_, quiet) = apply_at(&mut state, 101, Msg::NearbyHeard(nearby("air", "air-13")));
    assert!(!quiet.iter().any(is_notify), "{quiet:?}");

    let later = 100 + STARTUP_QUIET.as_secs() + 1;
    let _ = apply_at(&mut state, later, Msg::NearbyHeard(nearby("pi", "pi-zero")));
    let (_, news) = apply_at(&mut state, later + 3, Msg::Woke);
    assert!(
        news.contains(&Effect::Notify(Notice::of(
            NoticeKind::FoundNearby,
            computer("pi", "pi-zero")
        ))),
        "{news:?}"
    );
}

#[test]
fn starting_while_sharing_and_stopping_while_stopped_do_nothing() {
    let mut not_started = new_state();
    let mut sharing = started();
    let mut stopped = stopped();
    let checks = [
        (&mut not_started, Msg::StartSharing),
        (&mut sharing, Msg::StartSharing),
        (&mut stopped, Msg::StopSharing),
    ];
    for (state, msg) in checks {
        let before = state.snapshot();

        let (changed, effects) = apply_at(state, 5, msg.clone());

        assert_eq!(changed, Changed::No, "{msg:?}");
        assert_eq!(effects, [], "{msg:?}");
        assert_eq!(state.snapshot(), before, "{msg:?}");
    }

    let (changed, effects) = apply_at(&mut new_state(), 5, Msg::StopSharing);
    assert_eq!(changed, Changed::No);
    assert_eq!(effects, []);
}

#[test]
fn quitting_while_stopped_still_stops_the_ports() {
    let mut state = stopped();

    let (_, effects) = apply_at(&mut state, 5, Msg::Quit);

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

fn clipboard(value: Copied) -> Msg {
    transport::Event::ClipboardReceived {
        connection: ConnectionId::new(1),
        copied: value,
    }
    .into()
}

#[test]
fn a_clipboard_from_an_unplaced_computer_has_no_effect() {
    let mut state = started();
    let _ = apply_at(&mut state, 1, connected_to_air(1));
    assert_eq!(
        apply_at(&mut state, 2, clipboard(Copied::from_text("hello"))),
        (Changed::No, vec![])
    );
}

#[test]
fn a_clipboard_left_in_the_mailbox_after_stopping_is_dropped() {
    let mut state = stopped();
    assert_eq!(
        apply_at(&mut state, 2, clipboard(Copied::from_text("hello"))),
        (Changed::No, vec![])
    );
}
