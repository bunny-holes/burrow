//! The decisions in `update`, one message at a time. No threads, no clock: time is the `now` argument.

use burrow_app::port::{discovery, transport};
use burrow_app::{
    Changed, ComputerStatus, DiscoveryStatus, Effect, Ending, Msg, OnDesk, State, update,
};
use burrow_domain::{
    Arranger, Cell, Notice, NoticeKind, PortRange, SHELF_CAPACITY, Timestamp, WindowFocus,
};
use burrow_testkit::build::{
    at, come_home, computer, fingerprint, id, ignored, nearby, port, waiting,
};

/// This computer, started at 0 s and listening; returns the state and what starting and listening asked for.
fn started() -> (State, Vec<Effect>) {
    let (mut state, mut effects) = just_started();
    let changed = update(&mut state, at(0), Msg::Listening(port(24800)), &mut effects);
    assert_eq!(changed, Changed::Yes);
    (state, effects)
}

/// This computer, started at home at 0 s and not yet listening; returns the state and what starting asked for.
fn just_started() -> (State, Vec<Effect>) {
    let mut state = State::new(computer("studio", "studio-mac"), fingerprint(5));
    let mut effects = Vec::new();
    let [places, network] = come_home(Vec::new());
    for msg in [Msg::Started, places, network] {
        let changed = update(&mut state, at(0), msg, &mut effects);
        assert_eq!(changed, Changed::Yes);
    }
    (state, effects)
}

/// Long past the quiet start.
fn later() -> Timestamp {
    at(60)
}

/// What was found is told by then (`notices.rs`).
fn told(state: &mut State, effects: &mut Vec<Effect>) -> Changed {
    update(state, at(63), Msg::Woke, effects)
}

/// The dial to a computer made by `nearby`.
fn dial_nearby() -> Effect {
    Effect::Connect("192.168.0.40:24809".parse().expect("a test address"))
}

fn found(key: &str, name: &str) -> Notice {
    Notice::of(NoticeKind::FoundNearby, computer(key, name))
}

#[test]
fn the_snapshot_puts_this_computer_in_the_middle_of_the_desk() {
    let state = State::new(computer("studio", "studio-mac"), fingerprint(5));

    assert_eq!(
        state.snapshot().desk,
        [OnDesk {
            computer: computer("studio", "studio-mac"),
            cell: Cell::MIDDLE,
            status: ComputerStatus::ThisComputer,
            round_trips: Vec::new(),
            disagreement: None,
            arranger: Arranger::ThisComputer,
            ssh_host: None,
            namesake: None,
        }]
    );
}

#[test]
fn this_computer_is_told_nearby_only_once_it_listens() {
    let (mut state, effects) = just_started();
    assert_eq!(
        effects,
        [
            Effect::RecallPlaces,
            Effect::StartCommands,
            Effect::ReadSshHosts,
            Effect::StartInput,
            Effect::WatchNetwork,
            Effect::Listen(PortRange::AUTO),
            Effect::StartClipboard
        ]
    );
    assert_eq!(state.snapshot().discovery, DiscoveryStatus::Off);

    let mut effects = Vec::new();
    let changed = update(&mut state, at(0), Msg::Listening(port(24803)), &mut effects);

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [Effect::StartDiscovery {
            this_computer: computer("studio", "studio-mac"),
            port: port(24803),
        }]
    );
    assert_eq!(state.snapshot().discovery, DiscoveryStatus::Looking);
}

#[test]
fn a_computer_that_cannot_listen_is_not_told_nearby() {
    let (mut state, _) = just_started();
    let mut effects = Vec::new();

    let _ = update(
        &mut state,
        at(0),
        Msg::ListeningFailed(transport::Error::NoFreePort(PortRange::AUTO)),
        &mut effects,
    );

    assert_eq!(effects, []);
    assert_eq!(state.snapshot().discovery, DiscoveryStatus::Off);
}

