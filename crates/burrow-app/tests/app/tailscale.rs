//! Connections over Tailscale (#185): who is dialed there and when, what goes over them, and that nothing of the desk
//! does. `update` only. This computer is studio, fingerprint 5. The office is on network 1, with pc (6) and air (8) on
//! its desk; home is on network 2, with mini (3). Network 3 is no place's.

use std::net::SocketAddr;

use burrow_app::port::transport::{
    Callers, ConnectionId, Direction, KeyExchange, Message, Pairing, Peer, Trust,
};
use burrow_app::{
    CertificateThere, ComputerStatus, DiscoveryStatus, Effect, Far, InputStatus, ListeningStatus,
    Msg, Reach, RemoteDesktopThere, State, Toast, update,
};
use burrow_domain::{
    Arranger, Cell, CertificateDigest, Computer, Copied, Input, KeptPlace, KeptPlaces, KeptWay,
    Mark, Nearby, NoticeKind, Placed, PortRange, RemoteDesktopStatus, Tailscale, TailscaleWay,
    WindowFocus,
};
use burrow_testkit::build::{
    at, computer_with_fingerprint, fingerprint, kept_place, listens, network, pairing_code, port,
    tailscale_on, tailscale_way,
};

const STUDIO: u8 = 5;
const PC: u8 = 6;
const MINI: u8 = 3;
const AIR: u8 = 8;
/// A computer this one has never met.
const STRANGER: u8 = 9;

const OFFICE: u8 = 1;
const HOME: u8 = 2;
const GUEST: u8 = 3;

/// When studio came to where it is, in seconds.
const CAME: u64 = 100;

fn computer(number: u8) -> Computer {
    let name = match number {
        STUDIO => "studio",
        PC => "pc",
        MINI => "mini",
        AIR => "air",
        _ => "stranger",
    };
    computer_with_fingerprint(number, name)
}

fn on_desk(number: u8, column: u8) -> Placed {
    Placed {
        computer: computer(number),
        cell: Cell::new(column, 1).expect("on the board"),
        arranger: Arranger::ThisComputer,
    }
}

/// The way each computer told: its own number on port 24800.
fn way(number: u8) -> TailscaleWay {
    tailscale_way(number, port(24800))
}

fn kept_way(number: u8) -> KeptWay {
    KeptWay {
        computer: computer(number).id,
        way: way(number),
    }
}

/// What earlier starts kept, with the ways of these computers.
fn places(ways: &[u8]) -> KeptPlaces {
    let place =
        |name: &str, mark, on, computers| -> KeptPlace { kept_place(name, mark, &[on], computers) };
    KeptPlaces {
        places: vec![
            place(
                "Office",
                Mark::Steps,
                OFFICE,
                vec![on_desk(PC, 3), on_desk(AIR, 1)],
            ),
            place("Home", Mark::Ears, HOME, vec![on_desk(MINI, 3)]),
        ],
        ways: ways.iter().map(|&number| kept_way(number)).collect(),
        ..KeptPlaces::default()
    }
}

/// Leave out the checks for screen edges, local input and Remote Desktop.
fn step(state: &mut State, secs: u64, msg: Msg) -> Vec<Effect> {
    let mut effects = Vec::new();
    let _ = update(state, at(secs), msg, &mut effects);
    effects.retain(|effect| {
        !matches!(
            effect,
            Effect::WatchEdges(_) | Effect::WatchOwnInput(_) | Effect::CheckRemoteDesktop
        )
    });
    effects
}

/// Studio, which came to network `on` at `CAME` with Tailscale as it is `here`, and listens where it may.
fn studio(on: u8, here: Tailscale, kept: KeptPlaces) -> State {
    let mut state = State::new(computer(STUDIO), fingerprint(STUDIO));
    state.watch_remote_desktop();
    step(&mut state, 0, Msg::Started);
    step(&mut state, 0, Msg::PlacesRecalled(Ok(kept)));
    step(&mut state, 0, Msg::InputChecked(InputStatus::Allowed));
    step(&mut state, CAME, Msg::TailscaleTold(here));
    step(&mut state, CAME, Msg::NetworkSettled(Some(network(on))));
    step(&mut state, CAME, Msg::Listening(port(24801)));
    state
}

/// The address computer `number` told, over Tailscale.
fn far(number: u8) -> SocketAddr {
    way(number).addresses_to_dial()[0]
}

