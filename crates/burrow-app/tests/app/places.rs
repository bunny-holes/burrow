//! Places (#135): which desk is open on which network, what that opens and closes, and that a pairing outlives them.
//! `update` only. This computer is studio, fingerprint 5. The office is on network 1 with pc (6) on its desk, home on
//! network 2 with mini (3). Air (8) is a laptop on both desks. Network 3 is no place's.

use std::net::SocketAddr;

use burrow_app::port::commands::{Answer, Command, CommandId, Refusal};
use burrow_app::port::transport::{
    ConnectionId, Direction, KeyExchange, Message, Peer, Trust, Typed, Verdict,
};
use burrow_app::port::{discovery, network as network_port, transport};
use burrow_app::{
    Changed, ComputerStatus, DiscoveryStatus, Effect, Far, InControl, InputStatus, ListeningStatus,
    Msg, Reach, State, Toast, update,
};
use burrow_domain::{
    Along, Arranger, Button, Cell, Computer, ComputerId, ComputerKey, Copied, Edge, Input,
    KeptPlace, KeptPlaces, Mark, Nearby, NetworkId, Notice, NoticeKind, PlaceId, PlaceName, Placed,
    PortRange, Press, Standing, Whereabouts, WindowFocus,
};
use burrow_testkit::build::{
    at, computer_with_fingerprint, fingerprint, kept_place, listens, network, pairing_code, port,
};

const STUDIO: u8 = 5;
const PC: u8 = 6;
const MINI: u8 = 3;
const AIR: u8 = 8;
/// Computers this one has never met.
const STRANGER: u8 = 9;
const VISITOR: u8 = 10;

const OFFICE: u8 = 1;
const HOME: u8 = 2;
const GUEST: u8 = 3;

fn computer(number: u8) -> Computer {
    let name = match number {
        STUDIO => "studio",
        PC => "pc",
        MINI => "mini",
        AIR => "air",
        VISITOR => "visitor",
        _ => "stranger",
    };
    computer_with_fingerprint(number, name)
}

fn cell(column: u8, row: u8) -> Cell {
    Cell::new(column, row).expect("a test cell is on the board")
}

fn on_desk(number: u8, cell: Cell, arranger: Arranger) -> Placed {
    Placed {
        computer: computer(number),
        cell,
        arranger,
    }
}

fn office(computers: Vec<Placed>) -> KeptPlace {
    kept_place("Office", Mark::Steps, &[OFFICE], computers)
}

fn home(computers: Vec<Placed>) -> KeptPlace {
    kept_place("Home", Mark::Ears, &[HOME], computers)
}

fn pc_at_the_office() -> Placed {
    on_desk(PC, cell(3, 1), Arranger::ThisComputer)
}

fn mini_at_home() -> Placed {
    on_desk(MINI, cell(1, 1), Arranger::ThisComputer)
}

fn both_places() -> KeptPlaces {
    KeptPlaces {
        places: vec![
            office(vec![
                pc_at_the_office(),
                on_desk(AIR, cell(1, 1), Arranger::ThisComputer),
            ]),
            home(vec![
                mini_at_home(),
                on_desk(AIR, cell(3, 1), Arranger::Other),
            ]),
        ],
        ..KeptPlaces::default()
    }
}