#[test]
fn a_computer_heard_while_the_window_is_active_is_announced_in_the_window() {
    let (mut state, mut effects) = started();
    effects.clear();
    let _ = update(
        &mut state,
        later(),
        Msg::WindowFocus(WindowFocus::Active),
        &mut effects,
    );
    let changed = update(
        &mut state,
        later(),
        Msg::NearbyHeard(nearby("air", "air-13")),
        &mut effects,
    );

    assert_eq!(changed, Changed::Yes);
    let snapshot = state.snapshot();
    assert_eq!(snapshot.shelf, [waiting("air", "air-13")], "at once");
    assert_eq!(snapshot.notice, None);

    assert_eq!(told(&mut state, &mut effects), Changed::Yes);
    assert_eq!(effects, [dial_nearby()], "and the OS tells nothing");
    let shown = state
        .snapshot()
        .notice
        .expect("the window shows the notice");
    assert_eq!(shown.notice, found("air", "air-13"));
}

#[test]
fn a_computer_heard_while_the_window_is_inactive_is_an_os_notification() {
    let (mut state, mut effects) = started();
    effects.clear();
    let _ = update(
        &mut state,
        later(),
        Msg::NearbyHeard(nearby("air", "air-13")),
        &mut effects,
    );

    assert_eq!(told(&mut state, &mut effects), Changed::No);
    assert_eq!(
        effects,
        [dial_nearby(), Effect::Notify(found("air", "air-13"))]
    );
    assert_eq!(state.snapshot().notice, None);
}

#[test]
fn computers_heard_right_after_starting_go_on_the_shelf_without_a_word() {
    let (mut state, mut effects) = started();
    effects.clear();
    let _ = update(
        &mut state,
        at(1),
        Msg::NearbyHeard(nearby("air", "air-13")),
        &mut effects,
    );
    let _ = update(
        &mut state,
        at(4),
        Msg::NearbyHeard(nearby("pi", "pi-zero")),
        &mut effects,
    );

    assert_eq!(
        effects,
        [dial_nearby(), dial_nearby()],
        "dialed, and no notice"
    );
    let snapshot = state.snapshot();
    assert_eq!(snapshot.shelf.len(), 2);
    assert_eq!(snapshot.notice, None);
}

#[test]
fn hearing_a_computer_again_is_news_only_on_the_screen_and_only_when_it_changed() {
    let (mut state, mut effects) = started();
    let _ = update(
        &mut state,
        later(),
        Msg::NearbyHeard(nearby("air", "air-13")),
        &mut effects,
    );
    effects.clear();

    let same = update(
        &mut state,
        later(),
        Msg::NearbyHeard(nearby("air", "air-13")),
        &mut effects,
    );
    let renamed = update(
        &mut state,
        later(),
        Msg::NearbyHeard(nearby("air", "air-15")),
        &mut effects,
    );

    assert_eq!((same, renamed), (Changed::No, Changed::Yes));
    assert_eq!(effects, []);
    assert_eq!(state.snapshot().shelf, [waiting("air", "air-15")]);
}

#[test]
fn this_computer_heard_on_the_network_changes_nothing() {
    let (mut state, mut effects) = started();
    effects.clear();
    let changed = update(
        &mut state,
        later(),
        Msg::NearbyHeard(nearby("studio", "studio-mac")),
        &mut effects,
    );
    assert_eq!(changed, Changed::No);
    assert_eq!(effects, []);
    assert_eq!(state.snapshot().shelf, []);
}

#[test]
fn a_computer_that_comes_back_is_on_the_shelf_again_and_not_announced() {
    let (mut state, mut effects) = started();
    let _ = update(
        &mut state,
        later(),
        Msg::WindowFocus(WindowFocus::Active),
        &mut effects,
    );
    let _ = update(
        &mut state,
        later(),
        Msg::NearbyHeard(nearby("air", "air-13")),
        &mut effects,
    );
    let _ = told(&mut state, &mut effects);
    let first = state.snapshot().notice.expect("announced").number;

    let gone = update(
        &mut state,
        later(),
        Msg::NearbyGone(id("air")),
        &mut effects,
    );
    assert_eq!(gone, Changed::Yes);
    assert_eq!(state.snapshot().shelf, []);

    let _ = update(
        &mut state,
        later(),
        Msg::NearbyHeard(nearby("air", "air-13")),
        &mut effects,
    );
    let _ = update(&mut state, at(120), Msg::Woke, &mut effects);
    let snapshot = state.snapshot();
    assert_eq!(snapshot.shelf, [waiting("air", "air-13")]);
    assert_eq!(snapshot.notice.expect("the old one").number, first);
}

