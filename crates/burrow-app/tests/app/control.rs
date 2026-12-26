//! Who is in control of the mouse and keyboard: where the pointer goes when it crosses an edge, and whose input is put in.
//! `update` only.

use std::net::SocketAddr;

use burrow_app::port::transport::{ConnectionId, Direction, KeyExchange, Message, Pairing, Peer};
use burrow_app::{Changed, Effect, InControl, InputStatus, Msg, State, update};
use burrow_domain::{
    Along, Arranger, Button, Cell, ComputerId, Edge, Input, KeyCode, Placed, Press,
};
use burrow_testkit::build::{
    accepted_on, at, come_home, computer_with_fingerprint, fingerprint, pairing_code, port,
};

const STUDIO: u8 = 5;
const AIR: u8 = 8;
const MINI: u8 = 9;
const STRANGER: u8 = 7;

fn cell(column: u8, row: u8) -> Cell {
    Cell::new(column, row).expect("a test cell is on the board")
}

fn placed(number: u8, name: &str, cell: Cell) -> Placed {
    Placed {
        computer: computer_with_fingerprint(number, name),
        cell,
        arranger: Arranger::ThisComputer,
    }
}

fn air_placed() -> Placed {
    placed(AIR, "air", cell(3, 1))
}

fn mini_placed() -> Placed {
    placed(MINI, "mini", cell(4, 1))
}

fn id_of(number: u8) -> ComputerId {
    ComputerId::from_fingerprint(fingerprint(number))
}

fn click() -> Input {
    Input::Button {
        button: Button::Left,
        press: Press::Down,
    }
}

fn key() -> Input {
    Input::Key {
        key: KeyCode::from_usage(0x04).expect("0x04 is a key"),
        press: Press::Down,
    }
}

/// A quarter of the way along an edge: not where any default would put the pointer.
fn quarter() -> Along {
    Along::new(0.25).expect("a fraction")
}

fn connection(number: u64) -> ConnectionId {
    ConnectionId::new(number)
}

/// Started and listening at 0 s, with the computers in `placed` on the desk next to this one (studio, fingerprint 5).
fn with_desk(placed: &[Placed]) -> State {
    let mut state = State::new(
        computer_with_fingerprint(STUDIO, "studio"),
        fingerprint(STUDIO),
    );
    let _ = apply(&mut state, Msg::Started);
    let _ = apply(&mut state, Msg::InputChecked(InputStatus::Allowed));
    for msg in come_home(placed.to_vec()) {
        let _ = apply(&mut state, msg);
    }
    let _ = apply(&mut state, Msg::Listening(port(24800)));
    state
}

fn apply(state: &mut State, msg: Msg) -> Vec<Effect> {
    apply_changing(state, msg).1
}

fn apply_changing(state: &mut State, msg: Msg) -> (Changed, Vec<Effect>) {
    apply_changing_at(state, 1, msg)
}

fn apply_changing_at(state: &mut State, secs: u64, msg: Msg) -> (Changed, Vec<Effect>) {
    let mut effects = Vec::new();
    let changed = update(state, at(secs), msg, &mut effects);
    (changed, effects)
}

fn stood(number: u64, other: u8) -> Msg {
    Msg::Connected {
        connection: connection(number),
        peer: Peer {
            fingerprint: fingerprint(other),
            key_exchange: KeyExchange::PostQuantum,
            code: pairing_code(0),
        },
        direction: Direction::Accepted,
        address: "192.168.0.40:24801"
            .parse::<SocketAddr>()
            .expect("a test address is an IP and a port"),
    }
}

/// Connected on `number` and paired: `other` holds studio on its desk too.
fn connect(state: &mut State, number: u64, other: u8) -> Vec<Effect> {
    let mut effects = apply(state, stood(number, other));
    effects.extend(apply(state, accepted_on(connection(number))));
    effects.extend(apply(
        state,
        received(number, Message::Access(InputStatus::Allowed)),
    ));
    effects
}

/// Air on the desk to the right of studio, connected on connection 1.
fn with_air() -> State {
    let mut state = with_desk(&[air_placed()]);
    let _ = connect(&mut state, 1, AIR);
    state
}