fn near(number: u8) -> SocketAddr {
    SocketAddr::from(([192, 168, 0, number], 24800))
}

fn connected(connection: u64, number: u8, direction: Direction, address: SocketAddr) -> Msg {
    Msg::Connected {
        connection: ConnectionId::new(connection),
        peer: Peer {
            fingerprint: fingerprint(number),
            key_exchange: KeyExchange::PostQuantum,
            code: pairing_code(123_456),
        },
        direction,
        address,
    }
}

fn says(connection: u64, message: Message) -> Msg {
    Msg::Received {
        connection: ConnectionId::new(connection),
        message,
    }
}

fn send(connection: u64, message: Message) -> Effect {
    Effect::Send {
        connection: ConnectionId::new(connection),
        message,
    }
}

fn close(connection: u64) -> Effect {
    Effect::CloseConnection(ConnectionId::new(connection))
}

fn heard(number: u8, addresses: Vec<SocketAddr>) -> Msg {
    Msg::NearbyHeard(Nearby {
        computer: computer(number),
        addresses,
    })
}

/// Where studio answers.
fn own_way() -> Message {
    Message::AnswersAt(tailscale_way(STUDIO, port(24801)))
}

/// Computer `number` is linked to studio over Tailscale on connection `number`, dialed by it.
fn link(state: &mut State, secs: u64, number: u8) {
    let id = u64::from(number);
    step(
        state,
        secs,
        connected(id, number, Direction::Accepted, far(number)),
    );
    step(state, secs, says(id, Message::Trusts));
}

/// Computer `number` of this desk is connected nearby and paired, on connection `10 + number`.
fn pair_nearby(state: &mut State, secs: u64, number: u8) {
    let id = 10 + u64::from(number);
    step(
        state,
        secs,
        connected(id, number, Direction::Accepted, near(number)),
    );
    step(state, secs, says(id, Message::Accepted));
}

/// How each computer of the list is reached, by its number.
fn reaches(state: &State) -> Vec<(u8, Reach)> {
    let elsewhere = state.snapshot().elsewhere.into_iter();
    elsewhere
        .map(|far| {
            let known = [PC, MINI, AIR].into_iter();
            let mut known = known.filter(|&number| computer(number).id == far.computer.id);
            (known.next().expect("a known one"), far.reach)
        })
        .collect()
}

fn status(state: &State, number: u8) -> Option<ComputerStatus> {
    let desk = state.snapshot().desk.into_iter();
    let mut desk = desk.filter(|card| card.computer.id == computer(number).id);
    desk.next().map(|card| card.status)
}

#[test]
fn a_computer_of_another_place_is_dialed_once_those_nearby_had_time_to_be_heard() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[MINI]));

    assert_eq!(state.wake_at(), Some(at(CAME + 3)));
    assert_eq!(step(&mut state, CAME + 2, Msg::Woke), []);
    assert_eq!(
        step(&mut state, CAME + 3, Msg::Woke),
        [Effect::Connect(far(MINI))]
    );
    assert_eq!(step(&mut state, CAME + 4, Msg::Woke), [], "and only once");
}

#[test]
fn outside_it_takes_who_comes_over_tailscale_and_shares_nothing() {
    let mut state = State::new(computer(STUDIO), fingerprint(STUDIO));
    step(&mut state, 0, Msg::Started);
    step(&mut state, 0, Msg::PlacesRecalled(Ok(places(&[MINI]))));
    step(&mut state, 0, Msg::InputChecked(InputStatus::Allowed));
    step(&mut state, CAME, Msg::TailscaleTold(tailscale_on(STUDIO)));

    assert_eq!(
        step(&mut state, CAME, Msg::NetworkSettled(Some(network(GUEST)))),
        [Effect::Listen {
            ports: PortRange::AUTO,
            callers: Callers::OverTailscale,
        }],
        "it is not told to the network there, and the clipboard is not watched"
    );
    assert_eq!(
        step(&mut state, CAME, Msg::Listening(port(24800))),
        [Effect::Connect(far(MINI))],
        "nobody nearby is waited for"
    );
    let snapshot = state.snapshot();
    assert_eq!(snapshot.listening, ListeningStatus::On(port(24800)));
    assert_eq!(snapshot.discovery, DiscoveryStatus::Off);
    // The transport refuses such a connection already.
    assert_eq!(
        step(
            &mut state,
            CAME + 1,
            connected(1, PC, Direction::Accepted, near(PC))
        ),
        [close(1)]
    );
    let copied = Msg::Copied(Copied::from_text("words".to_owned()));
    assert_eq!(step(&mut state, CAME + 1, copied), []);
}

