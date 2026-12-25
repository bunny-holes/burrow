//! Starting and stopping the mouse and keyboard with sharing, and what the core does with what they tell. `update` only.

use burrow_app::{Changed, Effect, InputStatus, Msg, State, update};
use burrow_domain::{Along, Button, Edge, Input, Press};
use burrow_testkit::build::{at, come_home, computer, fingerprint, port};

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

fn click() -> Input {
    Input::Button {
        button: Button::Left,
        press: Press::Down,
    }
}

fn told_while_captured() -> [Msg; 4] {
    [
        Msg::Crossed {
            edge: Edge::Right,
            along: Along::MIDDLE,
        },
        Msg::Reached {
            edge: Edge::Left,
            along: Along::MIDDLE,
        },
        Msg::Captured(click()),
        Msg::CaptureReleased,
    ]
}

#[test]
fn sharing_starts_the_mouse_and_keyboard_before_it_is_known_where_this_computer_is() {
    let mut state = new_state();

    let (_, effects) = apply_at(&mut state, 0, Msg::Started);

    assert!(effects.contains(&Effect::StartInput), "{effects:?}");
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::Listen { .. })),
        "it listens at a place: {effects:?}"
    );
}

#[test]
fn sharing_started_again_listens_before_it_readies_them() {
    let mut state = started();
    let _ = apply_at(&mut state, 1, Msg::StopSharing);

    let (_, effects) = apply_at(&mut state, 2, Msg::StartSharing);

    let listen = effects
        .iter()
        .position(|effect| matches!(effect, Effect::Listen { .. }))
        .expect("it listens");
    let input = effects
        .iter()
        .position(|effect| *effect == Effect::StartInput)
        .expect("it starts the input");
    assert!(listen < input, "listening comes first: {effects:?}");
}

#[test]
fn stopping_stops_them() {
    let mut state = started();

    let (_, effects) = apply_at(&mut state, 1, Msg::StopSharing);

    assert!(effects.contains(&Effect::StopInput), "{effects:?}");
}

#[test]
fn quitting_stops_them() {
    let mut state = started();

    let (_, effects) = apply_at(&mut state, 1, Msg::Quit);

    assert!(effects.contains(&Effect::StopInput), "{effects:?}");
}

#[test]
fn even_a_failure_that_needs_no_permission_blocks_control() {
    let mut state = started();
    let (changed, effects) = apply_at(&mut state, 2, Msg::InputChecked(InputStatus::Unavailable));
    assert_eq!(changed, Changed::Yes);
    assert_eq!(effects, [Effect::StopInput]);
    assert_eq!(state.snapshot().input, InputStatus::Unavailable);
}

/// Both settings panes, each asked for once.
fn open_both_settings(state: &mut State) -> Vec<Effect> {
    use burrow_domain::InputPermission::{Accessibility, InputMonitoring};
    [Accessibility, InputMonitoring]
        .into_iter()
        .flat_map(|permission| {
            let (changed, effects) = apply_at(state, 1, Msg::OpenInputSettings(permission));
            assert_eq!(changed, Changed::No);
            effects
        })
        .collect()
}

#[test]
fn each_permission_opens_its_settings_whether_it_is_on_or_not() {
    use burrow_domain::InputPermission::{Accessibility, InputMonitoring};
    let both = [
        Effect::OpenInputSettings(Accessibility),
        Effect::OpenInputSettings(InputMonitoring),
    ];
    let mut state = started();
    assert_eq!(open_both_settings(&mut state), both, "while checking");
    for status in [
        InputStatus::Allowed,
        InputStatus::MissingAccessibility,
        InputStatus::MissingInputMonitoring,
        InputStatus::MissingBoth,
        InputStatus::Unavailable,
    ] {
        let _ = apply_at(&mut state, 1, Msg::InputChecked(status));
        assert_eq!(open_both_settings(&mut state), both, "{status:?}");
    }
    let _ = apply_at(&mut state, 1, Msg::StopSharing);
    assert_eq!(
        open_both_settings(&mut state),
        both,
        "while sharing is stopped"
    );
}

#[test]
fn what_capture_tells_with_nobody_beside_changes_nothing_on_the_screen() {
    let mut state = started();
    let before = state.snapshot();

    for msg in told_while_captured() {
        let (changed, effects) = apply_at(&mut state, 2, msg.clone());

        let expected: &[Effect] = match msg {
            Msg::Crossed { .. } => &[Effect::ReleaseCapture],
            _ => &[],
        };
        assert_eq!(changed, Changed::No, "{msg:?}");
        assert_eq!(effects, expected, "{msg:?}");
        assert_eq!(state.snapshot(), before, "{msg:?}");
    }
}

#[test]
fn what_capture_tells_while_stopped_is_left_alone() {
    let mut state = started();
    let _ = apply_at(&mut state, 1, Msg::StopSharing);
    let before = state.snapshot();

    for msg in told_while_captured() {
        let (changed, effects) = apply_at(&mut state, 2, msg.clone());

        assert_eq!(changed, Changed::No, "{msg:?}");
        assert_eq!(effects, [], "{msg:?}");
        assert_eq!(state.snapshot(), before, "{msg:?}");
    }
}
