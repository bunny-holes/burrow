//! Placing a computer from the shelf on the desk, taking it back, and what the desk shows of each computer. `update` only.

use std::net::SocketAddr;

use burrow_app::port::transport::{ConnectionId, Direction, KeyExchange, Message, Peer, Trust};
use burrow_app::{Changed, ComputerStatus, Effect, Msg, OnDesk, State, update};
use burrow_domain::{
    Arranger, Cell, Edge, Nearby, Notice, NoticeKind, Placed, Toward, WindowFocus,
};
use burrow_testkit::build::{
    accepted_on, at, code_typed_there, computer, computer_with_fingerprint, fingerprint, id,
    nearby, pairing_code, placed, port, waiting,
};

/// Started and listening at 1 s, so what is heard right after is in the quiet start and brings no notice.
fn started() -> State {
    let mut state = State::new(computer("studio", "studio-mac"), fingerprint(5));
    apply(&mut state, Msg::Started);
    apply(
        &mut state,
        Msg::InputChecked(burrow_app::InputStatus::Allowed),
    );
    apply(&mut state, Msg::Listening(port(24800)));
    state
}

fn apply(state: &mut State, msg: Msg) -> Vec<Effect> {
    apply_at(state, 1, msg)
}

fn apply_at(state: &mut State, secs: u64, msg: Msg) -> Vec<Effect> {
    apply_changing_at(state, secs, msg).1
}

/// What `update` wants done, leaving out which edges are watched: that is not what these tests are about (`control.rs`).
fn apply_changing_at(state: &mut State, secs: u64, msg: Msg) -> (Changed, Vec<Effect>) {
    let mut effects = Vec::new();
    let changed = update(state, at(secs), msg, &mut effects);
    effects.retain(|effect| {
        !matches!(
            effect,
            Effect::WatchEdges(_)
                | Effect::Send {
                    message: Message::Access(_),
                    ..
                }
        )
    });
    (changed, effects)
}

fn cell(column: u8, row: u8) -> Cell {
    Cell::new(column, row).expect("a test cell is on the board")
}

fn place(key: &str, cell: Cell) -> Msg {
    Msg::Place {
        computer: id(key),
        cell,
    }
}

fn socket(text: &str) -> SocketAddr {
    text.parse().expect("a test address is an IP and a port")
}

fn this_computer_on_desk() -> OnDesk {
    OnDesk {
        computer: computer("studio", "studio-mac"),
        cell: Cell::MIDDLE,
        status: ComputerStatus::ThisComputer,
        round_trips: Vec::new(),
        disagreement: None,
        arranger: Arranger::ThisComputer,
        ssh_host: None,
        namesake: None,
    }
}

fn this_placed() -> Placed {
    Placed {
        computer: computer("studio", "studio-mac"),
        cell: Cell::MIDDLE,
        arranger: Arranger::ThisComputer,
    }
}

fn air_placed(cell: Cell) -> Placed {
    Placed {
        computer: computer("air", "air-13"),
        cell,
        arranger: Arranger::ThisComputer,
    }
}

fn air_on_desk(cell: Cell, status: ComputerStatus) -> OnDesk {
    OnDesk {
        computer: computer("air", "air-13"),
        cell,
        status,
        round_trips: Vec::new(),
        disagreement: None,
        arranger: Arranger::ThisComputer,
        ssh_host: None,
        namesake: None,
    }
}

/// `air` heard nearby, on the shelf and waiting.
fn with_air_on_the_shelf() -> State {
    let mut state = started();
    let _ = apply(&mut state, Msg::NearbyHeard(nearby("air", "air-13")));
    state
}

/// A computer whose id is fingerprint 8, heard at 192.168.0.40 on port 24801.
fn heard_with_fingerprint() -> Msg {
    Msg::NearbyHeard(Nearby {
        computer: computer_with_fingerprint(8, "air"),
        addresses: vec![socket("192.168.0.40:24801")],
    })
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

fn the_computer_with_fingerprint_8() -> burrow_domain::ComputerId {
    computer_with_fingerprint(8, "air").id
}

/// Air says on `connection` that it has studio on its desk too: from then on the two are paired.
fn accepted(connection: u64) -> Msg {
    accepted_on(ConnectionId::new(connection))
}

fn mini_placed(cell: Cell) -> Placed {
    Placed {
        computer: computer("mini", "mini"),
        cell,
        arranger: Arranger::ThisComputer,
    }
}

#[test]
fn a_new_computer_goes_on_the_desk_in_a_free_cell_and_stands_placed_on_the_shelf() {
    let mut state = with_air_on_the_shelf();

    let (changed, effects) = apply_changing_at(&mut state, 1, place("air", cell(3, 1)));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [],
        "not kept: nothing proves yet which computer it is"
    );
    let snapshot = state.snapshot();
    assert_eq!(
        snapshot.desk,
        [
            this_computer_on_desk(),
            air_on_desk(cell(3, 1), ComputerStatus::Offline)
        ]
    );
    assert_eq!(snapshot.shelf, [placed("air", "air-13")]);
}