#[test]
fn outside_it_goes_on_and_off_the_network_with_tailscale() {
    let mut state = studio(GUEST, Tailscale::Off, places(&[MINI]));

    let on = step(
        &mut state,
        CAME + 10,
        Msg::TailscaleTold(tailscale_on(STUDIO)),
    );
    assert!(
        matches!(
            on[..],
            [Effect::Listen {
                callers: Callers::OverTailscale,
                ..
            }]
        ),
        "{on:?}"
    );
    step(&mut state, CAME + 10, Msg::Listening(port(24801)));
    link(&mut state, CAME + 11, MINI);
    assert_eq!(
        step(&mut state, CAME + 20, Msg::TailscaleTold(Tailscale::Off)),
        [Effect::StopListening]
    );
    let snapshot = state.snapshot();
    assert_eq!(snapshot.connections, []);
    assert_eq!(snapshot.listening, ListeningStatus::Off);
    assert_eq!(snapshot.tailscale, Some(Tailscale::Off));
    assert_eq!(state.wake_at(), None, "nobody is dialed");
}

#[test]
fn a_network_that_is_no_longer_a_place_is_one_to_go_over_tailscale_from() {
    for left in [
        Msg::ForgetNetwork(network(OFFICE)),
        Msg::ForgetPlace(burrow_domain::PlaceId::new(1)),
    ] {
        let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[MINI]));

        let done = step(&mut state, CAME + 9, left);

        let over_tailscale = Effect::Listen {
            ports: PortRange::AUTO,
            callers: Callers::OverTailscale,
        };
        assert_eq!(done.last(), Some(&over_tailscale), "{done:?}");
        assert!(done.contains(&Effect::StopDiscovery), "{done:?}");
    }
}

#[test]
fn a_network_made_a_place_ends_what_stood_and_begins_anew() {
    let mut state = studio(GUEST, tailscale_on(STUDIO), places(&[MINI]));
    link(&mut state, CAME + 1, MINI);

    let made = step(
        &mut state,
        CAME + 9,
        Msg::MakePlace {
            network: network(GUEST),
            name: burrow_domain::PlaceName::from_typed("Cabin").expect("a name"),
            mark: Mark::Moon,
        },
    );

    assert!(made.contains(&listens()), "{made:?}");
    assert_eq!(
        state.snapshot().connections,
        [],
        "the transport starts again, and tells nothing of those before"
    );
    step(&mut state, CAME + 9, Msg::Listening(port(24801)));
    assert_eq!(
        step(&mut state, CAME + 12, Msg::Woke),
        [Effect::Connect(far(MINI))]
    );
}

#[test]
fn at_a_place_turning_tailscale_off_ends_what_went_over_it_and_nothing_else() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[MINI]));
    pair_nearby(&mut state, CAME + 1, PC);
    link(&mut state, CAME + 1, MINI);

    assert_eq!(
        step(&mut state, CAME + 9, Msg::TailscaleTold(Tailscale::Off)),
        [close(MINI.into())]
    );
    assert_eq!(status(&state, PC), Some(ComputerStatus::Connected));
    assert_eq!(
        reaches(&state),
        [(MINI, Reach::OutOfReach)],
        "there is no way to it now"
    );
    assert_eq!(
        step(
            &mut state,
            CAME + 20,
            Msg::TailscaleTold(tailscale_on(STUDIO))
        ),
        [send(16, own_way()), Effect::Connect(far(MINI)),],
        "whoever is connected hears where this computer answers, and the others are dialed again"
    );
}

