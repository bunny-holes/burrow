//! Starting and stopping the mouse and keyboard with sharing, and what the core does with what they tell. `update` only.

use burrow_app::{Changed, Effect, InputStatus, Msg, State, update};
use burrow_domain::{Button, Edge, Input, Press};
use burrow_testkit::build::{at, computer, fingerprint, port};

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
        Msg::Crossed(Edge::Right),
        Msg::Reached(Edge::Left),
        Msg::Captured(click()),
        Msg::CaptureReleased,
    ]
}

#[test]
fn sharing_starts_the_mouse_and_keyboard() {
    let mut state = new_state();

    let (_, effects) = apply_at(&mut state, 0, Msg::Started);

    assert!(effects.contains(&Effect::StartInput), "{effects:?}");
    let listen = effects
        .iter()
        .position(|effect| matches!(effect, Effect::Listen(_)))
        .expect("it listens");
    let input = effects
        .iter()
        .position(|effect| *effect == Effect::StartInput)
        .expect("it starts the input");
    assert!(listen < input, "listening comes first: {effects:?}");
}

#[test]
fn sharing_started_again_starts_them_again() {
    let mut state = started();
    let _ = apply_at(&mut state, 1, Msg::StopSharing);

    let (_, effects) = apply_at(&mut state, 2, Msg::StartSharing);

    assert!(effects.contains(&Effect::StartInput), "{effects:?}");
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

#[test]
fn only_the_missing_permissions_open_settings() {
    use burrow_domain::InputPermission::{Accessibility, InputMonitoring};
    let mut state = started();
    let _ = apply_at(
        &mut state,
        0,
        Msg::InputChecked(InputStatus::MissingAccessibility),
    );
    assert_eq!(
        apply_at(&mut state, 0, Msg::OpenInputSettings(Accessibility)).1,
        [Effect::OpenInputSettings(Accessibility)]
    );
    assert_eq!(
        apply_at(&mut state, 0, Msg::OpenInputSettings(InputMonitoring)).1,
        []
    );
    let _ = apply_at(
        &mut state,
        1,
        Msg::InputChecked(InputStatus::MissingInputMonitoring),
    );
    assert_eq!(
        apply_at(&mut state, 1, Msg::OpenInputSettings(InputMonitoring)).1,
        [Effect::OpenInputSettings(InputMonitoring)]
    );
}

#[test]
fn what_capture_tells_with_nobody_beside_changes_nothing_on_the_screen() {
    let mut state = started();
    let before = state.snapshot();

    for msg in told_while_captured() {
        let (changed, effects) = apply_at(&mut state, 2, msg.clone());

        let expected: &[Effect] = match msg {
            Msg::Crossed(_) => &[Effect::ReleaseCapture],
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
