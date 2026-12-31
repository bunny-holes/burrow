//! What keeps the mouse and keyboard safe: what the computer in control holds down here is let go when it leaves, goes
//! away, goes quiet or floods; this computer's own hand takes control back; the pointer goes on over the edge it just
//! came in over; and the OS's permission is shown and tried again. `update` only.

use std::net::SocketAddr;
use std::time::Duration;

use burrow_app::port::input_capture;
use burrow_app::port::transport::{ConnectionId, Direction, KeyExchange, Message, Peer};
use burrow_app::{Changed, Effect, InControl, InputStatus, Msg, State, update};
use burrow_domain::{
    Along, Arranger, Button, Cell, Edge, Gesture, GesturePhase, Input, KeyCode, Placed, Press,
    SystemMotion, Timestamp,
};
use burrow_testkit::build::{
    accepted_on, come_home, computer_with_fingerprint, fingerprint, pairing_code, port,
};

const STUDIO: u8 = 5;
const AIR: u8 = 8;

/// The moment `millis` milliseconds after the clock started.
fn at(millis: u64) -> Timestamp {
    Timestamp::from_start(Duration::from_millis(millis))
}

fn apply(state: &mut State, millis: u64, msg: Msg) -> Vec<Effect> {
    apply_changing(state, millis, msg).1
}

fn apply_changing(state: &mut State, millis: u64, msg: Msg) -> (Changed, Vec<Effect>) {
    let mut effects = Vec::new();
    let changed = update(state, at(millis), msg, &mut effects);
    (changed, effects)
}

fn key(usage: u16, press: Press) -> Input {
    Input::Key {
        key: KeyCode::from_usage(usage).expect("a test key is on the keyboard page"),
        press,
    }
}

/// The key that types "t" on a US layout: the key that typed on and on.
fn t_down() -> Input {
    key(0x17, Press::Down)
}

fn t_up() -> Input {
    key(0x17, Press::Up)
}

fn t_repeat() -> Input {
    Input::KeyRepeat {
        key: KeyCode::from_usage(0x17).expect("0x17 is a key"),
    }
}

fn left(press: Press) -> Input {
    Input::Button {
        button: Button::Left,
        press,
    }
}

fn motion() -> Input {
    Input::Motion { dx: 2.0, dy: 0.0 }
}

fn connection() -> ConnectionId {
    ConnectionId::new(1)
}

fn received(message: Message) -> Msg {
    Msg::Received {
        connection: connection(),
        message,
    }
}

fn from_air(input: Input) -> Msg {
    received(Message::Input(input))
}

fn send(message: Message) -> Effect {
    Effect::Send {
        connection: connection(),
        message,
    }
}

fn connected_to_air(connection: ConnectionId, direction: Direction) -> Msg {
    Msg::Connected {
        connection,
        peer: Peer {
            fingerprint: fingerprint(AIR),
            key_exchange: KeyExchange::PostQuantum,
            code: pairing_code(0),
        },
        direction,
        address: "192.168.0.40:24801"
            .parse::<SocketAddr>()
            .expect("a test address is an IP and a port"),
    }
}

/// Studio (this computer, fingerprint 5) sharing from 0 s with air placed to its right, connected and paired on connection 1.
fn with_air() -> State {
    let mut state = State::new(
        computer_with_fingerprint(STUDIO, "studio"),
        fingerprint(STUDIO),
    );
    let _ = apply(&mut state, 0, Msg::Started);
    let _ = apply(&mut state, 0, Msg::InputChecked(InputStatus::Allowed));
    let air = Placed {
        computer: computer_with_fingerprint(AIR, "air"),
        cell: Cell::new(3, 1).expect("a test cell is on the board"),
        arranger: Arranger::ThisComputer,
    };
    for msg in come_home(vec![air]) {
        let _ = apply(&mut state, 0, msg);
    }
    let _ = apply(&mut state, 0, Msg::Listening(port(24800)));
    let _ = apply(
        &mut state,
        0,
        connected_to_air(connection(), Direction::Accepted),
    );
    // Air holds studio on its desk too: the two are paired.
    let _ = apply(&mut state, 0, accepted_on(connection()));
    apply(
        &mut state,
        0,
        received(Message::Access(InputStatus::Allowed)),
    );
    state
}

/// Air took control of studio at 1 s, its pointer coming in over studio's right edge.
fn receiving_from_air() -> State {
    let mut state = with_air();
    let _ = apply(
        &mut state,
        1000,
        received(Message::Enter {
            edge: Edge::Right,
            along: Along::MIDDLE,
        }),
    );
    state
}

/// The pointer crossed studio's right edge toward air at 1 s.
fn sending_to_air() -> State {
    let mut state = with_air();
    let _ = apply(
        &mut state,
        1000,
        Msg::Crossed {
            edge: Edge::Right,
            along: Along::MIDDLE,
        },
    );
    state
}