/// Air and mini on the desk in a row, connected on connections 1 and 2.
fn with_air_and_mini() -> State {
    let mut state = with_desk(&[air_placed(), mini_placed()]);
    let _ = connect(&mut state, 1, AIR);
    let _ = connect(&mut state, 2, MINI);
    state
}

fn received(number: u64, message: Message) -> Msg {
    Msg::Received {
        connection: connection(number),
        message,
    }
}

fn send(number: u64, message: Message) -> Effect {
    Effect::Send {
        connection: connection(number),
        message,
    }
}

/// The pointer crossed studio's right edge toward air.
fn sending_to_air() -> State {
    let mut state = with_air();
    let _ = apply(
        &mut state,
        Msg::Crossed {
            edge: Edge::Right,
            along: Along::MIDDLE,
        },
    );
    state
}

/// Air is in control of studio.
fn receiving_from_air() -> State {
    let mut state = with_air();
    let _ = apply(
        &mut state,
        received(
            1,
            Message::Enter {
                edge: Edge::Right,
                along: Along::MIDDLE,
            },
        ),
    );
    state
}

#[test]
fn a_connected_computer_must_be_paired_and_report_both_permissions() {
    let mut state = with_desk(&[air_placed()]);

    let effects = apply(&mut state, stood(1, AIR));
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::WatchEdges(_))),
        "{effects:?}"
    );

    let ready = Message::Access(InputStatus::Allowed);
    assert_eq!(
        apply(&mut state, received(1, ready.clone())),
        [],
        "untrusted"
    );
    assert_eq!(
        apply(&mut state, accepted_on(connection(1))),
        [
            send(1, ready.clone()),
            Effect::SetPairing {
                connection: connection(1),
                pairing: Pairing::OnDesk,
            }
        ]
    );
    for status in [
        InputStatus::Checking,
        InputStatus::MissingAccessibility,
        InputStatus::MissingInputMonitoring,
        InputStatus::MissingBoth,
        InputStatus::Unavailable,
    ] {
        assert_eq!(apply(&mut state, received(1, Message::Access(status))), []);
        assert!(!state.snapshot().joins[0].live);
        assert_eq!(
            apply(
                &mut state,
                Msg::Crossed {
                    edge: Edge::Right,
                    along: Along::MIDDLE
                }
            ),
            [Effect::ReleaseCapture]
        );
    }
    let effects = apply(&mut state, received(1, ready));
    assert_eq!(effects, [Effect::WatchEdges(vec![Edge::Right])]);
}

#[test]
fn a_blocked_third_computer_cannot_take_a_handoff() {
    let mut state = with_air_and_mini();
    apply(
        &mut state,
        received(2, Message::Access(InputStatus::MissingInputMonitoring)),
    );
    apply(
        &mut state,
        Msg::Crossed {
            edge: Edge::Right,
            along: Along::MIDDLE,
        },
    );
    assert_eq!(
        apply(
            &mut state,
            received(
                1,
                Message::ReachedEdge {
                    edge: Edge::Right,
                    along: Along::MIDDLE
                }
            )
        ),
        []
    );
    assert_eq!(
        apply(&mut state, Msg::Captured(click())),
        [send(1, Message::Input(click()))]
    );
}

#[test]
fn losing_either_permission_ends_control_and_unwatches_the_edge() {
    for status in [
        InputStatus::MissingAccessibility,
        InputStatus::MissingInputMonitoring,
    ] {
        let mut state = sending_to_air();
        let lost = apply(&mut state, received(1, Message::Access(status)));
        assert_eq!(
            lost,
            [
                Effect::ReleaseCapture,
                send(1, Message::Leave),
                Effect::WatchEdges(vec![])
            ]
        );
        assert_eq!(apply(&mut state, Msg::Captured(click())), []);
        let mut state = receiving_from_air();
        let lost = apply(&mut state, Msg::InputChecked(status));
        assert!(lost.contains(&Effect::ReleaseEmulated));
        assert!(lost.contains(&send(1, Message::Leave)));
        assert!(lost.contains(&send(1, Message::Access(status))));
        assert_eq!(
            apply(
                &mut state,
                received(
                    1,
                    Message::Enter {
                        edge: Edge::Right,
                        along: Along::MIDDLE
                    }
                )
            ),
            [send(1, Message::Leave)]
        );
        assert_eq!(apply(&mut state, received(1, Message::Input(click()))), []);
    }
}