#[test]
fn two_that_trust_each_other_are_linked_and_say_what_goes_over_it() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[MINI]));
    step(&mut state, CAME + 3, Msg::Woke);
    assert_eq!(reaches(&state), [(MINI, Reach::Silent)]);

    assert_eq!(
        step(
            &mut state,
            CAME + 3,
            connected(1, MINI, Direction::Dialed, far(MINI))
        ),
        [send(1, Message::Trusts)],
        "nothing of the desk"
    );
    assert_eq!(
        reaches(&state),
        [(MINI, Reach::Silent)],
        "it has not said that it trusts this one"
    );
    step(
        &mut state,
        CAME + 3,
        Msg::RemoteDesktopChecked(RemoteDesktopStatus::Off),
    );
    assert_eq!(
        step(&mut state, CAME + 3, says(1, Message::Trusts)),
        [
            send(1, own_way()),
            Effect::SetPairing {
                connection: ConnectionId::new(1),
                pairing: Pairing::Elsewhere,
            },
        ],
        "trust over Tailscale lifts message pacing without enabling clipboard sharing"
    );
    assert_eq!(
        reaches(&state),
        [(MINI, Reach::Tailscale { round_trip: None })]
    );
    let round_trip = std::time::Duration::from_millis(18);
    step(
        &mut state,
        CAME + 4,
        Msg::RoundTrip {
            connection: ConnectionId::new(1),
            round_trip,
        },
    );
    assert_eq!(
        reaches(&state),
        [(
            MINI,
            Reach::Tailscale {
                round_trip: Some(round_trip)
            }
        )]
    );
    assert_eq!(state.snapshot().notice, None, "it is no news of the desk");
}

#[test]
fn nothing_of_the_desk_goes_over_tailscale() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[MINI, PC]));
    // Pc stands on this desk, and somebody took it home.
    link(&mut state, CAME + 1, PC);

    assert_eq!(status(&state, PC), Some(ComputerStatus::Offline));
    let moved = Msg::Move {
        computer: computer(PC).id,
        cell: Cell::new(2, 0).expect("on the board"),
    };
    let done = step(&mut state, CAME + 2, moved);
    assert!(
        !done.iter().any(|done| matches!(done, Effect::Send { .. })),
        "where it stands here is nothing to the desk it is at: {done:?}"
    );
    let copied = Msg::Copied(Copied::from_text("words".to_owned()));
    assert_eq!(step(&mut state, CAME + 2, copied), []);
    let access = Msg::InputChecked(InputStatus::MissingAccessibility);
    let told = step(&mut state, CAME + 2, access);
    assert!(!told.iter().any(|done| matches!(done, Effect::Send { .. })));
}

#[test]
fn what_is_said_of_a_desk_over_tailscale_is_left_out() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[MINI, PC]));
    link(&mut state, CAME + 1, PC);
    link(&mut state, CAME + 1, MINI);
    let before = state.snapshot();
    let cell = Cell::new(1, 0).expect("on the board");
    let along = burrow_domain::Along::MIDDLE;
    let edge = burrow_domain::Edge::Left;

    for connection in [PC, MINI].map(u64::from) {
        for message in [
            Message::Pair {
                name: computer(PC).name,
                os: computer(PC).os,
                cell,
                trust: Trust::Given,
            },
            Message::Pair {
                name: computer(PC).name,
                os: computer(PC).os,
                cell,
                trust: Trust::WaitsForCode,
            },
            Message::Accepted,
            Message::Taken {
                cell,
                by: computer(AIR).name,
            },
            Message::Decline,
            Message::Access(InputStatus::Allowed),
            Message::Enter { edge, along },
            Message::Input(Input::Motion { dx: 1.0, dy: 1.0 }),
            Message::Leave,
            Message::Probe(1),
        ] {
            assert_eq!(
                step(&mut state, CAME + 2, says(connection, message.clone())),
                [],
                "{message:?}"
            );
        }
    }

    assert_eq!(state.snapshot(), before);
}

#[test]
fn a_computer_that_is_not_paired_is_told_so_and_let_go_of() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[]));

    assert_eq!(
        step(
            &mut state,
            CAME + 1,
            connected(1, STRANGER, Direction::Accepted, far(STRANGER))
        ),
        [],
        "nothing is said to it"
    );
    assert_eq!(
        step(&mut state, CAME + 1, says(1, Message::Trusts)),
        [send(1, Message::Unpair)],
        "it may still trust this one from before"
    );
    for asked in [
        Message::TurnOnRemoteDesktop,
        Message::OpenRemoteDesktop,
        Message::AnswersAt(way(STRANGER)),
    ] {
        assert_eq!(step(&mut state, CAME + 2, says(1, asked)), []);
    }
    assert_eq!(state.wake_at(), Some(at(CAME + 4)));
    assert_eq!(step(&mut state, CAME + 4, Msg::Woke), [close(1)]);
    assert_eq!(state.snapshot().connections, []);
}