fn swipe(phase: GesturePhase, progress: f64) -> Input {
    Input::Gesture(Gesture::System {
        motion: SystemMotion::Vertical,
        phase,
        progress,
        velocity: 0.0,
    })
}

#[test]
fn a_swipe_keeps_its_steps_and_stays_alive_while_the_fingers_pause() {
    let mut state = sending_to_air();
    let began = swipe(GesturePhase::Began, 0.0);
    let changed = swipe(GesturePhase::Changed, -0.25);
    let ended = swipe(GesturePhase::Ended, -0.75);
    assert_eq!(apply(&mut state, 1000, Msg::Captured(changed)), []);
    for step in [began, changed] {
        assert_eq!(
            apply(&mut state, 1000, Msg::Captured(step)),
            [send(Message::Input(step))]
        );
    }
    assert_eq!(
        apply(&mut state, 1100, Msg::Woke),
        [send(Message::Probe(1)), Effect::KeepCapture]
    );
    assert_eq!(
        apply(&mut state, 1110, Msg::Captured(ended)),
        [send(Message::Input(ended))]
    );
}

#[test]
fn losing_control_cancels_an_open_swipe_through_the_same_release_as_a_key() {
    for loss in [
        received(Message::Leave),
        Msg::ConnectionClosed(connection()),
        received(Message::Unpair),
        Msg::OwnInput,
        Msg::StopSharing,
    ] {
        let mut state = receiving_from_air();
        for step in [
            swipe(GesturePhase::Began, 0.0),
            swipe(GesturePhase::Changed, 0.25),
        ] {
            assert_eq!(
                apply(&mut state, 1000, from_air(step)),
                [Effect::Emulate(step)]
            );
        }
        assert_eq!(state.wake_at(), Some(at(1400)));
        let effects = apply(&mut state, 1100, loss);
        assert_eq!(
            effects
                .iter()
                .filter(|effect| **effect == Effect::ReleaseEmulated)
                .count(),
            1,
            "{effects:?}"
        );
        assert!(
            state.wake_at().is_none_or(|wake| wake > at(1400)),
            "nothing is held any more"
        );
        assert_eq!(
            apply(&mut state, 1200, from_air(swipe(GesturePhase::Ended, 1.0))),
            []
        );
    }
}

#[test]
fn a_late_gesture_cannot_resume_after_silence() {
    let mut state = receiving_from_air();
    let began = swipe(GesturePhase::Began, 0.0);
    let changed = swipe(GesturePhase::Changed, 0.5);
    let cancelled = swipe(GesturePhase::Cancelled, 0.5);
    assert_eq!(
        apply(&mut state, 1000, from_air(began)),
        [Effect::Emulate(began)]
    );
    assert_eq!(
        apply(&mut state, 1100, received(Message::Probe(1))),
        [Effect::ReadProgress {
            connection: connection(),
            probe: 1
        }]
    );
    assert_eq!(state.wake_at(), Some(at(1500)));
    assert_eq!(
        apply(&mut state, 1500, from_air(changed)),
        [Effect::ReleaseEmulated]
    );
    assert_eq!(apply(&mut state, 1510, from_air(cancelled)), []);
    assert_eq!(
        apply(&mut state, 1520, from_air(began)),
        [Effect::Emulate(began)]
    );
    assert_eq!(
        apply(&mut state, 1530, from_air(cancelled)),
        [Effect::Emulate(cancelled)]
    );
    assert_eq!(state.wake_at(), None);
}

#[test]
fn a_closed_connection_lets_go_of_a_key_held_here() {
    let mut state = receiving_from_air();
    let _ = apply(&mut state, 1000, from_air(t_down()));

    let effects = apply(&mut state, 1100, Msg::ConnectionClosed(connection()));

    assert!(effects.contains(&Effect::ReleaseEmulated), "{effects:?}");
    assert_eq!(
        state.wake_at(),
        Some(at(11_100)),
        "nothing is held any more, and air is dialed again after a pause"
    );
}

#[test]
fn a_key_held_by_a_computer_gone_quiet_is_let_go() {
    let mut state = receiving_from_air();
    let _ = apply(&mut state, 1000, from_air(t_down()));

    assert_eq!(state.wake_at(), Some(at(1400)));
    let early = apply(&mut state, 1399, Msg::Woke);
    let quiet = apply(&mut state, 1400, Msg::Woke);
    let after = apply(&mut state, 1500, from_air(motion()));

    assert_eq!(early, []);
    assert_eq!(quiet, [Effect::ReleaseEmulated]);
    assert_eq!(state.wake_at(), None);
    assert_eq!(after, [Effect::Emulate(motion())], "control stays with air");
}