#[test]
fn ignoring_and_restoring_change_only_the_shelf() {
    let (mut state, mut effects) = started();
    let _ = update(
        &mut state,
        later(),
        Msg::NearbyHeard(nearby("air", "air-13")),
        &mut effects,
    );
    effects.clear();
    let notices_before = state.snapshot().notice;

    let ignoring = update(&mut state, later(), Msg::Ignore(id("air")), &mut effects);
    assert_eq!(ignoring, Changed::Yes);
    assert_eq!(state.snapshot().shelf, [ignored("air", "air-13")]);
    let again = update(&mut state, later(), Msg::Ignore(id("air")), &mut effects);
    assert_eq!(again, Changed::No);

    let restoring = update(&mut state, later(), Msg::Restore(id("air")), &mut effects);
    assert_eq!(restoring, Changed::Yes);
    assert_eq!(state.snapshot().shelf, [waiting("air", "air-13")]);
    let again = update(&mut state, later(), Msg::Restore(id("air")), &mut effects);
    assert_eq!(again, Changed::No);

    assert_eq!(effects, [], "it is the user's own doing: no effect");
    assert_eq!(state.snapshot().notice, notices_before, "and no notice");
}

#[test]
fn an_ignored_computer_that_comes_back_is_not_announced() {
    let (mut state, mut effects) = started();
    let _ = update(
        &mut state,
        later(),
        Msg::WindowFocus(WindowFocus::Active),
        &mut effects,
    );
    let _ = update(
        &mut state,
        later(),
        Msg::NearbyHeard(nearby("air", "air-13")),
        &mut effects,
    );
    let _ = told(&mut state, &mut effects);
    let number = state.snapshot().notice.expect("announced").number;
    let _ = update(&mut state, later(), Msg::Ignore(id("air")), &mut effects);
    let _ = update(
        &mut state,
        later(),
        Msg::NearbyGone(id("air")),
        &mut effects,
    );
    effects.clear();

    let changed = update(
        &mut state,
        later(),
        Msg::NearbyHeard(nearby("air", "air-13")),
        &mut effects,
    );

    assert_eq!(changed, Changed::Yes, "it is on the shelf again");
    assert_eq!(effects, [], "no OS notification");
    let snapshot = state.snapshot();
    assert_eq!(snapshot.notice.expect("the old one").number, number);
    assert_eq!(snapshot.shelf, [ignored("air", "air-13")]);
}

#[test]
fn a_full_shelf_leaves_a_new_computer_off_and_says_nothing() {
    let (mut state, mut effects) = started();
    for n in 0..SHELF_CAPACITY {
        let _ = update(
            &mut state,
            at(1),
            Msg::NearbyHeard(nearby(&format!("c{n}"), "pc")),
            &mut effects,
        );
    }
    effects.clear();
    let changed = update(
        &mut state,
        later(),
        Msg::NearbyHeard(nearby("late", "late-pc")),
        &mut effects,
    );
    assert_eq!(changed, Changed::No);
    assert_eq!(effects, []);
    assert_eq!(state.snapshot().shelf.len(), SHELF_CAPACITY);
}

#[test]
fn a_failure_to_look_nearby_shows_why() {
    let (mut state, mut effects) = started();
    let error =
        discovery::Error::PermissionNeeded("System Settings → Privacy → Local Network".to_owned());
    let changed = update(
        &mut state,
        later(),
        Msg::DiscoveryFailed(error.clone()),
        &mut effects,
    );
    assert_eq!(changed, Changed::Yes);
    assert_eq!(state.snapshot().discovery, DiscoveryStatus::Failed(error));
}

/// Starting again ends this Burrow as quitting does: the next one needs the ports, the lock and the desk file.
#[test]
fn ending_takes_this_computer_off_the_network_and_then_nothing_happens() {
    for (msg, ending) in [
        (Msg::Quit, Ending::Quit),
        (Msg::StartAgain, Ending::StartAgain),
    ] {
        let (mut state, mut effects) = started();
        effects.clear();
        assert_eq!(state.ending(), None);
        let _ = update(&mut state, later(), msg, &mut effects);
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
        assert_eq!(state.ending(), Some(ending));

        effects.clear();
        let changed = update(
            &mut state,
            later(),
            Msg::NearbyHeard(nearby("air", "air-13")),
            &mut effects,
        );
        assert_eq!(changed, Changed::No);
        assert_eq!(effects, []);
    }
}