#[test]
fn a_computer_does_not_go_on_a_taken_cell() {
    let mut state = with_air_on_the_shelf();

    let (changed, effects) = apply_changing_at(&mut state, 1, place("air", Cell::MIDDLE));

    assert_eq!(changed, Changed::No);
    assert_eq!(effects, []);
    assert_eq!(state.snapshot().desk, [this_computer_on_desk()]);
}

#[test]
fn a_computer_is_placed_only_once() {
    let mut state = with_air_on_the_shelf();
    let _ = apply(&mut state, place("air", cell(3, 1)));

    let (changed, _) = apply_changing_at(&mut state, 1, place("air", cell(4, 1)));

    assert_eq!(changed, Changed::No);
    assert_eq!(
        state.snapshot().desk,
        [
            this_computer_on_desk(),
            air_on_desk(cell(3, 1), ComputerStatus::Offline)
        ]
    );
}

#[test]
fn only_a_new_computer_on_the_shelf_is_placed() {
    let mut state = with_air_on_the_shelf();
    let _ = apply(&mut state, Msg::NearbyHeard(nearby("pi", "pi-zero")));
    let _ = apply(&mut state, Msg::Ignore(id("pi")));

    let (not_on_the_shelf, _) = apply_changing_at(&mut state, 1, place("ghost", cell(3, 1)));
    let (ignored, _) = apply_changing_at(&mut state, 1, place("pi", cell(3, 1)));

    assert_eq!(not_on_the_shelf, Changed::No);
    assert_eq!(ignored, Changed::No);
    assert_eq!(state.snapshot().desk, [this_computer_on_desk()]);
}

#[test]
fn a_placed_computer_cannot_be_ignored() {
    let mut state = with_air_on_the_shelf();
    let _ = apply(&mut state, place("air", cell(3, 1)));

    let (changed, _) = apply_changing_at(&mut state, 1, Msg::Ignore(id("air")));

    assert_eq!(changed, Changed::No);
    assert_eq!(state.snapshot().shelf, [placed("air", "air-13")]);
}

#[test]
fn undoing_a_placing_takes_the_computer_off_the_desk_and_it_waits_again() {
    let mut state = with_air_on_the_shelf();
    let _ = apply(&mut state, place("air", cell(3, 1)));

    let (changed, effects) = apply_changing_at(&mut state, 1, Msg::UndoPlace(id("air")));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(effects, [Effect::KeepDesk(vec![this_placed()])]);
    let snapshot = state.snapshot();
    assert_eq!(snapshot.desk, [this_computer_on_desk()]);
    assert_eq!(snapshot.shelf, [waiting("air", "air-13")]);
}

#[test]
fn this_computer_never_comes_off_its_desk() {
    let mut state = started();

    let (changed, _) = apply_changing_at(&mut state, 1, Msg::UndoPlace(id("studio")));

    assert_eq!(changed, Changed::No);
    assert_eq!(state.snapshot().desk, [this_computer_on_desk()]);
}

#[test]
fn a_computer_on_the_desk_shows_the_code_until_it_was_typed_there_and_then_is_connected() {
    let mut state = started();
    let dialed = socket("192.168.0.40:24801");
    let _ = apply(&mut state, heard_with_fingerprint());
    let _ = apply(&mut state, dialed_and_stood(0, 8, dialed));
    let _ = apply(
        &mut state,
        Msg::Place {
            computer: the_computer_with_fingerprint_8(),
            cell: cell(3, 1),
        },
    );

    let status = |state: &State| state.snapshot().desk[1].status;
    assert_eq!(status(&state), ComputerStatus::Waiting(pairing_code(0)));
    let _ = apply(&mut state, code_typed_there(ConnectionId::new(0)));
    let _ = apply(&mut state, accepted(0));
    assert_eq!(status(&state), ComputerStatus::Connected);

    // Closed right after it stood, so it is not dialed again.
    assert_eq!(apply_at(&mut state, 2, closed(0)), []);
    assert_eq!(status(&state), ComputerStatus::Offline);
}

