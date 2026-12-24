//! Keeping the desk between starts: what starting asks of the store, what a recalled desk is, and when the desk is
//! kept again. `update` only.

use std::net::SocketAddr;

use burrow_app::port::store;
use burrow_app::port::transport::{ConnectionId, Direction, KeyExchange, Peer};
use burrow_app::{Changed, ComputerStatus, Effect, Msg, OnDesk, State, update};
use burrow_domain::{
    Arranger, Cell, Computer, Nearby, OnShelf, Placed, PortRange, Standing, WindowFocus,
};
use burrow_testkit::build::{
    accepted_on, at, code_typed_there, come_home, computer, computer_with_fingerprint, fingerprint,
    id, keeps, nearby, pairing_code, port,
};

fn new_state() -> State {
    State::new(computer("studio", "studio-mac"), fingerprint(5))
}

/// Started and listening at 1 s, alone on the desk at home.
fn started() -> State {
    started_with(Vec::new())
}

/// Like `started`, with `computers` on the desk an earlier start kept.
fn started_with(computers: Vec<Placed>) -> State {
    let mut state = new_state();
    let _ = apply_at(&mut state, 1, Msg::Started);
    for msg in come_home(computers) {
        let _ = apply_at(&mut state, 1, msg);
    }
    let _ = apply_at(&mut state, 1, Msg::Listening(port(24800)));
    state
}

fn apply_at(state: &mut State, secs: u64, msg: Msg) -> Vec<Effect> {
    apply_changing_at(state, secs, msg).1
}

fn apply_changing_at(state: &mut State, secs: u64, msg: Msg) -> (Changed, Vec<Effect>) {
    let mut effects = Vec::new();
    let changed = update(state, at(secs), msg, &mut effects);
    (changed, effects)
}

fn cell(column: u8, row: u8) -> Cell {
    Cell::new(column, row).expect("a test cell is on the board")
}

fn socket(text: &str) -> SocketAddr {
    text.parse().expect("a test address is an IP and a port")
}

/// The computer with fingerprint 8, as the desk keeps it.
fn air() -> Computer {
    computer_with_fingerprint(8, "air")
}

fn air_placed() -> Placed {
    Placed {
        computer: air(),
        cell: cell(3, 1),
        arranger: Arranger::ThisComputer,
    }
}

fn heard_air() -> Msg {
    Msg::NearbyHeard(Nearby {
        computer: air(),
        addresses: vec![socket("192.168.0.40:24801")],
    })
}