#[test]
fn control_from_a_computer_on_the_desk_but_not_paired_is_left_out() {
    let mut state = with_desk(&[air_placed()]);
    let _ = apply(&mut state, stood(1, AIR));

    let effects = apply(
        &mut state,
        received(
            1,
            Message::Enter {
                edge: Edge::Left,
                along: Along::MIDDLE,
            },
        ),
    );
    let input = apply(&mut state, received(1, Message::Input(key())));

    assert_eq!(effects, []);
    assert_eq!(input, []);
}

#[test]
fn an_edge_is_no_longer_watched_once_its_connection_closes() {
    let mut state = with_air();

    let effects = apply(&mut state, Msg::ConnectionClosed(connection(1)));

    assert!(effects.contains(&Effect::WatchEdges(vec![])), "{effects:?}");
}

#[test]
fn a_computer_off_the_desk_has_no_edge_watched() {
    let mut state = with_desk(&[air_placed()]);

    let effects = apply(&mut state, stood(3, STRANGER));

    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::WatchEdges(_))),
        "{effects:?}"
    );
}

#[test]
fn the_watched_edges_are_told_only_when_they_change() {
    let mut state = with_air();

    let effects = apply(
        &mut state,
        Msg::RoundTrip {
            connection: connection(1),
            round_trip: std::time::Duration::from_millis(2),
        },
    );

    assert_eq!(effects, []);
}

#[test]
fn crossing_an_edge_sends_enter_over_the_opposite_edge() {
    let mut state = with_air();

    let (changed, effects) = apply_changing(
        &mut state,
        Msg::Crossed {
            edge: Edge::Right,
            along: Along::START,
        },
    );

    assert_eq!(changed, Changed::Yes, "the screen hears control went");
    assert_eq!(
        effects,
        [send(
            1,
            Message::Enter {
                edge: Edge::Left,
                along: Along::START
            }
        )],
        "crossed at the top, it comes in at the top"
    );
}

#[test]
fn crossing_an_edge_with_nobody_beside_gives_the_pointer_back() {
    let mut state = with_air();

    let effects = apply(
        &mut state,
        Msg::Crossed {
            edge: Edge::Top,
            along: Along::MIDDLE,
        },
    );

    assert_eq!(effects, [Effect::ReleaseCapture]);
}

#[test]
fn crossing_toward_a_computer_not_connected_gives_the_pointer_back() {
    let mut state = with_desk(&[air_placed()]);

    let effects = apply(
        &mut state,
        Msg::Crossed {
            edge: Edge::Right,
            along: Along::MIDDLE,
        },
    );

    assert_eq!(effects, [Effect::ReleaseCapture]);
}

#[test]
fn what_the_user_does_while_sending_goes_to_that_computer() {
    let mut state = sending_to_air();

    let effects = apply(&mut state, Msg::Captured(click()));

    assert_eq!(effects, [send(1, Message::Input(click()))]);
}

#[test]
fn what_capture_tells_while_here_is_dropped() {
    let mut state = with_air();

    let effects = apply(&mut state, Msg::Captured(click()));

    assert_eq!(effects, []);
}

#[test]
fn the_capture_ending_while_sending_says_leave_and_keeps_the_pointer_here() {
    let mut state = sending_to_air();

    let released = apply(&mut state, Msg::CaptureReleased);
    let after = apply(&mut state, Msg::Captured(click()));

    assert_eq!(released, [send(1, Message::Leave)]);
    assert_eq!(after, []);
}

