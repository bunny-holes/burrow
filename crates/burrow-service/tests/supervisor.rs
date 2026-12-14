//! What the service decides, told as what happens on a Windows computer: no Windows needed.

use std::time::{Duration, Instant};

use burrow_service::supervisor::{
    Action, Event, LONGEST_WAIT, LOOK_AGAIN, STEADY, STOP_PATIENCE, SessionId, Supervisor,
    wait_after,
};

const CONSOLE: Option<SessionId> = Some(SessionId::new(1));
/// The session a Remote Desktop connection took the screen from leaves a new session on the screen.
const NEW_CONSOLE: Option<SessionId> = Some(SessionId::new(3));
const MOVING: Option<SessionId> = None;

/// A supervisor that started its core in session 1 at `start`.
fn running(start: Instant) -> Supervisor {
    let mut supervisor = Supervisor::default();
    assert_eq!(
        supervisor.handle(Event::Started, start, CONSOLE),
        Some(Action::Start(SessionId::new(1)))
    );
    supervisor
}

#[test]
fn the_core_starts_in_the_session_on_the_screen() {
    let mut supervisor = Supervisor::default();

    let action = supervisor.handle(Event::Started, Instant::now(), CONSOLE);

    assert_eq!(action, Some(Action::Start(SessionId::new(1))));
    assert_eq!(supervisor.wake_at(), None);
}

#[test]
fn what_windows_says_while_it_moves_the_screen_is_no_session() {
    assert_eq!(SessionId::on_screen(0xFFFF_FFFF), None);
    assert_eq!(SessionId::on_screen(0), None);
    assert_eq!(SessionId::on_screen(1), Some(SessionId::new(1)));
    assert_eq!(SessionId::on_screen(7).map(SessionId::get), Some(7));
}

#[test]
fn with_no_session_on_the_screen_the_service_looks_again() {
    let start = Instant::now();
    let mut supervisor = Supervisor::default();

    assert_eq!(supervisor.handle(Event::Started, start, MOVING), None);
    assert_eq!(supervisor.wake_at(), Some(start + LOOK_AGAIN));

    let early = start + LOOK_AGAIN / 2;
    assert_eq!(supervisor.handle(Event::Woke, early, CONSOLE), None);

    let then = start + LOOK_AGAIN;
    assert_eq!(
        supervisor.handle(Event::Woke, then, CONSOLE),
        Some(Action::Start(SessionId::new(1)))
    );
}

#[test]
fn a_session_that_comes_to_the_screen_starts_the_core_without_waiting() {
    let start = Instant::now();
    let mut supervisor = Supervisor::default();
    supervisor.handle(Event::Started, start, MOVING);

    let action = supervisor.handle(
        Event::SessionChanged,
        start + Duration::from_secs(1),
        CONSOLE,
    );

    assert_eq!(action, Some(Action::Start(SessionId::new(1))));
}

#[test]
fn locking_unlocking_and_signing_in_keep_the_core() {
    let start = Instant::now();
    let mut supervisor = running(start);

    // Each is a session change in the same session on the screen: the core follows the desktop itself.
    for minute in 1..=3 {
        let now = start + Duration::from_secs(60 * minute);
        assert_eq!(supervisor.handle(Event::SessionChanged, now, CONSOLE), None);
    }
    assert_eq!(supervisor.wake_at(), None);
}

#[test]
fn when_a_remote_desktop_takes_the_session_the_core_moves_to_the_new_one_on_the_screen() {
    let start = Instant::now();
    let mut supervisor = running(start);
    let moved = start + Duration::from_secs(30);

    assert_eq!(
        supervisor.handle(Event::SessionChanged, moved, NEW_CONSOLE),
        Some(Action::Stop)
    );
    assert_eq!(supervisor.wake_at(), Some(moved + STOP_PATIENCE));

    let stopped = moved + Duration::from_secs(1);
    assert_eq!(
        supervisor.handle(Event::CoreEnded, stopped, NEW_CONSOLE),
        Some(Action::Start(SessionId::new(3)))
    );
}

#[test]
fn changes_while_the_core_stops_start_only_one_core_in_the_newest_session() {
    let start = Instant::now();
    let mut supervisor = running(start);
    let moved = start + Duration::from_secs(30);
    supervisor.handle(Event::SessionChanged, moved, MOVING);

    assert_eq!(
        supervisor.handle(Event::SessionChanged, moved, NEW_CONSOLE),
        None
    );
    assert_eq!(
        supervisor.handle(Event::SessionChanged, moved, CONSOLE),
        None
    );

    assert_eq!(
        supervisor.handle(
            Event::CoreEnded,
            moved + Duration::from_secs(1),
            NEW_CONSOLE
        ),
        Some(Action::Start(SessionId::new(3)))
    );
}