#[test]
fn a_connection_alone_puts_nothing_on_the_desk() {
    let mut state = started();
    let _ = apply(&mut state, heard_with_fingerprint());

    let _ = apply(
        &mut state,
        dialed_and_stood(0, 8, socket("192.168.0.40:24801")),
    );

    let snapshot = state.snapshot();
    assert_eq!(snapshot.desk, [this_computer_on_desk()]);
    assert_eq!(snapshot.connections.len(), 1, "an untrusted one waits");
}

#[test]
fn a_computer_on_the_desk_that_comes_back_is_not_announced() {
    let mut state = started();
    let _ = apply_at(&mut state, 60, Msg::WindowFocus(WindowFocus::Active));
    let _ = apply_at(&mut state, 60, Msg::NearbyHeard(nearby("air", "air-13")));
    let number = state.snapshot().notice.expect("announced").number;
    let _ = apply_at(&mut state, 60, place("air", cell(3, 1)));
    let _ = apply_at(&mut state, 60, Msg::NearbyGone(id("air")));

    let (changed, effects) =
        apply_changing_at(&mut state, 60, Msg::NearbyHeard(nearby("air", "air-13")));

    assert_eq!(changed, Changed::Yes, "it is on the shelf again");
    assert_eq!(
        effects,
        [Effect::Connect(socket("192.168.0.40:24809"))],
        "dialed, and no OS notification"
    );
    let snapshot = state.snapshot();
    assert_eq!(snapshot.notice.expect("the old one").number, number);
    assert_eq!(snapshot.shelf, [placed("air", "air-13")]);
}

#[test]
fn a_placed_computer_is_dialed_again_when_a_steady_connection_closes() {
    let mut state = started();
    let _ = apply(&mut state, heard_with_fingerprint());
    let _ = apply(
        &mut state,
        dialed_and_stood(0, 8, socket("192.168.0.40:24801")),
    );
    let _ = apply(
        &mut state,
        Msg::Place {
            computer: the_computer_with_fingerprint_8(),
            cell: cell(3, 1),
        },
    );
    let _ = apply(&mut state, code_typed_there(ConnectionId::new(0)));
    let _ = apply(&mut state, accepted(0));

    assert_eq!(
        apply_at(&mut state, 10, closed(0)),
        [
            Effect::Notify(Notice {
                kind: NoticeKind::Disconnected,
                computer: computer_with_fingerprint(8, "air")
            }),
            Effect::Connect(socket("192.168.0.40:24801"))
        ]
    );
}

/// What the desk's joins say, as (from, toward, live).
fn joins_of(state: &State) -> Vec<(Cell, Toward, bool)> {
    state
        .snapshot()
        .joins
        .iter()
        .map(|desk_join| {
            (
                desk_join.join.from(),
                desk_join.join.toward(),
                desk_join.live,
            )
        })
        .collect()
}

#[test]
fn a_computer_placed_beside_this_one_is_joined_and_live_while_connected() {
    let mut state = started();
    let _ = apply(&mut state, heard_with_fingerprint());
    let _ = apply(
        &mut state,
        Msg::Place {
            computer: the_computer_with_fingerprint_8(),
            cell: cell(3, 1),
        },
    );

    assert_eq!(joins_of(&state), [(Cell::MIDDLE, Toward::Right, false)]);

    let _ = apply(
        &mut state,
        dialed_and_stood(0, 8, socket("192.168.0.40:24801")),
    );
    // Connected, but not paired until the other end's user typed the code: nothing crosses yet.
    assert_eq!(joins_of(&state), [(Cell::MIDDLE, Toward::Right, false)]);
    let _ = apply(&mut state, code_typed_there(ConnectionId::new(0)));
    let _ = apply(&mut state, accepted_on(ConnectionId::new(0)));
    assert_eq!(joins_of(&state), [(Cell::MIDDLE, Toward::Right, false)]);
    apply(
        &mut state,
        Msg::Received {
            connection: ConnectionId::new(0),
            message: Message::Access(burrow_app::InputStatus::Allowed),
        },
    );
    assert_eq!(joins_of(&state), [(Cell::MIDDLE, Toward::Right, true)]);

    let _ = apply_at(&mut state, 2, closed(0));
    assert_eq!(joins_of(&state), [(Cell::MIDDLE, Toward::Right, false)]);
}

#[test]
fn a_computer_placed_apart_is_not_joined() {
    let mut state = with_air_on_the_shelf();

    let _ = apply(&mut state, place("air", cell(4, 0)));

    assert_eq!(joins_of(&state), []);
}