#[test]
fn a_handoff_watches_the_return_edge_even_if_the_two_desks_differ() {
    let mut state = with_air();
    let entered = apply(
        &mut state,
        received(
            1,
            Message::Enter {
                edge: Edge::Left,
                along: Along::MIDDLE,
            },
        ),
    );
    assert!(entered.contains(&Effect::WatchEdges(vec![Edge::Left, Edge::Right])));
    let (_, reached) = apply_changing_at(
        &mut state,
        2,
        Msg::Reached {
            edge: Edge::Left,
            along: Along::MIDDLE,
        },
    );
    assert_eq!(
        reached,
        [send(
            1,
            Message::ReachedEdge {
                edge: Edge::Left,
                along: Along::MIDDLE
            }
        )]
    );
    let left = apply(&mut state, received(1, Message::Leave));
    assert!(left.contains(&Effect::WatchEdges(vec![Edge::Right])));
}

#[test]
fn enter_from_a_computer_on_the_desk_lets_its_input_in() {
    let mut state = with_air();

    let entered = apply(
        &mut state,
        received(
            1,
            Message::Enter {
                edge: Edge::Right,
                along: quarter(),
            },
        ),
    );
    let input = apply(&mut state, received(1, Message::Input(click())));

    assert_eq!(
        entered,
        [
            Effect::Enter {
                edge: Edge::Right,
                along: quarter()
            },
            Effect::WatchOwnInput(true)
        ],
        "the cursor comes in at the same place along the edge"
    );
    assert_eq!(input, [Effect::Emulate(click())]);
}

#[test]
fn input_without_enter_is_not_put_in() {
    let mut state = with_air();

    let effects = apply(&mut state, received(1, Message::Input(click())));

    assert_eq!(effects, []);
}

#[test]
fn a_computer_off_the_desk_cannot_take_control() {
    let mut state = with_desk(&[air_placed()]);
    let _ = connect(&mut state, 3, STRANGER);

    let entered = apply(
        &mut state,
        received(
            3,
            Message::Enter {
                edge: Edge::Left,
                along: Along::MIDDLE,
            },
        ),
    );
    let input = apply(&mut state, received(3, Message::Input(click())));

    assert_eq!(entered, []);
    assert_eq!(input, []);
}

#[test]
fn input_from_a_computer_not_in_control_is_not_put_in() {
    let mut state = with_air_and_mini();
    let _ = apply(
        &mut state,
        received(
            1,
            Message::Enter {
                edge: Edge::Left,
                along: Along::MIDDLE,
            },
        ),
    );

    let effects = apply(&mut state, received(2, Message::Input(click())));

    assert_eq!(effects, []);
}

#[test]
fn leave_lets_go_of_every_key_and_button() {
    let mut state = receiving_from_air();

    let left = apply(&mut state, received(1, Message::Leave));
    let after = apply(&mut state, received(1, Message::Input(click())));

    assert_eq!(
        left,
        [Effect::ReleaseEmulated, Effect::WatchOwnInput(false)]
    );
    assert_eq!(after, []);
}

#[test]
fn the_put_in_pointer_reaching_an_edge_tells_the_computer_in_control() {
    let mut state = with_air();
    let _ = apply(
        &mut state,
        received(
            1,
            Message::Enter {
                edge: Edge::Right,
                along: Along::MIDDLE,
            },
        ),
    );

    let (_, effects) = apply_changing_at(
        &mut state,
        1,
        Msg::Reached {
            edge: Edge::Right,
            along: Along::MIDDLE,
        },
    );

    assert_eq!(
        effects,
        [send(
            1,
            Message::ReachedEdge {
                edge: Edge::Right,
                along: Along::MIDDLE
            }
        )]
    );
}

#[test]
fn the_put_in_pointer_reaching_an_edge_after_control_came_back_sends_nothing_anywhere() {
    let mut state = with_air();
    let _ = apply(
        &mut state,
        received(
            1,
            Message::Enter {
                edge: Edge::Right,
                along: Along::MIDDLE,
            },
        ),
    );
    let _ = apply(&mut state, received(1, Message::Leave));

    let effects = apply(
        &mut state,
        Msg::Reached {
            edge: Edge::Right,
            along: Along::MIDDLE,
        },
    );

    assert_eq!(effects, []);
}

#[test]
fn this_computers_own_pointer_crossing_while_receiving_is_given_back() {
    let mut state = with_air();
    let _ = apply(
        &mut state,
        received(
            1,
            Message::Enter {
                edge: Edge::Right,
                along: Along::MIDDLE,
            },
        ),
    );

    let (_, effects) = apply_changing_at(
        &mut state,
        2,
        Msg::Crossed {
            edge: Edge::Left,
            along: Along::MIDDLE,
        },
    );

    assert_eq!(effects, [Effect::ReleaseCapture]);
}