#[test]
fn a_keep_alive_or_a_repeat_keeps_a_held_key_down() {
    let mut state = receiving_from_air();
    let _ = apply(&mut state, 1000, from_air(t_down()));

    let kept = apply(&mut state, 1300, received(Message::Probe(1)));
    let not_quiet = apply(&mut state, 1500, Msg::Woke);
    let repeat = apply(&mut state, 1600, from_air(t_repeat()));

    assert_eq!(
        kept,
        [Effect::ReadProgress {
            connection: connection(),
            probe: 1
        }]
    );
    assert_eq!(not_quiet, []);
    assert_eq!(
        repeat,
        [Effect::Emulate(t_repeat())],
        "a repeat is put in as it came"
    );
    assert_eq!(state.wake_at(), Some(at(2000)));
}

#[test]
fn a_late_repeat_or_keep_alive_cannot_beat_the_wake_up() {
    for late in [from_air(t_repeat()), received(Message::Probe(1))] {
        let mut state = receiving_from_air();
        let _ = apply(&mut state, 1000, from_air(t_down()));

        // The mailbox can deliver a message at the deadline before it reports a timeout.
        assert_eq!(apply(&mut state, 1400, late)[0], Effect::ReleaseEmulated);
        assert_eq!(state.wake_at(), None);
        assert_eq!(apply(&mut state, 1401, Msg::Woke), []);
    }
}

#[test]
fn late_input_after_quiet_does_not_keep_another_key_down() {
    let mut state = receiving_from_air();
    let _ = apply(&mut state, 1000, from_air(t_down()));
    let _ = apply(&mut state, 1000, from_air(left(Press::Down)));
    assert_eq!(
        apply(&mut state, 1400, Msg::Woke),
        [Effect::ReleaseEmulated]
    );

    let other = key(0x04, Press::Down);
    assert_eq!(
        apply(&mut state, 1500, from_air(other)),
        [Effect::Emulate(other)]
    );
    for late in [t_repeat(), t_up(), left(Press::Up)] {
        assert_eq!(apply(&mut state, 1800, from_air(late)), []);
    }
    assert_eq!(state.wake_at(), Some(at(1900)));
    assert_eq!(
        apply(&mut state, 1900, Msg::Woke),
        [Effect::ReleaseEmulated]
    );
}

#[test]
fn a_new_press_after_local_takeover_and_reentry_allows_repeats_and_dragging_again() {
    let mut state = receiving_from_air();
    let _ = apply(&mut state, 1000, from_air(t_down()));
    let _ = apply(&mut state, 1000, from_air(left(Press::Down)));
    let _ = apply(&mut state, 1100, Msg::OwnInput);
    assert_eq!(apply(&mut state, 1200, from_air(t_repeat())), []);
    let _ = apply(
        &mut state,
        2000,
        received(Message::Enter {
            edge: Edge::Right,
            along: Along::MIDDLE,
        }),
    );

    for late in [t_repeat(), t_up(), left(Press::Up)] {
        assert_eq!(apply(&mut state, 2010, from_air(late)), []);
    }
    for input in [t_down(), left(Press::Down)] {
        assert_eq!(
            apply(&mut state, 2020, from_air(input)),
            [Effect::Emulate(input)]
        );
        assert_eq!(apply(&mut state, 2020, from_air(input)), []);
    }
    for time in (2100..=3000).step_by(100) {
        assert_eq!(
            apply(&mut state, time, received(Message::Probe(time))),
            [Effect::ReadProgress {
                connection: connection(),
                probe: time
            }]
        );
    }
    for input in [t_repeat(), motion(), t_up(), left(Press::Up)] {
        assert_eq!(
            apply(&mut state, 3100, from_air(input)),
            [Effect::Emulate(input)]
        );
    }
    assert_eq!(state.wake_at(), None);
}

#[test]
fn a_replacement_connection_needs_its_own_pairing_enter_and_presses() {
    let mut state = receiving_from_air();
    let _ = apply(&mut state, 1000, from_air(t_down()));
    let _ = apply(&mut state, 1000, from_air(left(Press::Down)));
    let new = ConnectionId::new(2);
    let on_new = |message| Msg::Received {
        connection: new,
        message,
    };

    let replaced = apply(&mut state, 1100, connected_to_air(new, Direction::Dialed));
    assert!(replaced.contains(&Effect::ReleaseEmulated), "{replaced:?}");
    for said in [Message::Accepted, Message::Access(InputStatus::Allowed)] {
        let _ = apply(&mut state, 1100, on_new(said));
    }
    assert_eq!(state.wake_at(), None);
    assert_eq!(
        apply(&mut state, 1110, on_new(Message::Input(t_down()))),
        []
    );
    let _ = apply(
        &mut state,
        1120,
        on_new(Message::Enter {
            edge: Edge::Right,
            along: Along::MIDDLE,
        }),
    );
    assert_eq!(
        apply(&mut state, 1130, on_new(Message::Input(t_repeat()))),
        []
    );
    assert_eq!(
        apply(&mut state, 1140, on_new(Message::Input(t_down()))),
        [Effect::Emulate(t_down())]
    );
    for old in [
        from_air(t_up()),
        received(Message::Leave),
        Msg::ConnectionClosed(connection()),
    ] {
        assert_eq!(apply(&mut state, 1150, old), []);
    }
    assert_eq!(
        apply(&mut state, 1160, on_new(Message::Input(t_up()))),
        [Effect::Emulate(t_up())]
    );
}