/// Anybody on the same Tailscale network can connect, and what they say must not go on for as long as they like.
#[test]
fn a_stranger_that_goes_on_talking_is_let_go_of_at_once() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[]));
    let stranger = connected(1, STRANGER, Direction::Accepted, far(STRANGER));
    step(&mut state, CAME + 1, stranger);

    let said = (0..100).map(|_| step(&mut state, CAME + 1, says(1, Message::Leave)));
    let said: Vec<_> = said.take_while(Vec::is_empty).collect();

    assert_eq!(said.len(), 8, "as many words as there are over Tailscale");
    assert_eq!(state.snapshot().connections, []);
}

#[test]
fn strangers_cannot_pile_up() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[]));
    for number in 0..8u8 {
        let one = connected(
            number.into(),
            50 + number,
            Direction::Accepted,
            far(50 + number),
        );
        assert_eq!(step(&mut state, CAME + 1, one), []);
    }

    let one_more = connected(8, 58, Direction::Accepted, far(58));
    assert_eq!(step(&mut state, CAME + 1, one_more), [close(8)]);

    let paired = connected(9, MINI, Direction::Accepted, far(MINI));
    assert_eq!(
        step(&mut state, CAME + 1, paired),
        [send(9, Message::Trusts)]
    );
}

#[test]
fn ending_a_pairing_here_is_said_over_tailscale_and_then_the_connection_goes() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[MINI]));
    link(&mut state, CAME + 1, MINI);

    let ended = step(&mut state, CAME + 10, Msg::EndPairing(computer(MINI).id));

    assert_eq!(ended[0], send(MINI.into(), Message::Unpair));
    let [_, Effect::KeepPlaces(kept), last] = &ended[..] else {
        panic!("the word, what is kept and the end of trust: {ended:?}");
    };
    assert_eq!(
        *last,
        Effect::SetPairing {
            connection: ConnectionId::new(MINI.into()),
            pairing: Pairing::Unpaired,
        }
    );
    assert_eq!(kept.ways, []);
    assert_eq!(reaches(&state), []);
    assert_eq!(
        step(&mut state, CAME + 13, Msg::Woke),
        [close(MINI.into())],
        "once it had the time to hear it"
    );
    assert_eq!(
        step(&mut state, CAME + 99, Msg::Woke),
        [],
        "not dialed again"
    );
}

#[test]
fn a_pairing_ended_there_ends_here_too_and_the_user_hears_of_it() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[MINI]));
    step(&mut state, CAME, Msg::WindowFocus(WindowFocus::Active));
    link(&mut state, CAME + 1, MINI);

    step(&mut state, CAME + 10, says(MINI.into(), Message::Unpair));

    let snapshot = state.snapshot();
    assert_eq!(snapshot.elsewhere, []);
    let notice = snapshot.notice.expect("it is told").notice;
    assert_eq!(
        (notice.kind, notice.computer),
        (NoticeKind::PairingEnded, computer(MINI))
    );
}

/// Whoever comes back to the network hears at once what happened meanwhile. The computer would go from the list without a
/// word.
#[test]
fn a_pairing_that_ended_meanwhile_is_told_right_after_the_start_too() {
    let mut state = studio(GUEST, tailscale_on(STUDIO), places(&[MINI]));
    step(&mut state, CAME, Msg::WindowFocus(WindowFocus::Active));
    step(
        &mut state,
        CAME,
        connected(1, MINI, Direction::Dialed, far(MINI)),
    );

    step(&mut state, CAME, says(1, Message::Unpair));

    let notice = state.snapshot().notice.expect("it is told").notice;
    assert_eq!(notice.kind, NoticeKind::PairingEnded);
}

#[test]
fn an_address_that_does_not_answer_is_tried_again_after_a_minute() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[MINI]));
    step(&mut state, CAME + 3, Msg::Woke);

    let missed = Msg::Unreachable {
        address: far(MINI),
        reason: "nobody answers".to_owned(),
    };
    assert_eq!(step(&mut state, CAME + 5, missed), []);
    assert_eq!(reaches(&state), [(MINI, Reach::Silent)]);
    assert_eq!(state.wake_at(), Some(at(CAME + 65)));
    assert_eq!(
        step(&mut state, CAME + 65, Msg::Woke),
        [Effect::Connect(far(MINI))]
    );
}