#[test]
fn a_core_that_does_not_stop_in_time_is_ended_once() {
    let start = Instant::now();
    let mut supervisor = running(start);
    let moved = start + Duration::from_secs(30);
    supervisor.handle(Event::SessionChanged, moved, NEW_CONSOLE);

    assert_eq!(
        supervisor.handle(Event::Woke, moved + STOP_PATIENCE / 2, NEW_CONSOLE),
        None
    );
    assert_eq!(
        supervisor.handle(Event::Woke, moved + STOP_PATIENCE, NEW_CONSOLE),
        Some(Action::End)
    );
    assert_eq!(supervisor.wake_at(), None);
    assert_eq!(
        supervisor.handle(Event::Woke, moved + STOP_PATIENCE * 2, NEW_CONSOLE),
        None
    );

    assert_eq!(
        supervisor.handle(Event::CoreEnded, moved + STOP_PATIENCE * 2, NEW_CONSOLE),
        Some(Action::Start(SessionId::new(3)))
    );
}

#[test]
fn a_core_that_ends_by_itself_starts_again_after_a_wait_that_doubles() {
    let mut now = Instant::now();
    let mut supervisor = running(now);

    for expected in [1, 2, 4, 8, 16, 32, 60, 60] {
        now += Duration::from_secs(1);
        assert_eq!(supervisor.handle(Event::CoreEnded, now, CONSOLE), None);
        let wait = Duration::from_secs(expected);
        assert_eq!(supervisor.wake_at(), Some(now + wait));

        now += wait;
        assert_eq!(
            supervisor.handle(Event::Woke, now, CONSOLE),
            Some(Action::Start(SessionId::new(1)))
        );
    }
}

#[test]
fn a_core_that_ran_steadily_starts_again_after_a_second() {
    let mut now = Instant::now();
    let mut supervisor = running(now);
    for _ in 0..4 {
        now += Duration::from_secs(1);
        supervisor.handle(Event::CoreEnded, now, CONSOLE);
        now = supervisor.wake_at().expect("it waits");
        supervisor.handle(Event::Woke, now, CONSOLE);
    }

    now += STEADY;
    assert_eq!(supervisor.handle(Event::CoreEnded, now, CONSOLE), None);

    assert_eq!(supervisor.wake_at(), Some(now + Duration::from_secs(1)));
}

#[test]
fn a_new_session_on_the_screen_starts_a_core_that_waits_after_ending() {
    let start = Instant::now();
    let mut supervisor = running(start);
    supervisor.handle(Event::CoreEnded, start + Duration::from_secs(1), CONSOLE);

    assert_eq!(
        supervisor.handle(
            Event::SessionChanged,
            start + Duration::from_secs(1),
            NEW_CONSOLE
        ),
        Some(Action::Start(SessionId::new(3)))
    );
}

#[test]
fn stopping_the_service_stops_the_core_and_starts_none_again() {
    let start = Instant::now();
    let mut supervisor = running(start);
    let asked = start + Duration::from_secs(10);

    assert_eq!(
        supervisor.handle(Event::StopAsked, asked, CONSOLE),
        Some(Action::Stop)
    );
    assert_eq!(
        supervisor.handle(Event::SessionChanged, asked, NEW_CONSOLE),
        None
    );
    assert_eq!(supervisor.handle(Event::StopAsked, asked, CONSOLE), None);

    assert_eq!(
        supervisor.handle(
            Event::CoreEnded,
            asked + Duration::from_secs(1),
            NEW_CONSOLE
        ),
        Some(Action::Done)
    );
}

#[test]
fn stopping_the_service_ends_a_core_that_does_not_stop() {
    let start = Instant::now();
    let mut supervisor = running(start);
    let asked = start + Duration::from_secs(10);
    supervisor.handle(Event::StopAsked, asked, CONSOLE);

    assert_eq!(
        supervisor.handle(Event::Woke, asked + STOP_PATIENCE, CONSOLE),
        Some(Action::End)
    );
    assert_eq!(
        supervisor.handle(Event::CoreEnded, asked + STOP_PATIENCE, CONSOLE),
        Some(Action::Done)
    );
}

#[test]
fn stopping_the_service_with_no_core_is_done_at_once() {
    let start = Instant::now();
    let mut waiting = Supervisor::default();
    waiting.handle(Event::Started, start, MOVING);

    assert_eq!(
        waiting.handle(Event::StopAsked, start, MOVING),
        Some(Action::Done)
    );

    let mut after_an_end = running(start);
    after_an_end.handle(Event::CoreEnded, start + Duration::from_secs(1), CONSOLE);
    assert_eq!(
        after_an_end.handle(Event::StopAsked, start + Duration::from_secs(1), CONSOLE),
        Some(Action::Done)
    );
}

#[test]
fn the_wait_doubles_from_a_second_up_to_the_longest() {
    assert_eq!(wait_after(0), Duration::from_secs(1));
    assert_eq!(wait_after(1), Duration::from_secs(1));
    assert_eq!(wait_after(2), Duration::from_secs(2));
    assert_eq!(wait_after(6), Duration::from_secs(32));
    assert_eq!(wait_after(7), LONGEST_WAIT);
    assert_eq!(wait_after(u32::MAX), LONGEST_WAIT);
}