#[test]
fn replacing_the_connection_while_sending_returns_the_capture() {
    let mut state = sending_to_air();
    let _ = apply(&mut state, 1000, Msg::Captured(t_down()));
    let new = ConnectionId::new(2);
    let replaced = apply(&mut state, 1100, connected_to_air(new, Direction::Dialed));
    assert!(replaced.contains(&Effect::ReleaseCapture), "{replaced:?}");
    assert!(replaced.contains(&Effect::WatchEdges(vec![])));
    assert_eq!(
        apply(
            &mut state,
            1101,
            received(Message::Access(InputStatus::Allowed))
        ),
        []
    );
    assert_eq!(
        apply(
            &mut state,
            1102,
            Msg::Crossed {
                edge: Edge::Right,
                along: Along::MIDDLE
            }
        ),
        [Effect::ReleaseCapture]
    );
    assert!(!replaced.contains(&Effect::Send {
        connection: new,
        message: Message::Leave,
    }));
    assert_eq!(state.wake_at(), None);
    assert_eq!(apply(&mut state, 1110, Msg::Captured(t_repeat())), []);
}

#[test]
fn nothing_held_waits_for_nothing() {
    let mut state = receiving_from_air();
    let _ = apply(&mut state, 1000, from_air(motion()));
    let _ = apply(&mut state, 1100, from_air(t_down()));
    let _ = apply(&mut state, 1150, from_air(t_up()));

    assert_eq!(state.wake_at(), None);
    assert_eq!(apply(&mut state, 5000, Msg::Woke), []);
}

#[test]
fn a_button_held_counts_as_held_too() {
    let mut state = receiving_from_air();
    let click = Input::Button {
        button: Button::Left,
        press: Press::Down,
    };
    let _ = apply(&mut state, 1000, from_air(click));

    assert_eq!(
        apply(&mut state, 1400, Msg::Woke),
        [Effect::ReleaseEmulated]
    );
}

#[test]
fn the_computer_in_control_says_it_is_there_while_a_key_is_held() {
    let mut state = sending_to_air();
    let _ = apply(&mut state, 1000, Msg::Captured(t_down()));

    assert_eq!(state.wake_at(), Some(at(1100)));
    let early = apply(&mut state, 1050, Msg::Woke);
    let kept = apply(&mut state, 1100, Msg::Woke);
    assert_eq!(state.wake_at(), Some(at(1200)));
    let _ = apply(&mut state, 1150, Msg::Captured(t_up()));

    assert_eq!(early, []);
    assert_eq!(kept, [send(Message::Probe(1)), Effect::KeepCapture]);
    assert_eq!(
        state.wake_at(),
        Some(at(1200)),
        "even an idle pointer needs answers"
    );
}

#[test]
fn losing_the_cursor_hold_sends_the_ups_before_leave_and_returns_control_here() {
    let mut state = sending_to_air();
    let _ = apply(&mut state, 1000, Msg::Captured(t_down()));
    let _ = apply(&mut state, 1000, Msg::Captured(left(Press::Down)));
    assert_eq!(state.wake_at(), Some(at(1100)));

    // When the OS will not hold the cursor, capture reports the ups and ends without a release request.
    for input in [left(Press::Up), t_up()] {
        let up = input_capture::Event::Input(input);
        assert_eq!(
            apply(&mut state, 1050, up.into()),
            [send(Message::Input(input))]
        );
    }
    let released = input_capture::Event::Released;
    assert_eq!(
        apply(&mut state, 1050, released.into()),
        [send(Message::Leave)]
    );
    assert_eq!(state.wake_at(), None);
    assert_eq!(apply(&mut state, 1060, Msg::Captured(motion())), []);
    assert_eq!(
        apply(
            &mut state,
            1100,
            Msg::Crossed {
                edge: Edge::Right,
                along: Along::MIDDLE
            }
        ),
        [send(Message::Enter {
            edge: Edge::Left,
            along: Along::MIDDLE
        })]
    );
}