/// Its address went to another computer, or another account on it has the port by now.
#[test]
fn one_at_whose_address_somebody_else_answers_is_tried_again_after_a_minute() {
    for (number, let_go_of) in [(STRANGER, vec![close(1)]), (AIR, vec![])] {
        let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[MINI]));
        step(&mut state, CAME + 3, Msg::Woke);

        let somebody_else = connected(1, number, Direction::Dialed, far(MINI));
        let stood = step(&mut state, CAME + 3, somebody_else);

        let dialed = |effects: &[Effect]| {
            let mut effects = effects.iter();
            effects.any(|effect| matches!(effect, Effect::Connect(_)))
        };
        assert!(!dialed(&stood), "{stood:?}");
        assert_eq!(reaches(&state), [(MINI, Reach::Silent)]);
        assert_eq!(step(&mut state, CAME + 6, Msg::Woke), let_go_of);
        assert_eq!(state.wake_at(), Some(at(CAME + 63)));
        assert_eq!(
            step(&mut state, CAME + 63, Msg::Woke),
            [Effect::Connect(far(MINI))]
        );
    }
}

#[test]
fn one_that_was_linked_for_a_while_is_dialed_at_once_when_its_connection_closes() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[MINI]));
    link(&mut state, CAME + 1, MINI);

    let closed = Msg::ConnectionClosed(ConnectionId::new(MINI.into()));
    assert_eq!(
        step(&mut state, CAME + 50, closed),
        [Effect::Connect(far(MINI))]
    );
    // This one closes right after it stood, so whoever closes it is not dialed in a loop.
    step(
        &mut state,
        CAME + 51,
        connected(1, MINI, Direction::Dialed, far(MINI)),
    );
    let closed = Msg::ConnectionClosed(ConnectionId::new(1));
    assert_eq!(step(&mut state, CAME + 52, closed), []);
    assert_eq!(state.wake_at(), Some(at(CAME + 112)));
}

#[test]
fn a_computer_that_is_nearby_again_is_not_linked_twice() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[PC, AIR]));
    // This computer dialed pc, and air dialed this one.
    let dialed = connected(1, PC, Direction::Dialed, far(PC));
    step(&mut state, CAME + 3, Msg::Woke);
    step(&mut state, CAME + 3, dialed);
    step(&mut state, CAME + 3, says(1, Message::Trusts));
    link(&mut state, CAME + 3, AIR);

    let pc_is_back = connected(16, PC, Direction::Accepted, near(PC));
    let done = step(&mut state, CAME + 20, pc_is_back);
    assert!(done.contains(&close(1)), "{done:?}");
    let air_is_back = connected(18, AIR, Direction::Accepted, near(AIR));
    let done = step(&mut state, CAME + 20, air_is_back);
    assert!(
        !done.contains(&close(AIR.into())),
        "air lets go of the one it dialed: {done:?}"
    );
    step(&mut state, CAME + 20, says(16, Message::Accepted));
    assert_eq!(status(&state, PC), Some(ComputerStatus::Connected));
    assert_eq!(reaches(&state), [(MINI, Reach::NoWay)]);
}

#[test]
fn a_laptop_of_this_desk_that_was_taken_along_is_listed_while_it_is_linked() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[AIR]));
    let mini = Far {
        computer: computer(MINI),
        place: Some(state.snapshot().places[1].id),
        reach: Reach::NoWay,
    };
    assert_eq!(state.snapshot().elsewhere, std::slice::from_ref(&mini));

    link(&mut state, CAME + 9, AIR);

    let snapshot = state.snapshot();
    assert_eq!(
        snapshot.elsewhere,
        [
            mini,
            Far {
                computer: computer(AIR),
                place: Some(snapshot.places[0].id),
                reach: Reach::Tailscale { round_trip: None },
            }
        ]
    );
    assert_eq!(status(&state, AIR), Some(ComputerStatus::Offline));
}