#[test]
fn reached_edge_back_toward_this_computer_brings_the_pointer_home() {
    let mut state = sending_to_air();

    let effects = apply(
        &mut state,
        received(
            1,
            Message::ReachedEdge {
                edge: Edge::Left,
                along: Along::END,
            },
        ),
    );
    let after = apply(&mut state, Msg::Captured(click()));

    assert_eq!(
        effects,
        [
            Effect::ReleaseCaptureTo {
                edge: Edge::Right,
                along: Along::END
            },
            send(1, Message::Leave)
        ],
        "the cursor comes back over this computer's facing edge at the same place"
    );
    assert_eq!(after, []);
}

#[test]
fn reached_edge_toward_a_third_computer_hands_the_pointer_on() {
    let mut state = with_air_and_mini();
    let _ = apply(
        &mut state,
        Msg::Crossed {
            edge: Edge::Right,
            along: Along::MIDDLE,
        },
    );

    let effects = apply(
        &mut state,
        received(
            1,
            Message::ReachedEdge {
                edge: Edge::Right,
                along: quarter(),
            },
        ),
    );
    let after = apply(&mut state, Msg::Captured(click()));

    assert_eq!(
        effects,
        [
            send(1, Message::Leave),
            send(
                2,
                Message::Enter {
                    edge: Edge::Left,
                    along: quarter()
                }
            )
        ],
        "handed on at the same place along the edge"
    );
    assert_eq!(after, [send(2, Message::Input(click()))]);
}

#[test]
fn reached_edge_toward_nobody_changes_nothing() {
    let mut state = sending_to_air();

    let effects = apply(
        &mut state,
        received(
            1,
            Message::ReachedEdge {
                edge: Edge::Top,
                along: Along::MIDDLE,
            },
        ),
    );
    let after = apply(&mut state, Msg::Captured(click()));

    assert_eq!(effects, []);
    assert_eq!(after, [send(1, Message::Input(click()))]);
}

#[test]
fn reached_edge_from_a_computer_not_being_sent_to_is_ignored() {
    let mut state = with_air_and_mini();
    let _ = apply(
        &mut state,
        Msg::Crossed {
            edge: Edge::Right,
            along: Along::MIDDLE,
        },
    );

    let effects = apply(
        &mut state,
        received(
            2,
            Message::ReachedEdge {
                edge: Edge::Right,
                along: Along::MIDDLE,
            },
        ),
    );

    assert_eq!(effects, []);
}

#[test]
fn a_closed_connection_while_sending_gives_the_pointer_back() {
    let mut state = sending_to_air();

    let effects = apply(&mut state, Msg::ConnectionClosed(connection(1)));
    let after = apply(&mut state, Msg::Captured(click()));

    assert!(effects.contains(&Effect::ReleaseCapture), "{effects:?}");
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::Send { .. })),
        "{effects:?}"
    );
    assert_eq!(after, []);
}

#[test]
fn a_closed_connection_while_receiving_lets_go_of_the_keys() {
    let mut state = receiving_from_air();

    let effects = apply(&mut state, Msg::ConnectionClosed(connection(1)));
    let after = apply(&mut state, received(1, Message::Input(click())));

    assert!(effects.contains(&Effect::ReleaseEmulated), "{effects:?}");
    assert_eq!(after, []);
}

#[test]
fn taking_the_computer_off_the_desk_while_sending_tells_it_to_leave() {
    let mut state = sending_to_air();

    let effects = apply(&mut state, Msg::UndoPlace(id_of(AIR)));

    let told: Vec<_> = effects
        .into_iter()
        .filter(|effect| !matches!(effect, Effect::KeepPlaces(_)))
        .collect();
    assert_eq!(
        told,
        [
            Effect::ReleaseCapture,
            send(1, Message::Leave),
            send(1, Message::Unpair),
            Effect::SetPairing {
                connection: connection(1),
                pairing: Pairing::Unpaired,
            },
            Effect::WatchEdges(vec![])
        ]
    );
}