/// Without what other tests are about: which edges are watched, what this computer can do, and whose clipboards the
/// transport takes.
fn apply_at(state: &mut State, secs: u64, msg: Msg) -> (Changed, Vec<Effect>) {
    let mut effects = Vec::new();
    let changed = update(state, at(secs), msg, &mut effects);
    effects.retain(|effect| {
        !matches!(
            effect,
            Effect::WatchEdges(_)
                | Effect::WatchOwnInput(_)
                | Effect::TakeClipboards(_)
                | Effect::RefuseClipboards(_)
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
    apply_at(state, 60, msg)
}

fn effects(state: &mut State, msg: Msg) -> Vec<Effect> {
    apply(state, msg).1
}

/// Studio, started with `kept` and allowed to use the mouse and keyboard, before its network is told.
fn before_the_network(kept: KeptPlaces) -> State {
    let mut state = State::new(computer(STUDIO), fingerprint(STUDIO));
    for msg in [
        Msg::Started,
        Msg::PlacesRecalled(Ok(kept)),
        Msg::InputChecked(InputStatus::Allowed),
    ] {
        let _ = apply_at(&mut state, 0, msg);
    }
    state
}

fn settled(on: u8) -> Msg {
    Msg::NetworkSettled(Some(network(on)))
}

/// Studio on network `on`, listening when that is a place.
fn on(on: u8, kept: KeptPlaces) -> State {
    let mut state = before_the_network(kept);
    let _ = apply_at(&mut state, 0, settled(on));
    let _ = apply_at(&mut state, 0, Msg::Listening(port(24800)));
    state
}

fn at_the_office() -> State {
    on(OFFICE, both_places())
}

fn connection(number: u8) -> ConnectionId {
    ConnectionId::new(number.into())
}

fn address(number: u8) -> SocketAddr {
    SocketAddr::from(([192, 0, 2, number], 24801))
}

fn heard(number: u8) -> Msg {
    Msg::NearbyHeard(Nearby {
        computer: computer(number),
        addresses: vec![address(number)],
    })
}

/// The connection to computer `number`, which has its number.
fn stood(number: u8) -> Msg {
    Msg::Connected {
        connection: connection(number),
        peer: Peer {
            fingerprint: fingerprint(number),
            key_exchange: KeyExchange::PostQuantum,
            code: pairing_code(482_913),
        },
        direction: Direction::Dialed,
        address: address(number),
    }
}

fn received(number: u8, message: Message) -> Msg {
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

/// `number` has studio in `cell` of its desk and arranges the two.
fn pair(number: u8, cell: Cell, trust: Trust) -> Message {
    let Computer { name, os, .. } = computer(number);
    Message::Pair {
        name,
        os,
        cell,
        trust,
    }
}

fn checked(number: u8, typed: Typed, verdict: Verdict) -> Msg {
    Msg::CodeChecked {
        connection: connection(number),
        typed,
        verdict,
    }
}

/// Heard nearby and connected: what studio says to it, past the dial.
fn meet(state: &mut State, number: u8) -> Vec<Effect> {
    let _ = apply(state, heard(number));
    effects(state, stood(number))
}

/// Connected, paired and able to take the pointer.
fn connect(state: &mut State, number: u8) {
    let _ = meet(state, number);
    let _ = apply(state, received(number, Message::Accepted));
    let _ = apply(
        state,
        received(number, Message::Access(InputStatus::Allowed)),
    );
    assert_eq!(status_of(state, number), Some(ComputerStatus::Connected));
}

fn status_of(state: &State, number: u8) -> Option<ComputerStatus> {
    let id = computer(number).id;
    let desk = state.snapshot().desk;
    desk.into_iter()
        .find(|card| card.computer.id == id)
        .map(|card| card.status)
}

fn desk(state: &State) -> Vec<(u8, Cell)> {
    let number = |id: &ComputerId| {
        (0..=u8::MAX)
            .find(|&number| id.is_fingerprint(fingerprint(number)))
            .expect("a test computer has a number")
    };
    let desk = state.snapshot().desk;
    desk.iter()
        .map(|card| (number(&card.computer.id), card.cell))
        .collect()
}

fn place_id(state: &State, name: &str) -> PlaceId {
    let places = state.snapshot().places;
    places
        .iter()
        .find(|place| place.name.as_str() == name)
        .expect("the test names a place there is")
        .id
}

/// Who is listed elsewhere, and how each can be reached.
fn elsewhere(state: &State) -> Vec<(Computer, Reach)> {
    let elsewhere = state.snapshot().elsewhere;
    elsewhere
        .into_iter()
        .map(
            |Far {
                 computer, reach, ..
             }| (computer, reach),
        )
        .collect()
}

fn standing_of(state: &State, number: u8) -> Option<Standing> {
    let id = computer(number).id;
    let shelf = state.snapshot().shelf;
    shelf
        .iter()
        .find(|card| card.nearby.computer.id == id)
        .map(|card| card.standing)
}

fn crossed_right() -> Msg {
    Msg::Crossed {
        edge: Edge::Right,
        along: Along::MIDDLE,
    }
}

fn click() -> Input {
    Input::Button {
        button: Button::Left,
        press: Press::Down,
    }
}

fn name(typed: &str) -> PlaceName {
    PlaceName::from_typed(typed).expect("a test name has letters")
}

// --- The network opens and closes the desk ----------------------------------------------------------------------------

#[test]
fn nothing_opens_before_the_network_is_known() {
    let mut state = State::new(computer(STUDIO), fingerprint(STUDIO));

    let started = effects(&mut state, Msg::Started);
    let recalled = effects(&mut state, Msg::PlacesRecalled(Ok(both_places())));

    assert_eq!(
        started,
        [
            Effect::RecallPlaces,
            Effect::StartCommands,
            Effect::ReadSshHosts,
            Effect::StartInput,
            Effect::WatchNetwork,
        ]
    );
    assert_eq!(recalled, []);
    let snapshot = state.snapshot();
    assert_eq!(snapshot.whereabouts, Whereabouts::Between { last: None });
    assert_eq!(snapshot.desk.len(), 1);
    assert_eq!(snapshot.elsewhere.len(), 3);
}

#[test]
fn the_network_opens_the_desk_of_its_place_and_goes_on_the_network() {
    let mut state = before_the_network(both_places());

    let (changed, opened) = apply(&mut state, settled(OFFICE));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(opened, [listens(), Effect::StartClipboard]);
    assert_eq!(
        desk(&state),
        [(STUDIO, Cell::MIDDLE), (PC, cell(3, 1)), (AIR, cell(1, 1)),]
    );
    assert_eq!(
        elsewhere(&state),
        [(computer(MINI), Reach::OutOfReach)],
        "air stands here too, so it is not elsewhere"
    );
    let place = place_id(&state, "Office");
    assert_eq!(
        state.snapshot().whereabouts,
        Whereabouts::At {
            place,
            network: network(OFFICE)
        }
    );
}

#[test]
fn on_a_network_of_no_place_this_computer_keeps_to_itself() {
    for (msg, on) in [
        (settled(GUEST), Some(network(GUEST))),
        (Msg::NetworkSettled(None), None),
        (
            Msg::NetworkFailed(network_port::Error::Failed("no routes".to_owned())),
            None,
        ),
    ] {
        let mut state = before_the_network(both_places());

        let (changed, opened) = apply(&mut state, msg);

        assert_eq!((changed, opened), (Changed::Yes, vec![]));
        let snapshot = state.snapshot();
        assert_eq!(snapshot.whereabouts, Whereabouts::Outside { network: on });
        assert_eq!(snapshot.desk.len(), 1, "alone");
        assert_eq!(snapshot.elsewhere.len(), 3);
        assert_eq!(snapshot.listening, ListeningStatus::Off);
    }
}

/// As before there were places: one desk, whatever network that system is on.
#[test]
fn a_system_that_never_says_its_network_has_one_for_all() {
    let unsupported = || Msg::NetworkFailed(network_port::Error::Unsupported);
    let mut state = before_the_network(KeptPlaces {
        desk_without_a_place: vec![pc_at_the_office()],
        ..KeptPlaces::default()
    });

    let (changed, opened) = apply(&mut state, unsupported());

    assert_eq!(changed, Changed::Yes);
    let place = place_id(&state, "Main");
    let at = Whereabouts::At {
        place,
        network: NetworkId::UNTOLD,
    };
    assert_eq!(state.snapshot().whereabouts, at);
    let kept = opened.iter().find_map(|effect| match effect {
        Effect::KeepPlaces(kept) => Some(kept.clone()),
        _ => None,
    });

    let mut again = before_the_network(kept.expect("the place took the network"));
    effects(&mut again, unsupported());

    assert!(matches!(
        again.snapshot().whereabouts,
        Whereabouts::At {
            network: NetworkId::UNTOLD,
            ..
        }
    ));
}

#[test]
fn a_new_user_starts_outside() {
    let mut state = before_the_network(KeptPlaces::default());

    assert_eq!(effects(&mut state, settled(HOME)), []);

    let snapshot = state.snapshot();
    assert_eq!(
        snapshot.whereabouts,
        Whereabouts::Outside {
            network: Some(network(HOME))
        }
    );
    assert_eq!(snapshot.places, []);
    assert_eq!(snapshot.suggested_mark, Mark::Steps);
}

/// The other computer hears that the pointer leaves while its connection still stands, and then that it closed.
#[test]
fn when_the_network_goes_the_pointer_comes_home_and_nothing_stands() {
    let mut state = at_the_office();
    connect(&mut state, PC);
    let _ = apply(&mut state, crossed_right());
    assert_eq!(
        state.snapshot().in_control,
        InControl::Sending { to: "pc".into() }
    );

    let (changed, left) = apply(&mut state, Msg::NetworkLeft);

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        left,
        [
            Effect::ReleaseCapture,
            send(PC, Message::Leave),
            Effect::StopDiscovery,
            Effect::StopListening,
            Effect::StopClipboard,
        ]
    );
    let snapshot = state.snapshot();
    let office = place_id(&state, "Office");
    assert_eq!(
        snapshot.whereabouts,
        Whereabouts::Between { last: Some(office) }
    );
    assert_eq!(snapshot.in_control, InControl::Here);
    assert_eq!(status_of(&state, PC), Some(ComputerStatus::Offline));
    assert_eq!(snapshot.connections, []);
    assert_eq!(snapshot.shelf, []);
    assert_eq!(snapshot.listening, ListeningStatus::Off);
    assert_eq!(snapshot.discovery, DiscoveryStatus::Off);
    assert_eq!(
        effects(&mut state, crossed_right()),
        [Effect::ReleaseCapture]
    );
    assert_eq!(apply(&mut state, Msg::NetworkLeft), (Changed::No, vec![]));
}

#[test]
fn another_network_opens_another_desk_and_the_first_is_there_again_on_return() {
    let mut state = at_the_office();
    let _ = apply(
        &mut state,
        Msg::Move {
            computer: computer(PC).id,
            cell: cell(2, 2),
        },
    );

    let _ = apply(&mut state, Msg::NetworkLeft);
    let arrived = effects(&mut state, settled(HOME));
    assert_eq!(arrived, [listens(), Effect::StartClipboard]);
    assert_eq!(
        desk(&state),
        [
            (STUDIO, Cell::MIDDLE),
            (MINI, cell(1, 1)),
            (AIR, cell(3, 1)),
        ]
    );
    let _ = apply(&mut state, Msg::NetworkLeft);
    let _ = apply(&mut state, settled(OFFICE));

    assert!(desk(&state).contains(&(PC, cell(2, 2))));
}

/// A port may tell the next network without a word that the last one went.
#[test]
fn a_network_that_changes_without_a_word_closes_the_desk_all_the_same() {
    let mut state = at_the_office();
    connect(&mut state, PC);

    let moved = effects(&mut state, settled(GUEST));

    assert_eq!(
        moved,
        [
            Effect::StopDiscovery,
            Effect::StopListening,
            Effect::StopClipboard,
        ]
    );
    assert_eq!(state.snapshot().connections, []);
    assert_eq!(apply(&mut state, settled(GUEST)), (Changed::No, vec![]));
}

/// Every computer of a place answers as this one comes to it, as they do after a start.
#[test]
fn what_connects_on_arrival_is_no_news() {
    let mut state = on(GUEST, both_places());
    let _ = apply_at(&mut state, 100, settled(OFFICE));
    let _ = apply_at(&mut state, 100, Msg::Listening(port(24800)));
    let is_notice = |effects: &[Effect]| {
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::Notify(_)))
    };

    let _ = apply_at(&mut state, 101, heard(PC));
    let _ = apply_at(&mut state, 101, stood(PC));
    let (_, paired) = apply_at(&mut state, 101, received(PC, Message::Accepted));
    let (_, held) = apply_at(&mut state, 120, Msg::Woke);
    let _ = apply_at(&mut state, 160, heard(STRANGER));
    let (_, later) = apply_at(&mut state, 163, Msg::Woke);

    assert!(!is_notice(&paired), "{paired:?}");
    assert!(!is_notice(&held), "{held:?}");
    assert!(is_notice(&later), "{later:?}");
}

#[test]
fn what_the_ports_told_of_a_network_left_since_is_left_alone() {
    let told = [
        heard(PC),
        Msg::NearbyGone(computer(PC).id),
        Msg::DiscoveryFailed(discovery::Error::Failed("the socket closed".to_owned())),
        Msg::Listening(port(24802)),
        Msg::ListeningFailed(transport::Error::NoFreePort(PortRange::AUTO)),
        stood(PC),
        Msg::Unreachable {
            address: address(PC),
            reason: "nobody listens there".to_owned(),
        },
        Msg::ConnectionClosed(connection(PC)),
        received(PC, pair(PC, cell(1, 1), Trust::Given)),
        received(PC, Message::Accepted),
        checked(PC, Typed::There, Verdict::Right),
        Msg::ClipboardReceived {
            connection: connection(PC),
            copied: Copied::from_text("hello"),
        },
        Msg::Copied(Copied::from_text("hello")),
    ];
    for nowhere in [Msg::NetworkLeft, settled(GUEST)] {
        for msg in &told {
            let mut state = at_the_office();
            connect(&mut state, PC);
            let _ = apply(&mut state, nowhere.clone());
            let before = state.snapshot();

            let decided = apply(&mut state, msg.clone());

            assert_eq!(decided, (Changed::No, vec![]), "{msg:?}");
            assert_eq!(state.snapshot(), before, "{msg:?}");
        }
    }
}

#[test]
fn the_desk_follows_the_network_while_sharing_is_stopped_and_opens_when_it_starts() {
    let mut state = at_the_office();
    let _ = apply(&mut state, Msg::StopSharing);

    let _ = apply(&mut state, Msg::NetworkLeft);
    assert_eq!(effects(&mut state, settled(HOME)), []);
    assert_eq!(desk(&state).len(), 3);
    assert!(desk(&state).contains(&(MINI, cell(1, 1))));

    assert_eq!(
        effects(&mut state, Msg::StartSharing),
        [listens(), Effect::StartClipboard, Effect::StartInput,]
    );
}

#[test]
fn sharing_started_outside_waits_for_a_place() {
    let mut state = on(GUEST, both_places());
    let _ = apply(&mut state, Msg::StopSharing);

    assert_eq!(effects(&mut state, Msg::StartSharing), [Effect::StartInput]);
    assert_eq!(
        effects(&mut state, settled(OFFICE)),
        [listens(), Effect::StartClipboard]
    );
}

// --- What the person says of a network and a place --------------------------------------------------------------------

#[test]
fn a_new_place_opens_with_this_computer_alone_and_is_kept() {
    let mut state = on(GUEST, both_places());
    assert_eq!(state.snapshot().suggested_mark, Mark::Peak);

    let (changed, made) = apply(
        &mut state,
        Msg::MakePlace {
            network: network(GUEST),
            name: name("Studio"),
            mark: Mark::Peak,
        },
    );

    assert_eq!(changed, Changed::Yes);
    let mut kept = both_places();
    kept.places
        .push(kept_place("Studio", Mark::Peak, &[GUEST], Vec::new()));
    assert_eq!(
        made,
        [Effect::KeepPlaces(kept), listens(), Effect::StartClipboard,]
    );
    assert_eq!(desk(&state), [(STUDIO, Cell::MIDDLE)]);
    assert_eq!(state.snapshot().elsewhere.len(), 3);
}

#[test]
fn a_network_added_to_a_place_opens_its_desk_and_is_kept() {
    let mut state = on(GUEST, both_places());
    let place = place_id(&state, "Home");

    let joined = effects(
        &mut state,
        Msg::JoinPlace {
            network: network(GUEST),
            place,
        },
    );

    let mut kept = both_places();
    kept.places[1].networks = vec![network(HOME), network(GUEST)];
    assert_eq!(
        joined,
        [Effect::KeepPlaces(kept), listens(), Effect::StartClipboard,]
    );
    assert!(desk(&state).contains(&(MINI, cell(1, 1))));
    assert_eq!(state.snapshot().places[1].networks, 2);
}

/// The person trusts the network they saw. A click that comes after the network changed is not about the new one.
#[test]
fn an_answer_about_a_network_left_since_opens_nothing() {
    let mut state = on(GUEST, both_places());
    let home = place_id(&state, "Home");
    let answers = [
        Msg::MakePlace {
            network: network(GUEST),
            name: name("Studio"),
            mark: Mark::Peak,
        },
        Msg::JoinPlace {
            network: network(GUEST),
            place: home,
        },
        Msg::ForgetNetwork(network(GUEST)),
    ];
    for next in [Msg::NetworkLeft, settled(4), settled(OFFICE)] {
        let _ = apply(&mut state, next);
        let before = state.snapshot();
        for answer in &answers {
            assert_eq!(
                apply(&mut state, answer.clone()),
                (Changed::No, vec![]),
                "{answer:?}"
            );
        }
        assert_eq!(state.snapshot(), before);
    }
}

#[test]
fn forgetting_the_network_stops_sharing_here_at_once_and_keeps_the_desk() {
    let mut state = at_the_office();
    connect(&mut state, PC);
    let _ = apply(&mut state, crossed_right());

    let forgotten = effects(&mut state, Msg::ForgetNetwork(network(OFFICE)));

    let mut kept = both_places();
    kept.places[0].networks.clear();
    assert_eq!(
        forgotten,
        [
            Effect::ReleaseCapture,
            send(PC, Message::Leave),
            Effect::StopDiscovery,
            Effect::StopListening,
            Effect::StopClipboard,
            Effect::KeepPlaces(kept),
        ]
    );
    assert_eq!(desk(&state), [(STUDIO, Cell::MIDDLE)]);
    assert_eq!(
        state.snapshot().whereabouts,
        Whereabouts::Outside {
            network: Some(network(OFFICE))
        }
    );
    assert_eq!(state.snapshot().elsewhere.len(), 3, "all are paired still");
}

#[test]
fn a_place_is_renamed_and_kept_but_not_to_another_ones_name() {
    let mut state = at_the_office();
    let place = place_id(&state, "Home");
    let rename = |to: &str, mark| Msg::RenamePlace {
        place,
        name: name(to),
        mark,
    };

    assert_eq!(
        apply(&mut state, rename("office", Mark::Ears)),
        (Changed::No, vec![])
    );
    let renamed = effects(&mut state, rename("Flat", Mark::Clover));

    let mut kept = both_places();
    kept.places[1].name = name("Flat");
    kept.places[1].mark = Mark::Clover;
    assert_eq!(renamed, [Effect::KeepPlaces(kept)]);
}

#[test]
fn a_place_deleted_elsewhere_leaves_sharing_here_alone_and_its_computers_paired() {
    let mut state = at_the_office();
    connect(&mut state, PC);
    let place = place_id(&state, "Home");

    let deleted = effects(&mut state, Msg::ForgetPlace(place));

    let kept = KeptPlaces {
        places: vec![both_places().places.remove(0)],
        unplaced: vec![computer(MINI)],
        ..KeptPlaces::default()
    };
    assert_eq!(deleted, [Effect::KeepPlaces(kept)]);
    assert_eq!(status_of(&state, PC), Some(ComputerStatus::Connected));
    let snapshot = state.snapshot();
    assert_eq!(
        snapshot.elsewhere,
        [Far {
            computer: computer(MINI),
            place: None,
            reach: Reach::OutOfReach,
        }]
    );
}

#[test]
fn deleting_the_place_this_computer_is_at_stops_sharing_and_keeps_every_pairing() {
    let mut state = at_the_office();
    connect(&mut state, PC);
    let place = place_id(&state, "Office");

    let deleted = effects(&mut state, Msg::ForgetPlace(place));

    let kept = KeptPlaces {
        places: vec![both_places().places.remove(1)],
        unplaced: vec![computer(PC)],
        ..KeptPlaces::default()
    };
    assert_eq!(
        deleted,
        [
            Effect::StopDiscovery,
            Effect::StopListening,
            Effect::StopClipboard,
            Effect::KeepPlaces(kept),
        ]
    );
    assert_eq!(desk(&state), [(STUDIO, Cell::MIDDLE)]);
    assert_eq!(state.snapshot().elsewhere.len(), 3);
}

/// The one desk an earlier build kept goes on without the user doing anything, on the network it is first used on.
#[test]
fn a_desk_kept_before_there_were_places_becomes_one_on_the_first_network() {
    let kept = KeptPlaces {
        desk_without_a_place: vec![
            on_desk(STUDIO, Cell::MIDDLE, Arranger::ThisComputer),
            pc_at_the_office(),
        ],
        ..KeptPlaces::default()
    };
    let mut state = before_the_network(kept);
    assert_eq!(effects(&mut state, Msg::NetworkSettled(None)), []);

    let arrived = effects(&mut state, settled(GUEST));

    let main = kept_place("Main", Mark::Steps, &[GUEST], vec![pc_at_the_office()]);
    assert_eq!(
        arrived,
        [
            Effect::KeepPlaces(KeptPlaces {
                places: vec![main],
                ..KeptPlaces::default()
            }),
            listens(),
            Effect::StartClipboard,
        ]
    );
    let _ = apply(&mut state, Msg::Listening(port(24800)));
    connect(&mut state, PC);
}

// --- Trust belongs to the pairing -------------------------------------------------------------------------------------

/// Air is paired at home alone: the office here has pc only.
fn at_the_office_with_air_paired_at_home() -> State {
    let mut kept = both_places();
    kept.places[0].computers.pop();
    on(OFFICE, kept)
}

fn place_air(at: Cell) -> Msg {
    Msg::Place {
        computer: computer(AIR).id,
        cell: at,
    }
}

#[test]
fn a_computer_paired_at_another_place_is_nearby_here_and_shares_nothing() {
    let mut state = at_the_office_with_air_paired_at_home();

    let greeted = meet(&mut state, AIR);

    assert_eq!(greeted, [], "this desk has no cell for it");
    assert_eq!(standing_of(&state, AIR), Some(Standing::New));
    assert_eq!(
        elsewhere(&state),
        [
            (computer(MINI), Reach::OutOfReach),
            (computer(AIR), Reach::Nearby),
        ]
    );
    let enter = Message::Enter {
        edge: Edge::Left,
        along: Along::MIDDLE,
    };
    for (said, answer) in [
        (enter, vec![]),
        (Message::Input(click()), vec![]),
        (Message::TurnOnRemoteDesktop, vec![]),
    ] {
        assert_eq!(effects(&mut state, received(AIR, said)), answer);
    }
    let copied = Msg::ClipboardReceived {
        connection: connection(AIR),
        copied: Copied::from_text("hello"),
    };
    assert_eq!(apply(&mut state, copied), (Changed::No, vec![]));
    let mine = Msg::Copied(Copied::from_text("mine"));
    assert_eq!(effects(&mut state, mine), []);
}

#[test]
fn a_computer_paired_at_another_place_needs_no_code_to_stand_here_too() {
    let mut state = at_the_office_with_air_paired_at_home();
    let _ = meet(&mut state, AIR);

    let placed = effects(&mut state, place_air(cell(4, 1)));

    let mut kept = both_places();
    kept.places[0].computers = vec![
        pc_at_the_office(),
        on_desk(AIR, cell(4, 1), Arranger::ThisComputer),
    ];
    assert_eq!(
        placed,
        [
            Effect::KeepPlaces(kept),
            Effect::ExpectCode(connection(AIR)),
            send(AIR, pair(STUDIO, cell(4, 1), Trust::Given)),
        ],
        "it is told that this computer waits for no code; should it have forgotten this one, it types the code it is \
         shown"
    );
    let _ = apply(&mut state, received(AIR, Message::Accepted));
    assert_eq!(status_of(&state, AIR), Some(ComputerStatus::Connected));
}

#[test]
fn a_computer_paired_at_another_place_that_has_this_one_here_is_shown_where_it_asks() {
    let mut state = at_the_office_with_air_paired_at_home();
    let _ = meet(&mut state, AIR);

    let shown = effects(
        &mut state,
        received(AIR, pair(AIR, cell(1, 0), Trust::Given)),
    );

    let mut kept = both_places();
    kept.places[0].computers = vec![
        pc_at_the_office(),
        on_desk(AIR, cell(3, 2), Arranger::Other),
    ];
    assert_eq!(
        shown,
        [Effect::KeepPlaces(kept), send(AIR, Message::Accepted),]
    );
    assert_eq!(state.snapshot().pairing, None, "nobody is asked for a code");
    assert_eq!(status_of(&state, AIR), Some(ComputerStatus::Connected));
}

/// Only the pairing makes it so. Everybody else can say the same words, and a computer that forgot this one shows a code.
#[test]
fn nothing_said_stands_a_computer_here_that_was_not_paired_before() {
    for (number, trust) in [
        (STRANGER, Trust::Given),
        (STRANGER, Trust::WaitsForCode),
        (AIR, Trust::WaitsForCode),
    ] {
        let mut state = at_the_office_with_air_paired_at_home();
        let _ = meet(&mut state, number);

        let said = effects(
            &mut state,
            received(number, pair(number, cell(1, 1), trust)),
        );

        assert_eq!(
            said,
            [Effect::Notify(Notice::of(
                NoticeKind::PairingAsked,
                computer(number)
            ))]
        );
        assert_eq!(status_of(&state, number), None);
        assert!(state.snapshot().pairing.is_some(), "its code is asked for");
    }
}

#[test]
fn a_stranger_placed_here_waits_for_its_code_though_others_need_none() {
    let mut state = at_the_office_with_air_paired_at_home();
    let _ = meet(&mut state, STRANGER);

    let placed = effects(
        &mut state,
        Msg::Place {
            computer: computer(STRANGER).id,
            cell: cell(4, 1),
        },
    );

    assert_eq!(
        placed,
        [
            Effect::ExpectCode(connection(STRANGER)),
            send(STRANGER, pair(STUDIO, cell(4, 1), Trust::WaitsForCode)),
        ],
        "and it is not kept"
    );
    let _ = apply(&mut state, received(STRANGER, Message::Accepted));
    assert_eq!(
        status_of(&state, STRANGER),
        Some(ComputerStatus::Waiting(pairing_code(482_913)))
    );
    assert_eq!(state.snapshot().places[0].computers, [computer(PC)]);
}

/// It has this computer on its desk here, arranged by this one, whose desk here does not have it. To answer `Unpair`, as a
/// stranger is answered, would end the pairing at every place.
#[test]
fn a_computer_paired_at_another_place_is_not_told_to_end_the_pairing() {
    let mut state = at_the_office_with_air_paired_at_home();
    let _ = meet(&mut state, AIR);
    let _ = meet(&mut state, STRANGER);

    assert_eq!(effects(&mut state, received(AIR, Message::Accepted)), []);
    assert_eq!(status_of(&state, AIR), None);
    assert_eq!(
        effects(&mut state, received(STRANGER, Message::Accepted)),
        [send(STRANGER, Message::Unpair)]
    );
}

#[test]
fn a_computer_set_aside_here_is_declined_here_and_stays_paired() {
    let mut state = at_the_office_with_air_paired_at_home();
    let _ = apply(&mut state, heard(AIR));
    let _ = apply(&mut state, Msg::Ignore(computer(AIR).id));
    let _ = apply(&mut state, stood(AIR));

    let said = apply(
        &mut state,
        received(AIR, pair(AIR, cell(1, 1), Trust::Given)),
    );

    assert_eq!(said, (Changed::No, vec![send(AIR, Message::Decline)]));
    assert!(elsewhere(&state).contains(&(computer(AIR), Reach::Nearby)));
}

/// Air's user set this computer aside at the office, and is still paired with it at home.
#[test]
fn a_decline_takes_the_computer_off_this_desk_alone() {
    let mut state = at_the_office_with_air_paired_at_home();
    let _ = meet(&mut state, AIR);
    let _ = apply(&mut state, place_air(cell(4, 1)));

    let declined = effects(&mut state, received(AIR, Message::Decline));

    let mut kept = both_places();
    kept.places[0].computers.pop();
    assert_eq!(declined, [Effect::KeepPlaces(kept)]);
    assert_eq!(
        state.snapshot().toast.map(|shown| shown.toast),
        Some(Toast::Declined(computer(AIR)))
    );
    assert_eq!(status_of(&state, AIR), None);
    assert!(elsewhere(&state).contains(&(computer(AIR), Reach::Nearby)));
}

#[test]
fn taking_back_a_placing_here_keeps_a_pairing_from_before() {
    let mut state = at_the_office_with_air_paired_at_home();
    let _ = meet(&mut state, AIR);
    let _ = apply(&mut state, place_air(cell(4, 1)));
    let _ = apply(&mut state, received(AIR, Message::Accepted));

    let undone = effects(&mut state, Msg::UndoPlace(computer(AIR).id));

    let mut kept = both_places();
    kept.places[0].computers.pop();
    assert_eq!(
        undone,
        [
            Effect::CloseConnection(connection(AIR)),
            Effect::Connect(address(AIR)),
            Effect::KeepPlaces(kept),
        ],
        "it is not told that the pairing ended; on the next connection neither shares"
    );
    assert_eq!(status_of(&state, AIR), None);
    assert_eq!(standing_of(&state, AIR), Some(Standing::New));
}

/// Its user put it here and arranges the two, so it would come back at once: it is set aside instead.
#[test]
fn taking_off_a_computer_that_put_itself_here_sets_it_aside() {
    let mut state = at_the_office_with_air_paired_at_home();
    let _ = meet(&mut state, AIR);
    let there = received(AIR, pair(AIR, cell(1, 0), Trust::Given));
    let _ = apply(&mut state, there.clone());

    let undone = effects(&mut state, Msg::UndoPlace(computer(AIR).id));

    assert_eq!(undone[0], Effect::CloseConnection(connection(AIR)));
    assert_eq!(standing_of(&state, AIR), Some(Standing::Ignored));
    let _ = apply(&mut state, stood(AIR));
    assert_eq!(effects(&mut state, there), [send(AIR, Message::Decline)]);
    assert_eq!(status_of(&state, AIR), None);
}

#[test]
fn a_computer_set_aside_at_one_place_is_dialed_where_it_stands_on_the_desk() {
    let mut state = at_the_office_with_air_paired_at_home();
    let _ = meet(&mut state, AIR);
    let there = pair(AIR, cell(1, 0), Trust::Given);
    let _ = apply(&mut state, received(AIR, there));
    let _ = apply(&mut state, Msg::UndoPlace(computer(AIR).id));
    assert_eq!(standing_of(&state, AIR), Some(Standing::Ignored));

    let _ = apply(&mut state, settled(HOME));
    let _ = apply(&mut state, Msg::Listening(port(24800)));

    let dialed = effects(&mut state, heard(AIR));
    assert_eq!(dialed, [Effect::Connect(address(AIR))]);
}

#[test]
fn taking_back_the_only_placing_ends_the_pairing() {
    let mut state = at_the_office();
    connect(&mut state, PC);

    let undone = effects(&mut state, Msg::UndoPlace(computer(PC).id));

    let mut kept = both_places();
    kept.places[0].computers.remove(0);
    assert_eq!(
        undone,
        [send(PC, Message::Unpair), Effect::KeepPlaces(kept)]
    );
}

#[test]
fn ending_a_pairing_takes_the_computer_off_every_desk() {
    let mut state = at_the_office();
    connect(&mut state, AIR);

    let ended = effects(&mut state, Msg::EndPairing(computer(AIR).id));

    let kept = KeptPlaces {
        places: vec![office(vec![pc_at_the_office()]), home(vec![mini_at_home()])],
        ..KeptPlaces::default()
    };
    assert_eq!(
        ended,
        [send(AIR, Message::Unpair), Effect::KeepPlaces(kept)]
    );
    assert_eq!(
        apply(&mut state, Msg::EndPairing(computer(AIR).id)),
        (Changed::No, vec![])
    );
}

#[test]
fn the_pairing_with_a_computer_elsewhere_is_ended_from_here() {
    let mut state = on(GUEST, both_places());

    let ended = effects(&mut state, Msg::EndPairing(computer(MINI).id));

    let mut kept = both_places();
    kept.places[1].computers.remove(0);
    assert_eq!(ended, [Effect::KeepPlaces(kept)]);
    assert_eq!(state.snapshot().elsewhere.len(), 2);
}

/// Its user ended the pairing, which is one for every place, wherever this computer has it.
#[test]
fn a_pairing_ended_there_ends_at_every_place_and_is_told() {
    let mut state = at_the_office_with_air_paired_at_home();
    let _ = meet(&mut state, AIR);

    let (changed, ended) = apply(&mut state, received(AIR, Message::Unpair));

    let kept = KeptPlaces {
        places: vec![office(vec![pc_at_the_office()]), home(vec![mini_at_home()])],
        ..KeptPlaces::default()
    };
    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        ended,
        [
            Effect::Notify(Notice::of(NoticeKind::PairingEnded, computer(AIR))),
            Effect::KeepPlaces(kept),
        ]
    );
}