#[test]
fn this_computers_own_input_takes_control_back() {
    let mut state = with_air();
    let entered = apply(
        &mut state,
        1000,
        received(Message::Enter {
            edge: Edge::Right,
            along: Along::MIDDLE,
        }),
    );
    let _ = apply(&mut state, 1000, from_air(t_down()));

    let taken = apply(&mut state, 1100, Msg::OwnInput);
    let after = apply(&mut state, 1200, from_air(t_down()));

    assert_eq!(
        entered,
        [
            Effect::Enter {
                edge: Edge::Right,
                along: Along::MIDDLE
            },
            Effect::WatchOwnInput(true)
        ]
    );
    assert_eq!(
        taken,
        [
            Effect::ReleaseEmulated,
            send(Message::Leave),
            Effect::WatchOwnInput(false)
        ]
    );
    assert_eq!(after, [], "air is no longer in control");
}

#[test]
fn own_input_while_nobody_else_is_in_control_changes_nothing() {
    let mut state = sending_to_air();

    assert_eq!(
        apply(&mut state, 1100, Msg::OwnInput),
        [send(Message::Probe(1)), Effect::KeepCapture]
    );
}

#[test]
fn leave_from_the_computer_the_pointer_is_on_gives_the_pointer_back() {
    let mut state = sending_to_air();
    let _ = apply(&mut state, 1000, Msg::Captured(t_down()));
    let _ = apply(&mut state, 1100, Msg::Woke);
    let answer = Message::Progress {
        probe: 1,
        put_in: true,
    };
    let _ = apply(&mut state, 1110, received(answer));

    let left = apply(&mut state, 1150, received(Message::Leave));
    let after = apply(&mut state, 1200, Msg::Captured(t_up()));

    assert_eq!(left, [Effect::ReleaseCapture]);
    assert_eq!(after, []);
    assert_eq!(state.wake_at(), None, "no keep-alive once back here");
}

/// Air's own mouse was used just before the pointer crossed to it again: its `Leave` is about the time before, and it
/// takes itself for driven from here once it hears of this crossing.
#[test]
fn a_leave_before_any_answer_since_the_crossing_is_answered_with_one() {
    let mut state = sending_to_air();

    let left = apply(&mut state, 1050, received(Message::Leave));

    assert_eq!(left, [Effect::ReleaseCapture, send(Message::Leave)]);
}

#[test]
fn a_flood_of_input_is_let_go_and_control_comes_back() {
    let mut state = receiving_from_air();

    for _ in 0..4000 {
        assert_eq!(
            apply(&mut state, 1500, from_air(motion())),
            [Effect::Emulate(motion())]
        );
    }
    let flooded = apply(&mut state, 1500, from_air(motion()));
    let after = apply(&mut state, 1600, from_air(motion()));

    assert_eq!(
        flooded,
        [
            Effect::ReleaseEmulated,
            send(Message::Leave),
            Effect::WatchOwnInput(false)
        ]
    );
    assert_eq!(after, []);
}

#[test]
fn the_count_of_a_flood_starts_over_every_second() {
    let mut state = receiving_from_air();
    for _ in 0..4000 {
        let _ = apply(&mut state, 1000, from_air(motion()));
    }

    let next_second = apply(&mut state, 2000, from_air(motion()));

    assert_eq!(next_second, [Effect::Emulate(motion())]);
}

#[test]
fn reaching_back_right_after_coming_in_tells_the_computer_in_control_at_once() {
    let mut state = receiving_from_air();

    let back = apply(
        &mut state,
        1001,
        Msg::Reached {
            edge: Edge::Right,
            along: Along::MIDDLE,
        },
    );

    assert_eq!(
        back,
        [send(Message::ReachedEdge {
            edge: Edge::Right,
            along: Along::MIDDLE
        })]
    );
}

#[test]
fn the_pointer_that_came_back_crosses_again_at_once() {
    let mut state = sending_to_air();
    apply(&mut state, 1500, Msg::Woke);
    apply(
        &mut state,
        1510,
        received(Message::Progress {
            probe: 1,
            put_in: true,
        }),
    );
    let _ = apply(
        &mut state,
        2000,
        received(Message::ReachedEdge {
            edge: Edge::Left,
            along: Along::MIDDLE,
        }),
    );

    let again = apply(
        &mut state,
        2001,
        Msg::Crossed {
            edge: Edge::Right,
            along: Along::MIDDLE,
        },
    );

    assert_eq!(
        again,
        [send(Message::Enter {
            edge: Edge::Left,
            along: Along::MIDDLE
        })]
    );
}

#[test]
fn stopping_sharing_lets_go_of_what_is_put_in_before_the_ports_stop() {
    let mut state = receiving_from_air();
    let _ = apply(&mut state, 1000, from_air(t_down()));

    let effects = apply(&mut state, 1100, Msg::StopSharing);

    let let_go = effects
        .iter()
        .position(|effect| *effect == Effect::ReleaseEmulated)
        .expect("what was put in is let go");
    let left = effects
        .iter()
        .position(|effect| *effect == send(Message::Leave))
        .expect("air hears that control ended");
    let stopped = effects
        .iter()
        .position(|effect| *effect == Effect::StopListening)
        .expect("the connections close");
    assert!(let_go < stopped && left < stopped, "{effects:?}");
    assert_eq!(state.wake_at(), None);
}