#[test]
fn enter_while_sending_gives_way() {
    let mut state = sending_to_air();

    let entered = apply(
        &mut state,
        received(
            1,
            Message::Enter {
                edge: Edge::Right,
                along: Along::MIDDLE,
            },
        ),
    );
    let input = apply(&mut state, received(1, Message::Input(click())));

    let at = Along::MIDDLE;
    assert_eq!(
        entered,
        [
            Effect::ReleaseCaptureTo {
                edge: Edge::Right,
                along: at
            },
            send(1, Message::Leave),
            Effect::Enter {
                edge: Edge::Right,
                along: at
            },
            Effect::WatchOwnInput(true)
        ],
        "given back where the pointer comes in, so the two agree"
    );
    assert_eq!(input, [Effect::Emulate(click())]);
}

#[test]
fn enter_from_another_computer_while_receiving_lets_go_of_the_first() {
    let mut state = with_air_and_mini();
    let _ = apply(
        &mut state,
        received(
            1,
            Message::Enter {
                edge: Edge::Left,
                along: Along::MIDDLE,
            },
        ),
    );

    let entered = apply(
        &mut state,
        received(
            2,
            Message::Enter {
                edge: Edge::Left,
                along: Along::MIDDLE,
            },
        ),
    );
    let from_mini = apply(&mut state, received(2, Message::Input(key())));
    let from_air = apply(&mut state, received(1, Message::Input(click())));

    assert_eq!(
        entered,
        [
            Effect::ReleaseEmulated,
            Effect::Enter {
                edge: Edge::Left,
                along: Along::MIDDLE
            }
        ]
    );
    assert_eq!(from_mini, [Effect::Emulate(key())]);
    assert_eq!(from_air, []);
}

#[test]
fn stopping_while_sending_leaves_the_pointer_here_after_starting_again() {
    let mut state = sending_to_air();

    let _ = apply(&mut state, Msg::StopSharing);
    let _ = apply(&mut state, Msg::StartSharing);
    let _ = apply(&mut state, Msg::Listening(port(24800)));
    let _ = connect(&mut state, 4, AIR);
    let effects = apply(&mut state, Msg::Captured(click()));

    assert_eq!(effects, []);
}

/// The screen shows which way the mouse and keyboard went, and nothing else of
/// control: no notice, no input. It hears of control only when that changes.
#[test]
fn the_screen_hears_only_which_way_control_went() {
    let mut sending = with_air();
    let mut receiving = with_air();
    let before = sending.snapshot();
    assert_eq!(before.in_control, InControl::Here);
    let sent = || InControl::Sending { to: "air".into() };
    let received_from = || InControl::Receiving { from: "air".into() };
    let tells = [
        (
            Msg::Crossed {
                edge: Edge::Right,
                along: Along::MIDDLE,
            },
            true,
            sent(),
        ),
        (Msg::Captured(click()), true, sent()),
        (
            received(
                1,
                Message::ReachedEdge {
                    edge: Edge::Left,
                    along: Along::MIDDLE,
                },
            ),
            true,
            InControl::Here,
        ),
        (
            received(
                1,
                Message::Enter {
                    edge: Edge::Left,
                    along: Along::MIDDLE,
                },
            ),
            false,
            received_from(),
        ),
        (received(1, Message::Input(click())), false, received_from()),
        (
            Msg::Reached {
                edge: Edge::Right,
                along: Along::MIDDLE,
            },
            false,
            received_from(),
        ),
        (received(1, Message::Leave), false, InControl::Here),
    ];

    for (msg, while_sending, in_control) in tells {
        let state = if while_sending {
            &mut sending
        } else {
            &mut receiving
        };
        let was = state.snapshot().in_control;
        let (changed, _) = apply_changing(state, msg.clone());

        let mut snapshot = state.snapshot();
        assert_eq!(snapshot.in_control, in_control, "{msg:?}");
        let went = snapshot.in_control != was;
        assert_eq!(changed == Changed::Yes, went, "{msg:?}");
        snapshot.in_control = InControl::Here;
        assert_eq!(snapshot, before, "{msg:?}");
    }
}