// --- A computer whose code has not been typed yet is trusted by nobody ------------------------------------------------

/// Studio at the office, with the stranger and the visitor placed there, each waiting for its code.
fn with_strangers_waiting() -> State {
    let mut state = at_the_office();
    for (number, cell) in [(STRANGER, cell(4, 1)), (VISITOR, cell(0, 1))] {
        let _ = meet(&mut state, number);
        let computer = computer(number).id;
        let _ = apply(&mut state, Msg::Place { computer, cell });
    }
    state
}

/// Whether anything this computer keeps or shows of its places has the stranger or the visitor in it.
fn knows_a_stranger(state: &State, effects: &[Effect]) -> bool {
    let strangers = [STRANGER, VISITOR].map(|number| computer(number).id);
    let is_it = |other: &Computer| strangers.contains(&other.id);
    let snapshot = state.snapshot();
    let kept = effects.iter().any(|effect| {
        let Effect::KeepPlaces(kept) = effect else {
            return false;
        };
        let on_a_desk = |place: &KeptPlace| place.computers.iter().any(|on| is_it(&on.computer));
        kept.places.iter().any(on_a_desk) || kept.unplaced.iter().any(is_it)
    });
    kept || snapshot.elsewhere.iter().any(|far| is_it(&far.computer))
        || snapshot
            .places
            .iter()
            .any(|place| place.computers.iter().any(is_it))
}