#[test]
fn quitting_while_sending_gives_the_pointer_back_and_says_leave_first() {
    let mut state = sending_to_air();

    let effects = apply(&mut state, 1100, Msg::Quit);

    assert_eq!(effects[..2], [Effect::ReleaseCapture, send(Message::Leave)]);
    assert!(effects.contains(&Effect::StopInput), "{effects:?}");
}

#[test]
fn the_core_keeps_the_capture_with_each_probe_and_only_while_sending() {
    let mut state = sending_to_air();
    assert_eq!(apply(&mut state, 1050, Msg::Woke), [], "no probe due yet");
    for probe in 1..=3 {
        let now = 1000 + 100 * probe;
        assert_eq!(
            apply(&mut state, now, Msg::Woke),
            [send(Message::Probe(probe)), Effect::KeepCapture]
        );
        let _ = apply(
            &mut state,
            now,
            received(Message::Progress {
                probe,
                put_in: true,
            }),
        );
    }
    let _ = apply(&mut state, 1350, received(Message::Leave));
    assert_eq!(
        apply(&mut state, 1400, Msg::Woke),
        [],
        "back here: nothing to keep"
    );
}

#[test]
fn the_button_on_the_computer_the_pointer_came_from_lets_go_and_says_leave() {
    let mut state = sending_to_air();
    let _ = apply(&mut state, 1000, Msg::Captured(t_down()));

    let (changed, effects) = apply_changing(&mut state, 1050, Msg::BringPointerBack);

    assert_eq!(effects, [Effect::ReleaseCapture, send(Message::Leave)]);
    assert_eq!(changed, Changed::Yes, "the screen hears control came back");
    assert_eq!(state.snapshot().in_control, InControl::Here);
    assert_eq!(
        state.wake_at(),
        None,
        "no probe and no keeping once back here"
    );
    assert_eq!(apply(&mut state, 1060, Msg::Captured(t_up())), []);
}

#[test]
fn the_button_on_the_computer_the_pointer_went_to_lets_go_here_and_tells_the_computer_in_control() {
    let mut state = receiving_from_air();
    let _ = apply(&mut state, 1000, from_air(t_down()));
    assert_eq!(
        state.snapshot().in_control,
        InControl::Receiving { from: "air".into() }
    );

    let (changed, effects) = apply_changing(&mut state, 1050, Msg::BringPointerBack);

    assert_eq!(
        effects,
        [
            Effect::ReleaseEmulated,
            send(Message::Leave),
            Effect::WatchOwnInput(false)
        ]
    );
    assert_eq!(changed, Changed::Yes, "the screen hears control came back");
    assert_eq!(
        apply(&mut state, 1060, from_air(t_down())),
        [],
        "air is no longer in control"
    );
}

#[test]
fn the_button_while_the_pointer_is_here_changes_nothing() {
    let mut state = with_air();

    let (changed, effects) = apply_changing(&mut state, 1000, Msg::BringPointerBack);

    assert_eq!(effects, []);
    assert_eq!(changed, Changed::No);
}

#[test]
fn a_silent_peer_returns_the_pointer_even_with_a_busy_mailbox_and_no_key_down() {
    let mut state = sending_to_air();
    assert_eq!(
        apply(&mut state, 1100, Msg::Woke),
        [send(Message::Probe(1)), Effect::KeepCapture]
    );
    let effects = apply(&mut state, 1600, Msg::Captured(motion()));
    assert_eq!(effects, [Effect::ReleaseCapture, send(Message::Leave)]);
    assert_eq!(state.wake_at(), None);
}

#[test]
fn a_peer_answering_but_putting_nothing_in_returns_control_after_one_second() {
    let mut state = sending_to_air();
    for probe in 1..=9 {
        let now = 1000 + 100 * probe;
        assert_eq!(
            apply(&mut state, now, Msg::Woke),
            [send(Message::Probe(probe)), Effect::KeepCapture]
        );
        assert_eq!(
            apply(
                &mut state,
                now,
                received(Message::Progress {
                    probe,
                    put_in: false
                })
            ),
            []
        );
    }
    assert_eq!(
        apply(&mut state, 2000, Msg::Woke),
        [Effect::ReleaseCapture, send(Message::Leave)]
    );
}

