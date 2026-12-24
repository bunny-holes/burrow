//! Remote Desktop to the computers on the desk (#133): what each says of itself, who may turn it on, and what the desk
//! shows meanwhile. `update` only.

use std::net::{Ipv4Addr, SocketAddr};

use burrow_app::port::transport::{ConnectionId, Direction, KeyExchange, Message, Peer};
use burrow_app::{
    CertificateThere, Changed, Effect, Msg, RemoteDesktopThere, State, Toast, update,
};
use burrow_domain::{Cell, CertificateDigest, ComputerId, Nearby, RemoteDesktopStatus};
use burrow_testkit::build::{
    accepted_on, at, code_typed_there, come_home, computer, computer_with_fingerprint, fingerprint,
    pairing_code,
};

/// The core of a system that can have Remote Desktop, sharing since second 0.
fn windows() -> State {
    let mut state = State::new(computer("local", "This computer"), fingerprint(1));
    state.watch_remote_desktop();
    start_at_home(&mut state);
    state
}

/// The core of one that cannot, as on a Mac.
fn mac() -> State {
    let mut state = State::new(computer("local", "This computer"), fingerprint(1));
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

fn connection(number: u8) -> ConnectionId {
    ConnectionId::new(number.into())
}

/// Computer `number`, on the desk at `column`, connected on connection `number` and not paired yet.
fn placed(state: &mut State, secs: u64, number: u8, column: u8) {
    let computer = computer_with_fingerprint(number, &format!("pc-{number}"));
    let address = SocketAddr::from((Ipv4Addr::new(192, 0, 2, number), 24800));
    step(
        state,
        secs,
        Msg::NearbyHeard(Nearby {
            computer: computer.clone(),
            addresses: vec![address],
        }),
    );
    step(
        state,
        secs,
        Msg::Place {
            computer: computer.id,
            cell: Cell::new(column, 1).expect("on the board"),
        },
    );
    step(
        state,
        secs,
        Msg::Connected {
            connection: connection(number),
            peer: Peer {
                fingerprint: fingerprint(number),
                key_exchange: KeyExchange::PostQuantum,
                code: pairing_code(123_456),
            },
            direction: Direction::Dialed,
            address,
        },
    );
}

/// The same computer, paired; what pairing it did.
fn paired(state: &mut State, secs: u64, number: u8, column: u8) -> Vec<Effect> {
    placed(state, secs, number, column);
    step(state, secs, code_typed_there(connection(number)));
    step(state, secs, accepted_on(connection(number)))
}

fn said(number: u8, message: Message) -> Msg {
    Msg::Received {
        connection: connection(number),
        message,
    }
}

fn send(number: u8, message: Message) -> Effect {
    Effect::Send {
        connection: connection(number),
        message,
    }
}

fn there(state: &State, number: u8) -> RemoteDesktopThere {
    state
        .snapshot()
        .connections
        .iter()
        .find(|standing| standing.peer.fingerprint == fingerprint(number))
        .expect("the connection stands")
        .remote_desktop
}

fn id(number: u8) -> ComputerId {
    ComputerId::from_fingerprint(fingerprint(number))
}

/// A Mac paired with computer 2, which said Remote Desktop to it is off.
fn mac_beside_one_that_is_off() -> State {
    let mut state = mac();
    paired(&mut state, 1, 2, 3);
    step(
        &mut state,
        1,
        said(2, Message::RemoteDesktop(RemoteDesktopStatus::Off)),
    );
    state
}

#[test]
fn a_system_without_it_never_reads_nor_turns_it_on() {
    let mut state = mac();
    let mut effects = paired(&mut state, 1, 2, 3);
    effects.extend(step(&mut state, 60, Msg::Woke));
    effects.extend(step(&mut state, 60, said(2, Message::TurnOnRemoteDesktop)));

    assert!(!effects.iter().any(|effect| matches!(
        effect,
        Effect::CheckRemoteDesktop | Effect::TurnOnRemoteDesktop
    )));
}

#[test]
fn it_is_read_every_ten_seconds_while_a_paired_computer_is_there() {
    let mut state = windows();
    placed(&mut state, 1, 2, 3);
    assert!(!step(&mut state, 2, Msg::Woke).contains(&Effect::CheckRemoteDesktop));

    step(&mut state, 3, code_typed_there(connection(2)));
    assert!(step(&mut state, 3, accepted_on(connection(2))).contains(&Effect::CheckRemoteDesktop));
    assert!(!step(&mut state, 12, Msg::Woke).contains(&Effect::CheckRemoteDesktop));
    assert!(step(&mut state, 13, Msg::Woke).contains(&Effect::CheckRemoteDesktop));

    step(&mut state, 14, Msg::ConnectionClosed(connection(2)));
    assert!(!step(&mut state, 30, Msg::Woke).contains(&Effect::CheckRemoteDesktop));
}

#[test]
fn a_change_is_said_to_every_paired_computer_and_nothing_else_is() {
    let mut state = windows();
    paired(&mut state, 1, 2, 3);
    paired(&mut state, 1, 3, 1);
    placed(&mut state, 1, 4, 0);

    let off = Msg::RemoteDesktopChecked(RemoteDesktopStatus::Off);
    assert_eq!(
        step(&mut state, 2, off.clone()),
        [2, 3].map(|number| send(number, Message::RemoteDesktop(RemoteDesktopStatus::Off)))
    );
    assert_eq!(step(&mut state, 3, off), []);
    assert_eq!(
        step(
            &mut state,
            4,
            Msg::RemoteDesktopChecked(RemoteDesktopStatus::On)
        ),
        [2, 3].map(|number| send(number, Message::RemoteDesktop(RemoteDesktopStatus::On)))
    );
}

#[test]
fn a_computer_paired_later_hears_what_is_known() {
    let mut state = windows();
    paired(&mut state, 1, 2, 3);
    step(
        &mut state,
        1,
        Msg::RemoteDesktopChecked(RemoteDesktopStatus::On),
    );

    assert!(
        paired(&mut state, 2, 3, 1)
            .contains(&send(3, Message::RemoteDesktop(RemoteDesktopStatus::On)))
    );
}

#[test]
fn only_a_paired_computer_can_have_it_turned_on() {
    let mut state = windows();
    paired(&mut state, 1, 2, 3);
    placed(&mut state, 1, 3, 1);
    // Saying that its user accepted pairs nothing before the code was typed there (#126).
    step(&mut state, 1, accepted_on(connection(3)));

    assert_eq!(
        step(&mut state, 2, said(3, Message::TurnOnRemoteDesktop)),
        []
    );
    assert_eq!(
        step(&mut state, 2, said(2, Message::TurnOnRemoteDesktop)),
        [Effect::TurnOnRemoteDesktop]
    );
}

#[test]
fn everyone_who_asked_is_answered_and_it_is_turned_on_once() {
    let mut state = windows();
    paired(&mut state, 1, 2, 3);
    paired(&mut state, 1, 3, 1);
    step(
        &mut state,
        1,
        Msg::RemoteDesktopChecked(RemoteDesktopStatus::Off),
    );

    assert_eq!(
        step(&mut state, 2, said(2, Message::TurnOnRemoteDesktop)),
        [Effect::TurnOnRemoteDesktop]
    );
    assert_eq!(
        step(&mut state, 2, said(3, Message::TurnOnRemoteDesktop)),
        []
    );

    let on = RemoteDesktopStatus::On;
    assert_eq!(
        step(&mut state, 3, Msg::RemoteDesktopTried(on)),
        [
            send(2, Message::RemoteDesktop(on)),
            send(3, Message::RemoteDesktop(on)),
            send(2, Message::TriedRemoteDesktop(on)),
            send(3, Message::TriedRemoteDesktop(on)),
        ]
    );
}

#[test]
fn a_failed_try_is_answered_though_nothing_changed() {
    let mut state = windows();
    paired(&mut state, 1, 2, 3);
    let off = RemoteDesktopStatus::Off;
    step(&mut state, 1, Msg::RemoteDesktopChecked(off));
    step(&mut state, 2, said(2, Message::TurnOnRemoteDesktop));

    assert_eq!(
        step(&mut state, 3, Msg::RemoteDesktopTried(off)),
        [send(2, Message::TriedRemoteDesktop(off))]
    );
}

#[test]
fn what_an_unpaired_computer_says_of_itself_is_not_taken() {
    let mut state = mac();
    placed(&mut state, 1, 2, 3);

    let on = said(2, Message::RemoteDesktop(RemoteDesktopStatus::On));
    assert_eq!(changed(&mut state, 1, on), Changed::No);

    assert_eq!(there(&state, 2), RemoteDesktopThere::NotSaid);
}

#[test]
fn it_is_asked_for_only_where_it_is_off() {
    for status in [
        RemoteDesktopStatus::On,
        RemoteDesktopStatus::HeldOff,
        RemoteDesktopStatus::NoHost,
        RemoteDesktopStatus::Unreadable,
    ] {
        let mut state = mac();
        paired(&mut state, 1, 2, 3);
        assert_eq!(step(&mut state, 1, Msg::TurnOnRemoteDesktop(id(2))), []);
        step(&mut state, 1, said(2, Message::RemoteDesktop(status)));

        assert_eq!(
            step(&mut state, 2, Msg::TurnOnRemoteDesktop(id(2))),
            [],
            "{status:?}"
        );
        assert_eq!(there(&state, 2), RemoteDesktopThere::Said(status));
    }
}

#[test]
fn asking_waits_for_the_answer_and_is_not_asked_twice() {
    let mut state = mac_beside_one_that_is_off();

    assert_eq!(
        step(&mut state, 2, Msg::TurnOnRemoteDesktop(id(2))),
        [send(2, Message::TurnOnRemoteDesktop)]
    );
    assert_eq!(there(&state, 2), RemoteDesktopThere::TurningOn);
    assert_eq!(step(&mut state, 2, Msg::TurnOnRemoteDesktop(id(2))), []);

    // What it said before it heard the asking does not end the wait.
    step(
        &mut state,
        3,
        said(2, Message::RemoteDesktop(RemoteDesktopStatus::Off)),
    );
    assert_eq!(there(&state, 2), RemoteDesktopThere::TurningOn);

    step(
        &mut state,
        4,
        said(2, Message::TriedRemoteDesktop(RemoteDesktopStatus::On)),
    );
    assert_eq!(
        there(&state, 2),
        RemoteDesktopThere::Said(RemoteDesktopStatus::On)
    );
    assert_eq!(
        state.snapshot().toast,
        None,
        "the desk shows that it is on, so nothing more is said"
    );
}

#[test]
fn the_user_is_told_when_it_did_not_turn_on() {
    let mut state = mac_beside_one_that_is_off();
    step(&mut state, 2, Msg::TurnOnRemoteDesktop(id(2)));

    step(
        &mut state,
        3,
        said(2, Message::TriedRemoteDesktop(RemoteDesktopStatus::Off)),
    );

    assert_eq!(
        there(&state, 2),
        RemoteDesktopThere::Said(RemoteDesktopStatus::Off)
    );
    assert_eq!(
        state.snapshot().toast.map(|shown| shown.toast),
        Some(Toast::RemoteDesktopNotOn(computer_with_fingerprint(
            2, "pc-2"
        )))
    );
}

#[test]
fn an_answer_nobody_waits_for_changes_nothing() {
    let mut state = mac_beside_one_that_is_off();

    let answer = said(2, Message::TriedRemoteDesktop(RemoteDesktopStatus::On));
    assert_eq!(changed(&mut state, 2, answer), Changed::No);

    assert_eq!(
        there(&state, 2),
        RemoteDesktopThere::Said(RemoteDesktopStatus::Off)
    );
}

#[test]
fn a_new_connection_says_it_again() {
    let mut state = mac_beside_one_that_is_off();
    step(&mut state, 2, Msg::TurnOnRemoteDesktop(id(2)));

    step(&mut state, 9, Msg::ConnectionClosed(connection(2)));
    step(
        &mut state,
        10,
        Msg::Connected {
            connection: connection(9),
            peer: Peer {
                fingerprint: fingerprint(2),
                key_exchange: KeyExchange::PostQuantum,
                code: pairing_code(123_456),
            },
            direction: Direction::Dialed,
            address: SocketAddr::from((Ipv4Addr::new(192, 0, 2, 2), 24800)),
        },
    );

    assert_eq!(there(&state, 2), RemoteDesktopThere::NotSaid);
}

#[test]
fn stopping_ends_the_reading_and_forgets_who_asked() {
    let mut state = windows();
    paired(&mut state, 1, 2, 3);
    step(&mut state, 2, said(2, Message::TurnOnRemoteDesktop));

    step(&mut state, 3, Msg::StopSharing);

    assert_eq!(
        step(
            &mut state,
            4,
            Msg::RemoteDesktopTried(RemoteDesktopStatus::On)
        ),
        []
    );
    assert_eq!(step(&mut state, 60, Msg::Woke), []);
}

const CERTIFICATE: CertificateDigest = CertificateDigest::from_sha256([0xc5; 32]);

fn certificate_there(state: &State, number: u8) -> CertificateThere {
    state
        .snapshot()
        .connections
        .iter()
        .find(|standing| standing.peer.fingerprint == fingerprint(number))
        .expect("the connection stands")
        .remote_desktop_certificate
}

#[test]
fn opening_asks_what_it_shows_each_time() {
    let mut state = mac();
    paired(&mut state, 1, 2, 3);
    let on = Message::RemoteDesktop(RemoteDesktopStatus::On);
    step(&mut state, 1, said(2, on));
    let open = Msg::OpenRemoteDesktop(id(2));

    assert_eq!(
        step(&mut state, 2, open.clone()),
        [send(2, Message::OpenRemoteDesktop)]
    );
    assert_eq!(certificate_there(&state, 2), CertificateThere::Asked);
    assert_eq!(
        step(&mut state, 2, open.clone()),
        [],
        "one answer is enough"
    );

    for shown in [Some(CERTIFICATE), None] {
        step(&mut state, 3, said(2, Message::RemoteDesktopShows(shown)));
        assert_eq!(certificate_there(&state, 2), CertificateThere::Said(shown));

        // Its system makes a new one now and then.
        assert_eq!(
            step(&mut state, 4, open.clone()),
            [send(2, Message::OpenRemoteDesktop)]
        );
        assert_eq!(certificate_there(&state, 2), CertificateThere::Asked);
    }
}

#[test]
fn opening_needs_it_to_be_on() {
    let mut state = mac();
    paired(&mut state, 1, 2, 3);
    let open = Msg::OpenRemoteDesktop(id(2));
    assert_eq!(step(&mut state, 1, open.clone()), [], "it said nothing yet");

    for status in [
        RemoteDesktopStatus::Off,
        RemoteDesktopStatus::HeldOff,
        RemoteDesktopStatus::NoHost,
        RemoteDesktopStatus::Unreadable,
    ] {
        step(&mut state, 2, said(2, Message::RemoteDesktop(status)));

        assert_eq!(step(&mut state, 2, open.clone()), [], "{status:?}");
        assert_eq!(certificate_there(&state, 2), CertificateThere::NotAsked);
    }
}

#[test]
fn a_certificate_nobody_asked_for_is_not_taken() {
    let mut state = mac();
    placed(&mut state, 1, 2, 3);
    let shown = said(2, Message::RemoteDesktopShows(Some(CERTIFICATE)));
    assert_eq!(changed(&mut state, 1, shown), Changed::No);

    paired(&mut state, 2, 3, 1);
    let shown_by_a_paired_one = said(3, Message::RemoteDesktopShows(Some(CERTIFICATE)));
    assert_eq!(changed(&mut state, 2, shown_by_a_paired_one), Changed::No);

    assert_eq!(certificate_there(&state, 2), CertificateThere::NotAsked);
    assert_eq!(certificate_there(&state, 3), CertificateThere::NotAsked);
}

#[test]
fn whoever_opens_it_is_told_what_it_shows_and_it_is_read_once() {
    let mut state = windows();
    paired(&mut state, 1, 2, 3);
    paired(&mut state, 1, 3, 1);
    placed(&mut state, 1, 4, 0);

    let opens = |number| said(number, Message::OpenRemoteDesktop);
    assert_eq!(step(&mut state, 2, opens(4)), [], "it is not paired");
    assert_eq!(
        step(&mut state, 2, opens(2)),
        [Effect::ReadRemoteDesktopCertificate]
    );
    assert_eq!(step(&mut state, 2, opens(3)), []);

    let shows = Message::RemoteDesktopShows(Some(CERTIFICATE));
    assert_eq!(
        step(&mut state, 3, Msg::RemoteDesktopShows(Some(CERTIFICATE))),
        [send(2, shows.clone()), send(3, shows)]
    );
    assert_eq!(
        step(&mut state, 4, Msg::RemoteDesktopShows(Some(CERTIFICATE))),
        [],
        "nobody waits any more"
    );
}

#[test]
fn a_system_without_it_reads_no_certificate() {
    let mut state = mac();
    paired(&mut state, 1, 2, 3);

    assert_eq!(step(&mut state, 2, said(2, Message::OpenRemoteDesktop)), []);
}