#[test]
fn a_pairing_that_waits_for_its_code_ends_with_the_network() {
    let office = place_id(&at_the_office(), "Office");
    for leaving in [
        Msg::NetworkLeft,
        settled(HOME),
        settled(GUEST),
        Msg::ForgetNetwork(network(OFFICE)),
        Msg::ForgetPlace(office),
    ] {
        let mut state = with_strangers_waiting();

        let mut done = effects(&mut state, leaving.clone());
        done.extend(effects(&mut state, settled(OFFICE)));
        for number in [STRANGER, VISITOR] {
            assert_eq!(status_of(&state, number), None, "{leaving:?}");
        }
        done.extend(effects(&mut state, settled(HOME)));

        assert!(!knows_a_stranger(&state, &done), "{leaving:?}");
        let _ = apply(&mut state, Msg::Listening(port(24800)));
        for number in [STRANGER, VISITOR] {
            assert_eq!(meet(&mut state, number), [], "{leaving:?}");
            assert_eq!(standing_of(&state, number), Some(Standing::New));
        }
    }
}

#[test]
fn what_is_kept_meanwhile_leaves_out_who_waits_for_a_code() {
    let mut state = with_strangers_waiting();
    let home = place_id(&state, "Home");

    let moved = effects(
        &mut state,
        Msg::Move {
            computer: computer(PC).id,
            cell: cell(2, 2),
        },
    );
    let deleted = effects(&mut state, Msg::ForgetPlace(home));

    assert!(!knows_a_stranger(&state, &moved));
    assert!(!knows_a_stranger(&state, &deleted));
    for number in [STRANGER, VISITOR] {
        let status = status_of(&state, number);
        let still_waits = matches!(status, Some(ComputerStatus::Waiting(_)));
        assert!(still_waits, "{status:?}");
    }
}