#[test]
fn a_peer_that_stops_putting_input_in_after_a_good_start_releases_a_busy_mouse() {
    let mut state = sending_to_air();
    apply(&mut state, 1001, Msg::Captured(motion()));
    apply(&mut state, 1100, Msg::Woke);
    apply(
        &mut state,
        1101,
        received(Message::Progress {
            probe: 1,
            put_in: true,
        }),
    );
    for probe in 2..=11 {
        let now = 1000 + 100 * probe;
        let effects = apply(&mut state, now, Msg::Captured(motion()));
        assert!(effects.contains(&send(Message::Input(motion()))));
        apply(
            &mut state,
            now + 1,
            received(Message::Progress {
                probe,
                put_in: false,
            }),
        );
    }
    let (changed, effects) = apply_changing(&mut state, 2200, Msg::Captured(motion()));
    assert_eq!(effects, [Effect::ReleaseCapture, send(Message::Leave)]);
    assert_eq!(changed, Changed::Yes);
    assert_eq!(state.snapshot().in_control, InControl::Here);
    assert_eq!(state.wake_at(), None);
    assert_eq!(apply(&mut state, 2201, Msg::Captured(t_down())), []);
}

#[test]
fn a_system_gesture_alone_needs_no_mouse_or_keyboard_event_after_crossing() {
    let mut state = sending_to_air();
    apply(&mut state, 1001, Msg::Captured(motion()));
    for probe in 1..=15 {
        let now = 1000 + 100 * probe;
        apply(&mut state, now, Msg::Woke);
        apply(
            &mut state,
            now,
            received(Message::Progress {
                probe,
                put_in: probe == 1,
            }),
        );
        if probe == 1 {
            for phase in [GesturePhase::Began, GesturePhase::Ended] {
                let gesture = swipe(phase, 0.0);
                assert_eq!(
                    apply(&mut state, now, Msg::Captured(gesture)),
                    [send(Message::Input(gesture))]
                );
            }
        }
    }
    assert!(matches!(
        state.snapshot().in_control,
        InControl::Sending { .. }
    ));
}

#[test]
fn the_receiver_reports_os_progress_not_just_input_arriving() {
    let mut state = receiving_from_air();
    apply(&mut state, 1001, from_air(motion()));
    for put_in in [false, true] {
        let probe = 1 + u64::from(put_in);
        let read = apply(&mut state, 1100, received(Message::Probe(probe)));
        assert_eq!(
            read,
            [Effect::ReadProgress {
                connection: connection(),
                probe
            }]
        );
        let reported = apply(
            &mut state,
            1100,
            Msg::ProgressRead {
                connection: connection(),
                probe,
                put_in,
            },
        );
        assert_eq!(reported, [send(Message::Progress { probe, put_in })]);
    }
}

#[test]
fn a_refused_permission_is_shown_and_tried_again_until_allowed() {
    let mut state = with_air();

    let (shown, _) = apply_changing(
        &mut state,
        0,
        Msg::InputChecked(InputStatus::MissingAccessibility),
    );
    let (again, _) = apply_changing(
        &mut state,
        0,
        Msg::InputChecked(InputStatus::MissingAccessibility),
    );
    assert_eq!(shown, Changed::Yes);
    assert_eq!(again, Changed::No, "said once");
    assert_eq!(state.snapshot().input, InputStatus::MissingAccessibility);
    assert_eq!(state.wake_at(), Some(at(2000)));

    let early = apply(&mut state, 1999, Msg::Woke);
    let retried = apply(&mut state, 2000, Msg::Woke);
    let (allowed, restored) =
        apply_changing(&mut state, 2000, Msg::InputChecked(InputStatus::Allowed));

    assert_eq!(early, []);
    assert_eq!(
        restored,
        [
            send(Message::Access(InputStatus::Allowed)),
            Effect::WatchEdges(vec![Edge::Right])
        ],
        "the edges are watched again on the capture started again"
    );
    assert_eq!(allowed, Changed::Yes);
    assert_eq!(retried, [Effect::StartInput]);
    assert_eq!(state.snapshot().input, InputStatus::Allowed);
    assert_eq!(state.wake_at(), None);
}

#[test]
fn a_permission_is_not_tried_again_while_sharing_is_stopped() {
    let mut state = with_air();
    let _ = apply(
        &mut state,
        0,
        Msg::InputChecked(InputStatus::MissingInputMonitoring),
    );

    let _ = apply(&mut state, 500, Msg::StopSharing);

    assert_eq!(state.wake_at(), None);
    assert_eq!(apply(&mut state, 3000, Msg::Woke), []);
}