#[test]
fn a_computer_just_paired_nearby_says_where_it_answers_and_that_is_kept() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[]));
    let id = 10 + u64::from(PC);
    step(
        &mut state,
        CAME + 1,
        connected(id, PC, Direction::Accepted, near(PC)),
    );

    assert_eq!(
        step(&mut state, CAME + 1, says(id, Message::AnswersAt(way(PC)))),
        [],
        "it is not known yet whether it trusts this one"
    );
    let paired = step(&mut state, CAME + 1, says(id, Message::Accepted));
    assert!(paired.contains(&send(id, own_way())), "{paired:?}");

    let kept = step(&mut state, CAME + 1, says(id, Message::AnswersAt(way(PC))));
    let [Effect::KeepPlaces(kept)] = &kept[..] else {
        panic!("it is kept: {kept:?}");
    };
    assert_eq!(kept.ways, [kept_way(PC)]);
    let again = says(id, Message::AnswersAt(way(PC)));
    assert_eq!(step(&mut state, CAME + 2, again), []);
}

#[test]
fn remote_desktop_goes_over_tailscale() {
    let mut state = studio(GUEST, tailscale_on(STUDIO), places(&[PC]));
    link(&mut state, CAME + 1, PC);
    let on = u64::from(PC);
    let there = |state: &State| state.snapshot().connections[0].remote_desktop;

    step(
        &mut state,
        CAME + 2,
        says(on, Message::RemoteDesktop(RemoteDesktopStatus::Off)),
    );
    assert_eq!(
        there(&state),
        RemoteDesktopThere::Said(RemoteDesktopStatus::Off)
    );
    assert_eq!(
        step(
            &mut state,
            CAME + 3,
            Msg::TurnOnRemoteDesktop(computer(PC).id)
        ),
        [send(on, Message::TurnOnRemoteDesktop)]
    );
    step(
        &mut state,
        CAME + 4,
        says(on, Message::TriedRemoteDesktop(RemoteDesktopStatus::Off)),
    );
    let toast = state.snapshot().toast.expect("it did not turn on").toast;
    assert_eq!(toast, Toast::RemoteDesktopNotOn(computer(PC)));
    step(
        &mut state,
        CAME + 5,
        says(on, Message::RemoteDesktop(RemoteDesktopStatus::On)),
    );
    assert_eq!(
        step(
            &mut state,
            CAME + 6,
            Msg::OpenRemoteDesktop(computer(PC).id)
        ),
        [send(on, Message::OpenRemoteDesktop)]
    );
    let certificate = CertificateDigest::from_sha256([7; 32]);
    step(
        &mut state,
        CAME + 7,
        says(on, Message::RemoteDesktopShows(Some(certificate))),
    );
    let connection = &state.snapshot().connections[0];
    assert_eq!(connection.address, far(PC), "where the window connects");
    assert_eq!(
        connection.remote_desktop_certificate,
        CertificateThere::Said(Some(certificate))
    );
}

#[test]
fn a_linked_computer_may_turn_remote_desktop_on_here() {
    let mut state = studio(GUEST, tailscale_on(STUDIO), places(&[PC]));
    link(&mut state, CAME + 1, PC);

    assert_eq!(
        step(
            &mut state,
            CAME + 2,
            says(PC.into(), Message::TurnOnRemoteDesktop)
        ),
        [Effect::TurnOnRemoteDesktop]
    );
    let tried = step(
        &mut state,
        CAME + 3,
        Msg::RemoteDesktopTried(RemoteDesktopStatus::On),
    );
    assert!(
        tried.contains(&send(
            PC.into(),
            Message::TriedRemoteDesktop(RemoteDesktopStatus::On)
        )),
        "{tried:?}"
    );
}

#[test]
fn the_addresses_of_tailscale_that_are_heard_nearby_are_not_dialed_as_nearby() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[]));

    assert_eq!(
        step(&mut state, CAME + 1, heard(PC, vec![far(PC), near(PC)])),
        [Effect::Connect(near(PC))]
    );
    let missed = Msg::Unreachable {
        address: near(PC),
        reason: "nobody answers".to_owned(),
    };
    assert_eq!(step(&mut state, CAME + 2, missed), []);
}

#[test]
fn a_connection_told_of_after_tailscale_went_off_is_not_taken_for_one_nearby() {
    let mut state = studio(OFFICE, tailscale_on(STUDIO), places(&[PC]));
    step(&mut state, CAME + 1, Msg::TailscaleTold(Tailscale::Off));

    let stood = connected(1, PC, Direction::Accepted, far(PC));

    assert_eq!(
        step(&mut state, CAME + 1, stood),
        [close(1)],
        "nothing is said of the desk"
    );
}