/// The code was typed there in time, so from then on it is as trusted as any.
#[test]
fn a_computer_whose_code_was_typed_is_trusted_at_the_next_place_too() {
    let mut state = with_strangers_waiting();
    let _ = apply(&mut state, checked(STRANGER, Typed::There, Verdict::Right));
    let _ = apply(&mut state, Msg::NetworkLeft);
    let _ = apply(&mut state, settled(HOME));
    let _ = apply(&mut state, Msg::Listening(port(24800)));
    let _ = meet(&mut state, STRANGER);

    let placed = effects(
        &mut state,
        Msg::Place {
            computer: computer(STRANGER).id,
            cell: cell(4, 1),
        },
    );

    assert!(
        placed.contains(&send(STRANGER, pair(STUDIO, cell(4, 1), Trust::Given))),
        "{placed:?}"
    );
}

// --- Keys -------------------------------------------------------------------------------------------------------------

#[test]
fn outside_a_key_has_no_desk_to_put_its_computer_on() {
    let key = ComputerKey::of(&computer(AIR), fingerprint(AIR));
    let refused = Some(Toast::Refused(Refusal::Outside));
    for nowhere in [Msg::NetworkLeft, settled(GUEST)] {
        let mut state = on(OFFICE, KeptPlaces::default());
        let _ = apply(&mut state, nowhere);

        let _ = apply(&mut state, Msg::KeyPasted(Some(key.clone())));
        assert_eq!(state.snapshot().trusting, None);
        assert_eq!(state.snapshot().toast.map(|shown| shown.toast), refused);
        let command = CommandId::new(1);
        let asked = Command::Trust {
            key: key.clone(),
            at: Some(cell(3, 1)),
            replace: false,
        };
        assert_eq!(
            effects(&mut state, Msg::Command { command, asked }),
            [Effect::Answer {
                command,
                answer: Answer::Refused(Refusal::Outside),
            }]
        );
        assert_eq!(state.snapshot().elsewhere, []);
    }
}

#[test]
fn yes_to_a_pasted_key_after_the_network_changed_trusts_nobody() {
    let mut state = at_the_office();
    let key = ComputerKey::of(&computer(STRANGER), fingerprint(STRANGER));
    let _ = apply(&mut state, Msg::WindowFocus(WindowFocus::Active));
    let _ = apply(&mut state, Msg::KeyPasted(Some(key)));
    assert!(state.snapshot().trusting.is_some());
    let _ = apply(&mut state, Msg::NetworkLeft);

    let trusted = effects(&mut state, Msg::TrustPastedKey);

    assert_eq!(trusted, []);
    assert!(!knows_a_stranger(&state, &trusted));
}