#[test]
fn moving_and_nudging_keep_the_new_layout_while_sharing_is_stopped() {
    let mut state = started();
    apply(
        &mut state,
        Msg::DeskRecalled(Ok(vec![this_placed(), air_placed(cell(3, 1))])),
    );
    apply(&mut state, Msg::StopSharing);
    for (msg, destination) in [
        (
            Msg::Move {
                computer: id("air"),
                cell: cell(0, 0),
            },
            cell(0, 0),
        ),
        (
            Msg::Nudge {
                computer: id("air"),
                toward: Edge::Bottom,
            },
            cell(0, 1),
        ),
    ] {
        let mut effects = Vec::new();
        assert_eq!(update(&mut state, at(2), msg, &mut effects), Changed::Yes);
        assert_eq!(
            effects,
            [Effect::KeepDesk(vec![
                this_placed(),
                air_placed(destination)
            ])]
        );
        assert_eq!(state.snapshot().desk[1].cell, destination);
    }
}

#[test]
fn dropping_on_a_computer_keeps_both_swapped_cells() {
    let mut state = started();
    apply(
        &mut state,
        Msg::DeskRecalled(Ok(vec![
            this_placed(),
            air_placed(cell(3, 1)),
            mini_placed(cell(1, 1)),
        ])),
    );
    let mut effects = Vec::new();

    let changed = update(
        &mut state,
        at(2),
        Msg::Move {
            computer: id("air"),
            cell: cell(1, 1),
        },
        &mut effects,
    );

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [Effect::KeepDesk(vec![
            this_placed(),
            air_placed(cell(1, 1)),
            mini_placed(cell(3, 1)),
        ])]
    );
}

#[test]
fn this_computer_stays_in_the_middle() {
    let mut state = with_air_on_the_shelf();
    apply(&mut state, place("air", cell(3, 1)));

    for msg in [
        Msg::Move {
            computer: id("studio"),
            cell: cell(0, 0),
        },
        Msg::Nudge {
            computer: id("studio"),
            toward: Edge::Bottom,
        },
        Msg::Move {
            computer: id("air"),
            cell: Cell::MIDDLE,
        },
    ] {
        assert_eq!(
            apply_changing_at(&mut state, 2, msg.clone()),
            (Changed::No, vec![]),
            "{msg:?}"
        );
    }
    assert_eq!(state.snapshot().desk[0].cell, Cell::MIDDLE);
    assert_eq!(state.snapshot().desk[1].cell, cell(3, 1));
}

#[test]
fn refused_moves_and_nudges_have_no_effect() {
    let mut state = with_air_on_the_shelf();
    apply(&mut state, place("air", cell(2, 0)));
    let before = state.snapshot();

    for msg in [
        Msg::Move {
            computer: id("studio"),
            cell: Cell::MIDDLE,
        },
        Msg::Move {
            computer: id("missing"),
            cell: cell(2, 0),
        },
        Msg::Nudge {
            computer: id("studio"),
            toward: Edge::Top,
        },
        Msg::Nudge {
            computer: id("air"),
            toward: Edge::Top,
        },
        Msg::Nudge {
            computer: id("missing"),
            toward: Edge::Bottom,
        },
    ] {
        let mut effects = Vec::new();
        assert_eq!(update(&mut state, at(2), msg, &mut effects), Changed::No);
        assert_eq!(effects, []);
        assert_eq!(state.snapshot(), before);
    }
}

#[test]
fn moving_a_connected_neighbour_changes_the_watched_edge() {
    let mut state = started();
    let computer = the_computer_with_fingerprint_8();
    apply(&mut state, heard_with_fingerprint());
    apply(
        &mut state,
        dialed_and_stood(0, 8, socket("192.168.0.40:24801")),
    );
    apply(
        &mut state,
        Msg::Place {
            computer: computer.clone(),
            cell: cell(3, 1),
        },
    );
    apply(&mut state, code_typed_there(ConnectionId::new(0)));
    apply(&mut state, accepted(0));
    apply(
        &mut state,
        Msg::Received {
            connection: ConnectionId::new(0),
            message: Message::Access(burrow_app::InputStatus::Allowed),
        },
    );
    let mut effects = Vec::new();

    let changed = update(
        &mut state,
        at(2),
        Msg::Move {
            computer,
            cell: cell(1, 1),
        },
        &mut effects,
    );

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            Effect::KeepDesk(vec![
                this_placed(),
                Placed {
                    computer: computer_with_fingerprint(8, "air"),
                    cell: cell(1, 1),
                    arranger: Arranger::ThisComputer,
                }
            ]),
            Effect::Send {
                connection: ConnectionId::new(0),
                message: Message::Pair {
                    name: this_placed().computer.name,
                    os: this_placed().computer.os,
                    cell: cell(1, 1),
                    trust: Trust::Given,
                },
            },
            Effect::WatchEdges(vec![Edge::Left]),
        ]
    );
}