/// The other computer can be faster than the word that Tailscale is on here. Nothing said on such a connection is meant
/// as it is taken, and as long as it stood neither would dial the other again.
#[test]
fn a_connection_told_of_before_tailscale_was_known_to_be_on_makes_room_for_one_over_it() {
    let mut state = studio(OFFICE, Tailscale::Off, places(&[PC]));
    let early = connected(1, PC, Direction::Accepted, far(PC));
    step(&mut state, CAME + 9, early);
    pair_nearby(&mut state, CAME + 9, AIR);

    let on = Msg::TailscaleTold(tailscale_on(STUDIO));

    assert_eq!(
        step(&mut state, CAME + 9, on),
        [close(1), send(18, own_way()), Effect::Connect(far(PC))]
    );
    let closed = Msg::ConnectionClosed(ConnectionId::new(1));
    assert_eq!(step(&mut state, CAME + 9, closed), []);
}

#[test]
fn two_that_share_on_a_network_of_that_range_go_on_when_tailscale_comes_on() {
    let mut state = studio(OFFICE, Tailscale::Off, places(&[]));
    let nearby = connected(1, PC, Direction::Accepted, far(PC));
    step(&mut state, CAME + 1, nearby);
    step(&mut state, CAME + 1, says(1, Message::Accepted));

    let on = Msg::TailscaleTold(tailscale_on(STUDIO));

    assert_eq!(step(&mut state, CAME + 9, on), [send(1, own_way())]);
    assert_eq!(status(&state, PC), Some(ComputerStatus::Connected));
}

/// A provider's NAT and some networks at home hand out addresses of the same range.
#[test]
fn without_tailscale_here_an_address_of_its_range_is_one_nearby() {
    let mut state = studio(OFFICE, Tailscale::NotInstalled, places(&[]));

    assert_eq!(
        step(&mut state, CAME + 1, heard(PC, vec![far(PC)])),
        [Effect::Connect(far(PC))]
    );
    let stood = connected(1, PC, Direction::Dialed, far(PC));
    let said = step(&mut state, CAME + 1, stood);
    let speaks_of_the_desk = |effect: &Effect| {
        matches!(
            effect,
            Effect::Send {
                message: Message::Pair { .. },
                ..
            }
        )
    };
    assert!(said.iter().any(speaks_of_the_desk), "{said:?}");
}

#[test]
fn a_system_that_does_not_say_how_its_tailscale_is_shares_nothing_over_it() {
    let mut state = State::new(computer(STUDIO), fingerprint(STUDIO));
    step(&mut state, 0, Msg::Started);
    step(&mut state, 0, Msg::PlacesRecalled(Ok(places(&[PC]))));
    assert_eq!(
        step(&mut state, CAME, Msg::NetworkSettled(Some(network(OFFICE)))),
        [listens(), Effect::StartClipboard]
    );
    step(&mut state, CAME, Msg::Listening(port(24801)));

    let stood = connected(1, PC, Direction::Accepted, far(PC));

    assert_eq!(
        step(&mut state, CAME + 1, stood),
        [close(1)],
        "it is not known to be on here"
    );
}

#[test]
fn nobody_is_dialed_while_sharing_is_stopped() {
    let mut state = studio(GUEST, tailscale_on(STUDIO), places(&[MINI]));
    link(&mut state, CAME + 1, MINI);

    let stopped = step(&mut state, CAME + 9, Msg::StopSharing);

    assert!(stopped.contains(&Effect::StopListening), "{stopped:?}");
    assert_eq!(
        reaches(&state),
        [
            (PC, Reach::NoWay),
            (AIR, Reach::NoWay),
            (MINI, Reach::OutOfReach)
        ],
        "where mini answers is known all the same"
    );
    assert_eq!(state.wake_at(), None);
    assert_eq!(
        step(
            &mut state,
            CAME + 10,
            Msg::TailscaleTold(tailscale_on(STUDIO + 1))
        ),
        []
    );
    let started = step(&mut state, CAME + 20, Msg::StartSharing);
    assert!(
        started.iter().any(|effect| matches!(
            effect,
            Effect::Listen {
                callers: Callers::OverTailscale,
                ..
            }
        )),
        "{started:?}"
    );
}