#[test]
fn a_sleeping_mac_takes_input_at_the_lock_screen_and_keeps_control_through_unlock() {
    use input_capture::Screen;
    let mut state = with_air();
    assert_eq!(
        apply(&mut state, 1, Msg::ScreenChanged(Screen::Asleep)),
        [Effect::WatchEdges(vec![])]
    );
    let entered = apply(
        &mut state,
        2,
        received(Message::Enter {
            edge: Edge::Right,
            along: Along::MIDDLE,
        }),
    );
    assert!(entered.contains(&Effect::Enter {
        edge: Edge::Right,
        along: Along::MIDDLE
    }));
    assert!(entered.contains(&Effect::WatchEdges(vec![Edge::Right])));
    assert_eq!(apply(&mut state, 3, Msg::ScreenChanged(Screen::Locked)), []);
    for (at, input) in [(4, motion()), (5, t_down()), (6, t_up())] {
        assert_eq!(
            apply(&mut state, at, from_air(input)),
            [Effect::Emulate(input)]
        );
    }
    assert_eq!(apply(&mut state, 7, Msg::ScreenChanged(Screen::Ready)), []);
    assert_eq!(
        apply(&mut state, 8, from_air(motion())),
        [Effect::Emulate(motion())]
    );
}

#[test]
fn waiting_at_the_lock_screen_counts_only_an_entry_the_os_saw() {
    let mut state = receiving_from_air();
    apply(
        &mut state,
        1001,
        Msg::ScreenChanged(input_capture::Screen::Locked),
    );
    for (probe, put_in) in [(1, false), (2, true)] {
        let reply = apply(
            &mut state,
            1000 + probe * 100,
            Msg::ProgressRead {
                connection: connection(),
                probe,
                put_in,
            },
        );
        assert_eq!(reply, [send(Message::Progress { probe, put_in })]);
    }
}

#[test]
fn losing_the_console_ends_control_and_rejects_a_late_entry() {
    use input_capture::Screen;
    let mut state = receiving_from_air();
    let closed = apply(&mut state, 1001, Msg::ScreenChanged(Screen::Unknown));
    assert!(closed.contains(&Effect::ReleaseEmulated));
    assert!(closed.contains(&send(Message::Access(InputStatus::Unavailable))));
    assert_eq!(
        apply(
            &mut state,
            1002,
            received(Message::Enter {
                edge: Edge::Right,
                along: Along::MIDDLE
            })
        ),
        [send(Message::Leave)]
    );
    assert_eq!(apply(&mut state, 1003, from_air(t_down())), []);
}

#[test]
fn a_locked_mac_advertises_input_when_pairing_or_restarting_capture() {
    use input_capture::Screen;
    let mut state = with_air();
    apply(&mut state, 1, Msg::ScreenChanged(Screen::Locked));
    apply(&mut state, 2, Msg::ConnectionClosed(connection()));
    apply(
        &mut state,
        3,
        connected_to_air(connection(), Direction::Accepted),
    );
    let paired = apply(&mut state, 4, accepted_on(connection()));
    assert!(
        paired.contains(&send(Message::Access(InputStatus::Allowed))),
        "{paired:?}"
    );
    apply(
        &mut state,
        5,
        Msg::InputChecked(InputStatus::MissingAccessibility),
    );
    assert!(apply(&mut state, 2005, Msg::Woke).contains(&Effect::StartInput));
    let restarted = apply(&mut state, 2006, Msg::InputChecked(InputStatus::Allowed));
    assert!(restarted.contains(&send(Message::Access(InputStatus::Allowed))));
    assert!(!restarted.contains(&Effect::WatchEdges(vec![Edge::Right])));
}

#[test]
fn a_sender_that_locks_releases_capture_without_losing_permissions() {
    let mut state = sending_to_air();
    let effects = apply(
        &mut state,
        1001,
        Msg::ScreenChanged(input_capture::Screen::Locked),
    );
    assert!(effects.contains(&Effect::ReleaseCapture));
    assert!(effects.contains(&send(Message::Leave)));
    assert!(effects.contains(&Effect::WatchEdges(vec![])));
    assert_eq!(state.snapshot().input, InputStatus::Allowed);
    assert!(!effects.contains(&Effect::StopInput));
    assert_eq!(apply(&mut state, 1002, Msg::Captured(t_down())), []);
}

#[test]
fn typing_after_a_confirmed_crossing_does_not_require_observing_protected_keys() {
    let mut state = sending_to_air();
    apply(&mut state, 1001, Msg::Captured(motion()));
    for probe in 1..=24 {
        let now = 1000 + 100 * probe;
        apply(&mut state, now, Msg::Woke);
        apply(
            &mut state,
            now,
            received(Message::Progress {
                probe,
                put_in: probe == 1,
            }),
        );
        let input = match probe % 3 {
            1 => t_down(),
            2 => t_repeat(),
            _ => t_up(),
        };
        assert_eq!(
            apply(&mut state, now + 1, Msg::Captured(input)),
            [send(Message::Input(input))]
        );
    }
    assert!(matches!(
        state.snapshot().in_control,
        InControl::Sending { .. }
    ));
    assert_eq!(
        apply(&mut state, 4000, Msg::Woke),
        [Effect::ReleaseCapture, send(Message::Leave)]
    );
}