fn air_on_the_shelf_as_placed() -> OnShelf {
    OnShelf {
        nearby: Nearby {
            computer: air(),
            addresses: vec![socket("192.168.0.40:24801")],
        },
        standing: Standing::Placed,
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

/// The desk kept at an earlier start, recalled: this computer and `air` at (3, 1).
fn recalled_with_air() -> State {
    started_with(vec![air_placed()])
}

/// `nearby("air", "air-13")` heard and placed at (3, 1), after the quiet start.
fn with_air_placed_by_hand() -> State {
    let mut state = started();
    let _ = apply_at(&mut state, 10, Msg::NearbyHeard(nearby("air", "air-13")));
    let _ = apply_at(
        &mut state,
        10,
        Msg::Place {
            computer: id("air"),
            cell: cell(3, 1),
        },
    );
    state
}

#[test]
fn starting_recalls_the_kept_places_before_the_network_is_told() {
    let mut state = new_state();

    let effects = apply_at(&mut state, 0, Msg::Started);

    assert_eq!(
        effects,
        [
            Effect::RecallPlaces,
            Effect::StartCommands,
            Effect::ReadSshHosts,
            Effect::StartInput,
            Effect::WatchNetwork,
        ]
    );
}

#[test]
fn a_recalled_desk_is_the_desk_again_once_the_network_says_so() {
    let mut state = new_state();
    let _ = apply_at(&mut state, 1, Msg::Started);
    let [places, network] = come_home(vec![air_placed()]);

    let recalled = apply_changing_at(&mut state, 1, places);
    assert_eq!(recalled, (Changed::Yes, vec![]));
    assert_eq!(state.snapshot().desk.len(), 1, "at no place yet");
    let (changed, effects) = apply_changing_at(&mut state, 1, network);

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [Effect::Listen(PortRange::AUTO), Effect::StartClipboard]
    );
    assert_eq!(
        state.snapshot().desk,
        [
            OnDesk {
                computer: computer("studio", "studio-mac"),
                cell: Cell::MIDDLE,
                status: ComputerStatus::ThisComputer,
                round_trips: Vec::new(),
                disagreement: None,
                arranger: Arranger::ThisComputer,
                ssh_host: None,
                namesake: None,
            },
            OnDesk {
                computer: air(),
                cell: cell(3, 1),
                status: ComputerStatus::Offline,
                round_trips: Vec::new(),
                disagreement: None,
                arranger: Arranger::ThisComputer,
                ssh_host: None,
                namesake: None,
            },
        ]
    );
}

#[test]
fn a_computer_trusted_at_an_earlier_start_is_trusted_at_once() {
    let mut state = recalled_with_air();
    let _ = apply_at(&mut state, 60, Msg::WindowFocus(WindowFocus::Active));

    let effects = apply_at(&mut state, 60, heard_air());

    assert_eq!(effects, [Effect::Connect(socket("192.168.0.40:24801"))]);
    let snapshot = state.snapshot();
    assert_eq!(snapshot.notice, None, "it was found long ago");
    assert_eq!(snapshot.shelf, [air_on_the_shelf_as_placed()]);

    let _ = apply_at(
        &mut state,
        65,
        dialed_and_stood(0, 8, socket("192.168.0.40:24801")),
    );
    assert_eq!(
        state.snapshot().desk[1].status,
        ComputerStatus::Waiting(pairing_code(0)),
        "until it says it has this computer too"
    );
    let _ = apply_at(&mut state, 65, accepted_on(ConnectionId::new(0)));
    assert_eq!(state.snapshot().desk[1].status, ComputerStatus::Connected);
}

#[test]
fn places_that_cannot_be_recalled_leave_none() {
    let mut state = new_state();
    let _ = apply_at(&mut state, 1, Msg::Started);

    let (changed, effects) = apply_changing_at(
        &mut state,
        1,
        Msg::PlacesRecalled(Err(store::Error::Failed("desk.toml: not toml".to_owned()))),
    );

    assert_eq!(changed, Changed::No);
    assert_eq!(effects, []);
    assert_eq!(
        state
            .snapshot()
            .desk
            .iter()
            .map(|on_desk| on_desk.computer.clone())
            .collect::<Vec<_>>(),
        [computer("studio", "studio-mac")]
    );
}

/// The next start trusts every computer on the desk it finds, so one is kept only once it is trusted (#126).
#[test]
fn a_placed_computer_is_kept_once_its_code_was_typed_there_and_not_before() {
    let mut state = started();
    let _ = apply_at(&mut state, 10, heard_air());
    let connection = ConnectionId::new(0);
    let _ = apply_at(
        &mut state,
        10,
        dialed_and_stood(0, 8, socket("192.168.0.40:24801")),
    );

    let kept = |effects: Vec<Effect>| -> Vec<Effect> {
        effects
            .into_iter()
            .filter(|effect| matches!(effect, Effect::KeepPlaces(_)))
            .collect()
    };
    let placing = apply_at(
        &mut state,
        10,
        Msg::Place {
            computer: air().id,
            cell: cell(3, 1),
        },
    );
    assert_eq!(kept(placing), []);
    let accepted = apply_at(&mut state, 11, accepted_on(connection));
    assert_eq!(kept(accepted), [], "anybody can say so");

    let typed = apply_at(&mut state, 12, code_typed_there(connection));
    assert_eq!(kept(typed), [keeps(vec![air_placed()])]);
}

#[test]
fn taking_a_computer_back_keeps_the_desk() {
    let mut state = with_air_placed_by_hand();

    let effects = apply_at(&mut state, 11, Msg::UndoPlace(id("air")));

    assert_eq!(effects, [keeps(Vec::new())]);
}

#[test]
fn a_refused_placing_keeps_nothing() {
    let mut state = started();
    let _ = apply_at(&mut state, 10, Msg::NearbyHeard(nearby("air", "air-13")));

    let effects = apply_at(
        &mut state,
        10,
        Msg::Place {
            computer: id("air"),
            cell: Cell::MIDDLE,
        },
    );

    assert_eq!(effects, []);
}

#[test]
fn a_desk_not_kept_changes_nothing_on_screen() {
    let mut state = with_air_placed_by_hand();

    let (changed, effects) = apply_changing_at(
        &mut state,
        11,
        Msg::PlacesNotKept(store::Error::PermissionNeeded("desk.toml".to_owned())),
    );

    assert_eq!(changed, Changed::No);
    assert_eq!(effects, []);
}
